//! The user's drafts lie at the mail service too, for their other mail programs.
//! What they do with one there comes here, and the other way round.

use std::{collections::HashSet, mem};

use lihua_core::{Account, Draft, Held, Role, mime, store::DraftCopy};
use tokio::time::Instant;
use tracing::warn;

use super::{BATCH, DAY, Session, Signal};
use crate::{
    Shared,
    net::{Error, Result},
    outbox,
    service::{Opened, Service},
    smtp::Failure,
};

/// Drafts from before this may be out of sight and not gone, where a service shows
/// only the mail of the last 30 days.
const IN_SIGHT: i64 = 29 * DAY;

/// Versions of drafts that this connection was to put there, or to take away. Each
/// is tried once, so that what a server refuses or never shows does not go to it
/// again and again.
pub(super) type Tried = HashSet<(String, Task)>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Task {
    Put,
    Take,
}

/// What is left to do.
#[derive(Default)]
pub(super) struct Left {
    /// The drafts to put there, each with when that may be.
    pub drafts: Vec<(Draft, i64)>,
    /// What to take away.
    pub copies: Vec<DraftCopy>,
}

pub(super) fn left(shared: &Shared, account: &Account, tried: &Tried) -> Result<Left> {
    let mut drafts = shared.store().uncopied(&account.id)?;
    drafts.retain(|(draft, _)| !tried.contains(&(draft.version.clone(), Task::Put)));
    let mut copies = shared.store().stale_copies(&account.id)?;
    copies.retain(|copy| !tried.contains(&(copy.version.clone(), Task::Take)));
    Ok(Left { drafts, copies })
}

/// Whether a draft may be put there that is to rest until then.
pub(super) fn is_ripe(signal: &Signal, at: i64) -> bool {
    signal.leaving.get() || at <= lihua_core::now()
}

impl<S: Service> Session<'_, S> {
    /// Asks which drafts are in a mailbox that was just opened, and queues what is
    /// new.
    pub(super) async fn look_at_drafts(&mut self, i: usize, opened: Opened) -> Result<()> {
        let mails = if opened.exists > 0 { self.service.all().await? } else { vec![] };
        // Not every program marks its drafts as such, and some leave the old
        // versions of one there, marked as deleted.
        let listed: HashSet<u32> = mails.iter().filter(|mail| !mail.flags.deleted).map(|mail| mail.uid).collect();
        let copies = self.shared.store().copies(&self.account.id)?;
        let is_there = |copy: &DraftCopy| copy.uid.is_some_and(|uid| listed.contains(&uid));
        let (there, mut lost): (Vec<_>, Vec<_>) = copies.into_iter().partition(is_there);
        let known: HashSet<u32> = there.iter().filter_map(|copy| copy.uid).collect();
        let mut new: Vec<u32> = listed.difference(&known).copied().collect();
        new.sort_unstable();

        // A server may not have said which uid a copy got, or has numbered all of
        // them anew. Their Message-IDs tell.
        if lost.iter().any(|copy| copy.uid.is_none()) {
            for uids in new.clone().chunks(BATCH) {
                for mail in self.fetch(i, uids, false, S::summaries).await?.0 {
                    let header = mail.text.as_deref().and_then(|header| mime::read(header, 0, Held::Nothing));
                    let is_it = |copy: &mut DraftCopy| {
                        copy.uid.is_none() && header.as_ref().is_some_and(|header| header.rfc_id == copy.rfc_id)
                    };
                    if let Some(copy) = lost.extract_if(.., is_it).next() {
                        self.shared.store().copy_is_at(&copy, (self.folders[i].mailbox.id, mail.uid))?;
                        new.retain(|uid| *uid != mail.uid);
                    }
                }
            }
        }

        // As long as it counts more than it lists, nothing is gone. And what QQ
        // Mail does not list may be back any moment.
        let is_whole = mails.len() >= opened.exists as usize;
        if !is_whole || self.service.ways().tencent {
            lost.clear();
        } else if self.service.ways().may_hide_old {
            let shown = lihua_core::now() - IN_SIGHT;
            let store = self.shared.store();
            lost.retain(|copy| store.draft(&copy.draft_id).map_or(true, |draft| draft.updated_at > shown));
        }
        self.gone = lost;

        self.total += new.len() as u32;
        let folder = &mut self.folders[i];
        folder.queue = new;
        folder.last = Some(opened);
        folder.mailbox.mod_seq = opened.mod_seq;
        folder.mailbox.count = is_whole.then_some(opened.exists);
        self.note_drafts(i)
    }

    /// Takes in the newest of those that are new, from the mailbox that is open.
    pub(super) async fn take_in_draft(&mut self, i: usize) -> Result<()> {
        let Some(uid) = self.folders[i].queue.pop() else { return Ok(()) };
        let mailbox = self.folders[i].mailbox.id;
        let raw = match self.service.whole(uid).await {
            Err(Error::Refused(..)) => None,
            raw => raw?,
        };
        match raw.and_then(|raw| mime::read(&raw, lihua_core::now(), Held::Whole)) {
            Some(mail) => {
                self.read_answered(&mail.references).await?;
                // One that is gone and has the same id was the version before it.
                let before = self.gone.iter().position(|copy| copy.rfc_id == mail.rfc_id);
                let before = before.map(|at| self.gone.remove(at));
                self.shared.store().take_in(&self.account.id, (mailbox, uid), &mail, before.as_ref())?;
            }
            None => self.folders[i].missed.push(uid),
        }
        self.note_drafts(i)?;
        self.tell_progress();
        Ok(())
    }

    /// Gets what the letter says that a draft answers. Without that, nobody can
    /// tell which of the words in the draft are only quoted.
    async fn read_answered(&mut self, references: &[String]) -> Result<()> {
        let answered = self.shared.store().last_of(&self.account.id, references)?;
        let waits = self.shared.store().wait_for_words(answered.as_slice())?;
        while !waits.is_empty() {
            match self.read_on(i64::MIN, true).await {
                Ok(true) => {}
                Ok(false) | Err(Error::Refused(..)) => break,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Once all that is new is here, what is gone there is gone here too. What the
    /// server did not hand over may be the next version of it.
    fn note_drafts(&mut self, i: usize) -> Result<()> {
        if self.folders[i].queue.is_empty() && self.folders[i].missed.is_empty() {
            self.shared.store().copies_gone(&mem::take(&mut self.gone))?;
        }
        self.note_progress(i)
    }

    /// Puts the next draft there that was written here, or takes away what has left
    /// or was thrown away. False when there is nothing to do.
    pub(super) async fn copy_drafts(&mut self) -> Result<bool> {
        let Left { drafts, copies } = left(self.shared, self.account, &self.tried)?;
        let done = if let Some((draft, _)) = drafts.first().filter(|(_, at)| is_ripe(self.signal, *at)) {
            self.tried.insert((draft.version.clone(), Task::Put));
            self.put_draft(draft).await
        } else if !copies.is_empty() {
            self.tried.extend(copies.iter().map(|copy| (copy.version.clone(), Task::Take)));
            self.take_drafts(&copies).await
        } else {
            return Ok(false);
        };
        match done {
            // Only other programs miss it.
            Err(error) if !matches!(error, Error::Lost(..)) => {
                warn!(account = self.account.id, "a draft is not the same at the mail service: {error}");
                Ok(true)
            }
            done => done.map(|()| true),
        }
    }

    async fn put_draft(&mut self, draft: &Draft) -> Result<()> {
        // It has what it answers under it, as the letter will.
        let why = |(Failure::Waits(error) | Failure::NotSent(error) | Failure::Unsure(error))| error;
        outbox::take_along(self.shared, draft).await.map_err(why)?;
        let is_there = self.folders.iter().any(|folder| folder.mailbox.role == Role::Drafts);
        if self.service.ways().gmail && !is_there {
            // It has one. The user does not want to see it in mail programs.
            let host = self.service.host().to_owned();
            return Err(Error::Hidden(host, "for drafts".into(), "its settings hide it".into()));
        }
        let i = self.folder_for(Role::Drafts).await?;
        let (copy, raw) = self.shared.store().copy(draft)?;
        let folder = &mut self.folders[i];
        // If the connection breaks now, the next one looks whether it is there.
        folder.mailbox.count = None;
        self.shared.store().mailbox_read(&folder.mailbox)?;
        match self.service.append(&folder.mailbox.name, true, &raw).await {
            Ok(Some(uid)) => self.shared.store().copy_is_at(&copy, (folder.mailbox.id, uid))?,
            Ok(None) => folder.due = Instant::now(),
            Err(error) => {
                if matches!(error, Error::Refused(..)) {
                    self.shared.store().forget_copies(&[copy])?;
                }
                return Err(error);
            }
        }
        Ok(())
    }

    async fn take_drafts(&mut self, copies: &[DraftCopy]) -> Result<()> {
        let i = self.folder_for(Role::Drafts).await?;
        if !self.enter(i).await? {
            return Ok(());
        }
        let mut uids: Vec<u32> = copies.iter().filter_map(|copy| copy.uid).collect();
        if self.service.ways().gmail {
            // Old versions would pile up in Trash: what is deleted there from any
            // other mailbox goes to that one. It lets nobody move a draft, but a
            // copy in Trash takes the place of all others.
            let trash = self.folder_for(Role::Trash).await?;
            let copied = self.service.transfer(&uids, &self.folders[trash].mailbox.name, true).await?;
            self.service.remove(&uids).await?;
            uids = copied.into_iter().map(|(_, uid)| uid).collect();
            self.enter(trash).await?;
        }
        if !uids.is_empty() {
            self.service.remove(&uids).await?;
        }
        Ok(self.shared.store().forget_copies(copies)?)
    }
}
