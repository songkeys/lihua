//! What the user does to their folders, done on the server too.

use lihua_core::{Event, Problem, Role, store::FolderChange};
use tokio::time::Instant;

use super::{BATCH, DAY, Folder, Session};
use crate::{
    imap::Listed,
    mailboxes,
    net::{Error, Result},
};

/// How often a change waits for another to make room for it. Two folders that are
/// to swap their names wait for each other.
const PATIENCE: u32 = 5;

impl Session<'_> {
    /// Tells the server which folders the user has deleted, or which they made or
    /// call something else now. What it refuses is taken back here. False when
    /// there is nothing to tell.
    pub(super) async fn tell_folders(&mut self, deleted: bool, retry: bool) -> Result<bool> {
        let is_due = |change: &&FolderChange| change.folder.is_none() == deleted && (change.tries == 0 || retry);
        let changes = self.shared.store().folder_changes(&self.account.id)?;
        let due: Vec<i64> = changes.iter().filter(is_due).map(|change| change.mailbox_id).collect();
        let mut news = false;
        for id in due {
            // It may have gone along with the folder it is in, all the way or a part of it.
            let changes = self.shared.store().folder_changes(&self.account.id)?;
            let Some(change) = changes.iter().filter(is_due).find(|change| change.mailbox_id == id) else { continue };
            if change.tries < PATIENCE && self.is_taken(change, &changes) {
                self.shared.store().folder_tried(change)?;
                self.try_again(change.tries == 0);
                continue;
            }
            news = true;
            let refused = match self.tell(change, &changes).await {
                Err(error @ (Error::Refused(..) | Error::Hidden(..) | Error::HidesOld(..))) => Some(error),
                told => told.map(|()| None)?,
            };
            // Whatever it said, the list shows what has become of it.
            self.list().await?;
            if !self.is_wanted(change)? {
                continue;
            }
            let Some(error) = refused else {
                self.shared.store().folder_tried(change)?;
                self.try_again(change.tries == 0);
                continue;
            };
            self.shared.store().folder_refused(change)?;
            self.list().await?;
            let now = self.folders.iter().find(|f| f.mailbox.id == change.mailbox_id);
            let folder = change.folder.clone().or(now.and_then(|f| f.mailbox.folder.clone())).unwrap_or_default();
            let error = Problem::from(&error);
            self.shared.store().note_refused(&self.account.id, &folder, &error)?;
            self.shared.tell(Event::FolderRefused { folder, error });
        }
        Ok(news)
    }

    /// Whether the user still wants this, and the server does not show it.
    fn is_wanted(&self, change: &FolderChange) -> Result<bool> {
        let changes = self.shared.store().folder_changes(&self.account.id)?;
        Ok(changes.iter().any(|now| (now.mailbox_id, &now.folder) == (change.mailbox_id, &change.folder)))
    }

    /// Whether the server still has another folder where this one is to be, which
    /// the user has moved out of the way.
    fn is_taken(&self, change: &FolderChange, changes: &[FolderChange]) -> bool {
        let place = change.folder.as_ref().and_then(|folder| match &change.name {
            Some(name) => mailboxes::renamed(name, folder, &self.listed),
            None => mailboxes::places(folder, &self.listed).map(|(place, _)| place),
        });
        let moves =
            |m: &Listed| changes.iter().any(|c| c.mailbox_id != change.mailbox_id && c.name.as_ref() == Some(&m.name));
        self.listed.iter().any(|m| place.as_ref() == Some(&m.name) && moves(m))
    }

    async fn tell(&mut self, change: &FolderChange, changes: &[FolderChange]) -> Result<()> {
        let Some(folder) = &change.folder else { return self.delete(change.mailbox_id).await };
        let unfit = || {
            let delimiter = self.listed.iter().find_map(|m| m.delimiter.as_deref()).unwrap_or_default();
            Error::Refused(self.imap.host.clone(), format!("no name can have a {delimiter:?} in it there"))
        };
        let name = match &change.name {
            None => {
                let (mut place, other) = mailboxes::places(folder, &self.listed).ok_or_else(unfit)?;
                let mut made = self.imap.create(&place, None).await;
                if let (Err(Error::Refused(..)), Some(other)) = (&made, other) {
                    made = self.imap.create(&other, None).await;
                    place = other;
                }
                made.map(|()| place)?
            }
            Some(name) if self.listed.iter().any(|m| m.name == *name) => {
                let to = mailboxes::renamed(name, folder, &self.listed).ok_or_else(unfit)?;
                self.enter(0).await?;
                self.imap.rename(name, &to).await?;
                to
            }
            // It said that it had made it.
            Some(_) => return Err(self.does_not_show(folder, None)),
        };
        self.shared.store().folder_told(&self.account.id, change, &name)?;
        if let Some(before) = &change.name {
            // Those that are in it went along, also one that the user has deleted
            // or calls something else.
            self.listed = self.imap.list().await?;
            let is_listed = |name: &str| self.listed.iter().any(|m| m.name == name);
            for inner in changes {
                let Some(inside) = inner.name.as_ref().and_then(|name| name.strip_prefix(before)) else { continue };
                let now = format!("{name}{inside}");
                if is_listed(&now) && !is_listed(&format!("{before}{inside}")) {
                    self.shared.store().folder_told(&self.account.id, inner, &now)?;
                }
            }
        }
        Ok(())
    }

    /// Deletes a folder that has no letters in it. As long as it has, they go to
    /// the archive, and a later connection looks whether all of them have left:
    /// QQ Mail may leave out some for a while. On Gmail it is but a label.
    async fn delete(&mut self, id: i64) -> Result<()> {
        let is_it = |folder: &Folder| folder.mailbox.id == id;
        if !self.imap.is_gmail() {
            if self.imap.may_hide_old && !self.shows_old().await? {
                return Err(Error::HidesOld(self.imap.host.clone()));
            }
            let Some(i) = self.folders.iter().position(is_it) else { return Ok(()) };
            let exists = self.open(i).await?.exists;
            let mails = if exists > 0 { self.imap.page(1, exists).await? } else { vec![] };
            let left: Vec<u32> = mails.iter().filter(|mail| !mail.flags.deleted).map(|mail| mail.uid).collect();
            if !left.is_empty() {
                let archive = self.folder_for(Role::Archive).await?;
                let to = &mut self.folders[archive];
                to.due = Instant::now();
                for uids in left.chunks(BATCH) {
                    self.imap.relocate(uids, &to.mailbox.name).await?;
                }
            }
            if !left.is_empty() || mails.len() < exists as usize || !self.shared.store().uids(id)?.is_empty() {
                self.folders.iter_mut().filter(|f| is_it(f)).for_each(|f| f.due = Instant::now());
                return Ok(());
            }
        }
        let Some(i) = self.folders.iter().position(is_it) else { return Ok(()) };
        let name = self.folders[i].mailbox.name.clone();
        self.enter(0).await?;
        self.imap.delete(&name).await
    }

    /// Whether the server shows any mail from before the last month.
    async fn shows_old(&mut self) -> Result<bool> {
        let month_ago = lihua_core::now() - 32 * DAY;
        let letters = |folder: &Folder| folder.mailbox.role != Role::Drafts;
        for i in (0..self.folders.len()).filter(|i| letters(&self.folders[*i])).collect::<Vec<_>>() {
            if self.open(i).await?.exists > 0 {
                let oldest = self.imap.page(1, 1).await?;
                if oldest.iter().any(|mail| mail.received.is_some_and(|at| at < month_ago)) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
