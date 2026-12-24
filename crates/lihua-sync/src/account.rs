//! One account over one connection: what the user changed goes to the server,
//! and what changed on the server comes into the store.

use std::{cell::Cell, collections::HashMap, fs, mem, rc::Rc, time::Duration};

use lihua_core::{
    Account, Problem, Role, Server, mime,
    store::{Location, Mailbox, ServerChange, Want},
};
use tokio::{
    sync::Notify,
    task::{spawn_blocking, yield_now},
    time::{Instant, sleep, sleep_until},
};

use crate::{
    Event, Shared,
    imap::{Fetched, Imap, Listed, Opened},
    mailboxes,
    net::{Error, Result},
    outbox, secrets,
};

/// How often to look at every mailbox. The inbox tells by itself.
const ROUND: Duration = Duration::from_secs(5 * 60);
/// How often to look at the inbox where it does not, and whether the network
/// is back.
const POLL: Duration = Duration::from_secs(60);
/// How soon to look again when the server is still putting mail away.
const SOON: Duration = Duration::from_secs(20);
/// What the first sync brings: this many messages from each mailbox, and of
/// those outside the inbox only the ones from this many days.
const MOST: u32 = 5_000;
const DAYS: i64 = 90;
/// The most messages to ask for or to change at once, so that the store fills
/// as the user watches and commands stay short.
const BATCH: usize = 100;
const BATCH_BYTES: u32 = 2 << 20;
/// Of a message larger than this only the beginning is downloaded.
const LARGE: u32 = 1 << 20;
const BEGINNING: u32 = 256 << 10;

const DAY: i64 = 24 * 60 * 60 * 1000;

/// What the rest of the engine asks of an account's session.
#[derive(Default)]
pub struct Signal {
    changed: Notify,
    refresh: Cell<bool>,
}

impl Signal {
    /// The store changed, so there may be something to tell the server.
    pub fn changed(&self) {
        self.changed.notify_one();
    }

    /// Look at everything now.
    pub fn refresh(&self) {
        self.refresh.set(true);
        self.changed.notify_one();
    }
}

/// Keeps an account and its server in step until it is stopped.
pub async fn keep(shared: Rc<Shared>, account: Account, server: Server, signal: Rc<Signal>) {
    let mut failures = 0;
    loop {
        failures += 1;
        let error = match Session::start(&shared, &account, &server, &signal).await {
            Ok(mut session) => match session.stay().await {
                Ok(()) => {
                    session.imap.logout().await;
                    failures = 0;
                    continue;
                }
                Err(error) => {
                    // Connections break. One that held for a while is worth
                    // another at once, and nothing to tell the user about.
                    if session.started.elapsed() > Duration::from_secs(60) {
                        failures = 0;
                    }
                    error
                }
            },
            Err(error) => error,
        };
        // Trying again changes nothing about these. A server may lock an
        // account after many wrong passwords, and the system may ask the user
        // each time the keychain is read.
        let lasting =
            matches!(error, Error::Password { .. } | Error::NoPasswords(_) | Error::NoPassword | Error::Keychain(_));
        if lasting || failures > 1 {
            if let Err(error) = shared.store().synced(&account.id, Some(&Problem::from(&error))) {
                eprintln!("lihua-sync: {error}");
            }
            shared.tell(Event::Changed);
        }
        // The network may be back any moment, but a server that said no is
        // left alone for longer.
        let most = if matches!(error, Error::Refused(..)) { ROUND } else { POLL };
        let pause = match failures {
            _ if lasting => Duration::from_secs(30 * 60),
            0 => Duration::ZERO,
            n => Duration::from_secs(5 << (n - 1).min(6)).min(most),
        };
        let asked = async {
            while !signal.refresh.take() {
                signal.changed.notified().await;
            }
        };
        tokio::select! {
            () = sleep(pause) => {}
            () = asked => failures = 0,
        }
    }
}

/// Brings an account and its server into step once.
pub async fn visit(shared: &Shared, account: &Account, server: &Server) -> Result<()> {
    let signal = Signal::default();
    let mut session = Session::start(shared, account, server, &signal).await?;
    session.catch_up().await?;
    session.imap.logout().await;
    Ok(())
}

/// Reads a password away from the engine's thread: the system may ask the
/// user first, and other accounts do not wait for the answer.
pub async fn password(account_id: &str) -> Result<String> {
    let id = account_id.to_owned();
    let found = spawn_blocking(move || secrets::get(&id)).await.map_err(|e| Error::Keychain(e.to_string()))?;
    found?.ok_or(Error::NoPassword)
}

/// A mailbox that is kept in step.
struct Folder {
    id: i64,
    name: String,
    role: Role,
    uid_validity: Option<u32>,
    /// New mail has this uid or a higher one. `None` before the first look.
    next: Option<u32>,
    /// Up to where the flags are known (CONDSTORE).
    mod_seq: Option<i64>,
    /// What the server said at the last look over this connection.
    last: Option<Opened>,
    /// How many messages the last look accounts for.
    count: u32,
    /// Since when the server has more messages than it lists.
    behind: Option<Instant>,
    /// Messages with a lower uid may be there without the server showing them.
    hidden_below: u32,
    /// Messages QQ Mail has stopped listing, lowest first. After something was
    /// moved out of a mailbox it may leave out others, for minutes or for
    /// hours, and does not count them either.
    left_out: Vec<u32>,
    /// When to look again.
    due: Instant,
    /// New mail that has not been downloaded, the newest at the end.
    queue: Vec<u32>,
    /// New mail the server did not hand over. The next look asks again.
    missed: Vec<u32>,
}

impl Folder {
    fn new(mailbox: &Mailbox) -> Folder {
        Folder {
            id: mailbox.id,
            name: mailbox.name.clone(),
            role: mailbox.role,
            uid_validity: mailbox.uid_validity,
            next: mailbox.uid_next,
            mod_seq: mailbox.mod_seq,
            last: None,
            count: 0,
            behind: None,
            hidden_below: 0,
            left_out: vec![],
            due: Instant::now(),
            queue: vec![],
            missed: vec![],
        }
    }

    fn leaves_out(&self, uid: u32) -> bool {
        self.left_out.binary_search(&uid).is_ok()
    }
}

/// Messages in one mailbox that change in the same way.
struct Batch {
    at: i64,
    change: ServerChange,
    /// Each with the copy to change.
    wants: Vec<(Want, Location)>,
}

struct Session<'a> {
    shared: &'a Shared,
    account: &'a Account,
    signal: &'a Signal,
    imap: Imap,
    listed: Vec<Listed>,
    /// The inbox first: whatever there is to do, it goes first there.
    folders: Vec<Folder>,
    /// Until everything was read once. That mail was there before Lihua.
    first: bool,
    done: u32,
    total: u32,
    started: Instant,
    /// What was refused over earlier connections was tried over this one.
    retried: bool,
    /// When to try over another one what was refused over this one.
    again: Option<Instant>,
}

impl<'a> Session<'a> {
    async fn start(
        shared: &'a Shared,
        account: &'a Account,
        server: &Server,
        signal: &'a Signal,
    ) -> Result<Session<'a>> {
        let imap = Imap::connect(server, &password(&account.id).await?).await?;
        shared.store().reached(&account.id)?;
        // There is a connection again.
        shared.store().retry_drafts(&account.id)?;
        let first = shared.store().account(&account.id)?.synced_at.is_none();
        signal.refresh.set(false);
        let mut session = Session {
            shared,
            account,
            signal,
            imap,
            listed: vec![],
            folders: vec![],
            first,
            done: 0,
            total: 0,
            started: Instant::now(),
            retried: false,
            again: None,
        };
        session.list().await?;
        Ok(session)
    }

    /// Learns which mailboxes there are.
    async fn list(&mut self) -> Result<()> {
        self.listed = self.imap.list().await?;
        let roles = mailboxes::roles(&self.listed, self.imap.is_gmail());
        let mailboxes = self.shared.store().set_mailboxes(&self.account.id, &roles)?;
        let mut known = mem::take(&mut self.folders);
        for role in [Role::Inbox, Role::Sent, Role::Archive, Role::Trash, Role::Spam] {
            let Some(mailbox) = mailboxes.iter().find(|m| m.role == role) else { continue };
            let folder = match known.iter().position(|f| f.id == mailbox.id) {
                Some(i) => known.swap_remove(i),
                None => Folder::new(mailbox),
            };
            self.folders.push(folder);
        }
        Ok(())
    }

    /// The mailbox for a role, made if the server has none.
    async fn folder_for(&mut self, role: Role) -> Result<usize> {
        let is_it = |folder: &Folder| folder.role == role;
        if let Some(i) = self.folders.iter().position(is_it) {
            return Ok(i);
        }
        // Another client may have made it since the last look.
        self.list().await?;
        if let Some(i) = self.folders.iter().position(is_it) {
            return Ok(i);
        }
        let (name, attribute) = mailboxes::new(role);
        let mut made = self.imap.create(name, attribute).await;
        // Some want every mailbox under the inbox. Tencent may have made it
        // before, and only hide it.
        if matches!(made, Err(Error::Refused(..))) && !self.imap.tencent {
            made = self.imap.create(&mailboxes::under_inbox(name, &self.listed), attribute).await;
        }
        let why = match made {
            Ok(()) | Err(Error::Refused(..)) if self.imap.tencent => {
                "turn on 收取“我的文件夹” in its settings on the web".to_owned()
            }
            Ok(()) => "it does not list what it has made".to_owned(),
            Err(Error::Refused(_, said)) => said,
            Err(error) => return Err(error),
        };
        self.list().await?;
        self.folders.iter().position(is_it).ok_or_else(|| Error::Hidden(self.imap.host.clone(), name, why))
    }

    /// Opens a mailbox anew, to hear how it is now. What the store knows of it
    /// is forgotten when the server has numbered it anew.
    async fn open(&mut self, i: usize) -> Result<Opened> {
        let opened = self.imap.open(&self.folders[i].name).await?;
        let folder = &mut self.folders[i];
        if folder.uid_validity.is_some_and(|known| known != opened.uid_validity) {
            self.shared.store().mailbox_renumbered(folder.id)?;
            (folder.uid_validity, folder.next, folder.mod_seq, folder.last) = (None, None, None, None);
            folder.due = Instant::now();
            folder.queue.clear();
            folder.missed.clear();
        }
        if folder.uid_validity.is_none() {
            // Kept from the start: a first sync may end before it is over.
            self.shared.store().mailbox_read(folder.id, opened.uid_validity, None, None)?;
            folder.uid_validity = Some(opened.uid_validity);
        }
        Ok(opened)
    }

    /// Opens a mailbox unless it is open. False when the uids that were known
    /// in it are void.
    async fn enter(&mut self, i: usize) -> Result<bool> {
        if self.imap.opened.as_ref() == Some(&self.folders[i].name) {
            return Ok(true);
        }
        let known = self.folders[i].uid_validity;
        let opened = self.open(i).await?;
        Ok(known.is_none_or(|known| known == opened.uid_validity))
    }

    /// Keeps the account in step for as long as the connection holds, or until
    /// it is time to try another one.
    async fn stay(&mut self) -> Result<()> {
        while self.again.is_none_or(|again| again > Instant::now()) {
            self.catch_up().await?;
            self.wait().await?;
        }
        Ok(())
    }

    /// Works until neither side has anything to tell the other.
    async fn catch_up(&mut self) -> Result<()> {
        loop {
            self.push().await?;
            let now = Instant::now();
            let due = self.folders.iter().position(|f| f.due <= now);
            let queued = self.folders.iter().position(|f| !f.queue.is_empty());
            match (due, queued) {
                // New mail in the inbox comes before a look at the archive,
                // except at first, when the user wants to know how much there is.
                (Some(due), Some(queued)) if queued < due && !self.first => self.download(queued).await?,
                (Some(due), _) => self.look(due).await?,
                (None, Some(queued)) => self.download(queued).await?,
                (None, None) => match self.file_sent().await {
                    Ok(true) => {}
                    Ok(false) => break,
                    // What was sent stays here for the next time.
                    Err(error @ (Error::Refused(..) | Error::Hidden(..))) => {
                        eprintln!("lihua-sync: sent mail is not filed: {error}");
                        break;
                    }
                    Err(error) => return Err(error),
                },
            }
        }
        // Every mailbox has been read, so what is missing now has not just
        // moved from one to another. What QQ Mail leaves out may be back any
        // moment: it is gone only if it has turned up somewhere else.
        for folder in self.folders.iter_mut().filter(|f| !f.left_out.is_empty()) {
            let moved = self.shared.store().elsewhere(folder.id, &folder.left_out)?;
            self.shared.store().server_gone(folder.id, &moved)?;
            folder.left_out.retain(|uid| !moved.contains(uid));
        }
        let wants = self.shared.store().wants(&self.account.id)?;
        for want in wants.iter().filter(|w| w.locations.is_empty()) {
            self.shared.store().drop_want(want)?;
        }
        self.shared.store().settle(&self.account.id)?;
        self.shared.store().synced(&self.account.id, None)?;
        self.first = false;
        self.shared.tell(Event::Changed);
        Ok(())
    }

    /// Waits until there may be something to do.
    async fn wait(&mut self) -> Result<()> {
        // Something may have come since the last look.
        let opened = self.open(0).await?;
        if self.folders[0].last != Some(opened) {
            self.folders[0].due = Instant::now();
            return Ok(());
        }
        let round = self.folders.iter().map(|f| f.due).chain(self.again).min().unwrap_or_else(Instant::now);
        let round = if self.imap.can_idle() { round } else { round.min(Instant::now() + POLL) };
        let (shared, account, signal, folders) = (self.shared, self.account, self.signal, &self.folders);
        let until = async {
            tokio::select! {
                () = sleep_until(round) => {}
                () = called(shared, account, signal, folders) => {}
            }
        };
        if !self.imap.can_idle() {
            until.await;
        } else if self.imap.idle(until).await? {
            self.folders[0].due = Instant::now();
        }
        if signal.refresh.take() {
            self.folders.iter_mut().for_each(|f| f.due = Instant::now());
            self.again = self.again.map(|_| Instant::now());
        }
        Ok(())
    }

    /// Asks what has changed in a mailbox since the last look, and queues what
    /// is new.
    async fn look(&mut self, i: usize) -> Result<()> {
        let opened = self.open(i).await?;
        let folder = &mut self.folders[i];
        folder.due = Instant::now() + ROUND;
        folder.queue.append(&mut folder.missed);
        if opened.mod_seq.is_some() && folder.last == Some(opened) && folder.count == opened.exists {
            return Ok(());
        }
        let Folder { id, role, next, behind, .. } = *folder;
        let known = self.shared.store().uids(id)?;
        let (listed, whole) = self.list_mail(i, opened, &known).await?;

        // One may have come after the mailbox was opened.
        let exists = listed.last().map_or(0, |mail| mail.number).max(opened.exists);
        // A whole list leaves out no number up to the last. Where it does, the
        // server is behind: QQ Mail counts new mail a minute or two before it
        // hands it over. Such a list says nothing about what is gone.
        let missing = match listed.first() {
            _ if whole.is_none() => 0,
            Some(first) => (exists + 1).saturating_sub(first.number + listed.len() as u32),
            None => exists,
        };
        // What it leaves out may still come. So the next look for new mail
        // starts at the first gap, however old that is.
        let first = listed.first().map_or(0, |mail| mail.number);
        let unbroken = listed.iter().zip(first..).take_while(|(mail, at)| whole.is_none() || mail.number == *at);
        let from = unbroken.last().map_or(1, |(mail, _)| mail.uid + 1);
        let behind = (missing > 0).then(|| behind.unwrap_or_else(Instant::now)).filter(|at| at.elapsed() < ROUND);
        let whole = whole.filter(|_| behind.is_none());

        let (mut flags, mut gone, mut left_out) = (vec![], vec![], vec![]);
        for (uid, seen) in &known {
            match listed.binary_search_by_key(uid, |mail| mail.uid).map(|at| listed[at].flags) {
                Ok(now) if now.deleted => gone.push(*uid),
                Ok(now) if now.seen != *seen => flags.push((*uid, now.seen)),
                Err(_) if self.imap.tencent => left_out.push(*uid),
                Err(_) if whole.is_some_and(|from| *uid >= from) => gone.push(*uid),
                _ => {}
            }
        }
        self.shared.store().server_flags(id, &flags)?;
        if !gone.is_empty() {
            self.shared.store().server_gone(id, &gone)?;
        }
        if !gone.is_empty() || left_out.iter().any(|uid| !self.folders[i].leaves_out(*uid)) {
            // They may have moved to any of the others.
            self.folders.iter_mut().filter(|f| f.id != id).for_each(|f| f.due = Instant::now());
        }
        self.folders[i].left_out = left_out;

        let recent = lihua_core::now() - DAYS * DAY;
        let is_new = |mail: &&Fetched| match next {
            // One that QQ Mail has left out so far may have a low uid.
            Some(_) if self.imap.tencent && role == Role::Inbox => !(mail.flags.deleted || mail.flags.draft),
            Some(next) => mail.uid >= next,
            None => role == Role::Inbox || mail.received.is_none_or(|at| at >= recent),
        };
        let queue = &self.folders[i].queue;
        let is_known = |uid: &u32| known.binary_search_by_key(uid, |(uid, _)| *uid).is_ok() || queue.contains(uid);
        let new: Vec<u32> = listed.iter().filter(is_new).map(|mail| mail.uid).filter(|uid| !is_known(uid)).collect();
        self.total += new.len() as u32;

        let folder = &mut self.folders[i];
        folder.next = Some(from.max(next.unwrap_or(1)));
        (folder.mod_seq, folder.last, folder.behind) = (opened.mod_seq, Some(opened), behind);
        folder.count = exists - missing;
        if behind.is_some() {
            folder.due = Instant::now() + SOON;
        }
        folder.queue.extend(new);
        self.note_progress(i)
    }

    /// The messages in a mailbox that was just opened, with their flags: all
    /// that are new or have changed, at least. With it comes from which uid on
    /// the list is whole, so that known messages it leaves out are gone.
    ///
    /// SEARCH and QRESYNC would tell the same in fewer words, but what iCloud,
    /// QQ Mail and NetEase answer to them is not to be relied on.
    async fn list_mail(
        &mut self,
        i: usize,
        opened: Opened,
        known: &[(u32, bool)],
    ) -> Result<(Vec<Fetched>, Option<u32>)> {
        let Folder { role, next, mod_seq, last, count, hidden_below, .. } = self.folders[i];
        if opened.exists == 0 {
            return Ok((vec![], Some(hidden_below)));
        }
        let Some(next) = next else {
            // From Trash and Spam only mail is wanted that the store has, and
            // at first it has none.
            let most = if self.first && matches!(role, Role::Trash | Role::Spam) { 1 } else { MOST };
            let listed = self.imap.latest(opened.exists.saturating_sub(most) + 1).await?;
            let whole = if opened.exists > most { listed.first().map(|mail| mail.uid) } else { Some(0) };
            return Ok((listed, whole));
        };
        let first = known.first().map_or(next, |(uid, _)| next.min(*uid));
        // If the last look accounts for all there was, it is enough to ask what
        // has changed. What is gone shows in the number of messages.
        let complete = last.is_some_and(|last| last.exists == count);
        if let Some(since) = mod_seq.filter(|_| complete && self.imap.has("CONDSTORE")) {
            let listed = self.imap.flags(first, Some(since)).await?;
            let new = listed.iter().filter(|mail| mail.uid >= next).count() as u32;
            if count + new == opened.exists {
                return Ok((listed, None));
            }
        }
        let listed = self.imap.flags(first, None).await?;
        if let Some(oldest) = listed.first()
            && self.imap.may_hide_some(opened.exists)
        {
            self.folders[i].hidden_below = oldest.uid;
        }
        Ok((listed, Some(self.folders[i].hidden_below)))
    }

    /// Notes how far a mailbox has been read, once all of it has been.
    fn note_progress(&mut self, i: usize) -> Result<()> {
        let folder = &self.folders[i];
        if let Some(validity) = folder.uid_validity.filter(|_| folder.queue.is_empty()) {
            // The next connection asks again for what is missing.
            let next = folder.missed.iter().copied().chain(folder.next).min();
            self.shared.store().mailbox_read(folder.id, validity, next, folder.mod_seq)?;
        }
        Ok(())
    }

    /// Asks for new messages in the mailbox that is open.
    ///
    /// A server may list messages that it cannot hand over, and then refuses
    /// whatever is asked together with them: Gmail and Yahoo are known for it.
    /// Those must not keep the others from coming.
    async fn fetch(
        &mut self,
        i: usize,
        uids: &[u32],
        ask: impl AsyncFn(&mut Imap, &[u32]) -> Result<Vec<Fetched>>,
    ) -> Result<Vec<Fetched>> {
        let found = match ask(&mut self.imap, uids).await {
            Err(refused @ Error::Refused(..)) => {
                // A server in trouble also refuses what it had no trouble with
                // before. One byte is enough to see.
                let known = self.shared.store().uids(self.folders[i].id)?.last().map(|(uid, _)| *uid);
                if let Some(uid) = known {
                    self.imap.bodies(&[uid], Some((0, 1))).await?;
                }
                let mut found = vec![];
                for uid in uids {
                    match ask(&mut self.imap, &[*uid]).await {
                        Err(Error::Refused(..)) => {}
                        one => found.extend(one?),
                    }
                }
                if found.is_empty() && known.is_none() {
                    return Err(refused);
                }
                found
            }
            all => all?,
        };
        let missed = uids.iter().filter(|uid| found.iter().all(|mail| mail.uid != **uid));
        self.folders[i].missed.extend(missed);
        Ok(found)
    }

    /// Downloads the newest of what is queued in a mailbox.
    async fn download(&mut self, i: usize) -> Result<()> {
        if !self.enter(i).await? {
            return Ok(());
        }
        let folder = &mut self.folders[i];
        let (id, role) = (folder.id, folder.role);
        let uids = folder.queue.split_off(folder.queue.len().saturating_sub(BATCH));
        let mut new = vec![];
        for mail in self.fetch(i, &uids, Imap::summaries).await? {
            if mail.flags.deleted || mail.flags.draft {
                continue;
            }
            let header = mail.text.as_deref().unwrap_or_default();
            let (role, at) = (role_of(&mail, role), (id, mail.uid));
            if self.shared.store().locate(&self.account.id, role, at, mail.flags.seen, header)? {
                continue;
            }
            // Mail that was old when it was put here is no news.
            let old = role != Role::Inbox && mail.received.is_some_and(|at| at < lihua_core::now() - DAYS * DAY);
            if !old && !matches!(role, Role::Trash | Role::Spam) {
                new.push(mail);
            }
        }

        // The rest goes back to wait for its turn.
        let mut bytes = 0;
        let fits = |mail: &&Fetched| {
            let fits = bytes < BATCH_BYTES;
            bytes += if mail.size > LARGE { BEGINNING } else { mail.size };
            fits
        };
        let rest = new.len() - new.iter().rev().take_while(fits).count();
        self.folders[i].queue.extend(new.drain(..rest).map(|mail| mail.uid));

        let (large, whole): (Vec<&Fetched>, Vec<_>) = new.iter().partition(|mail| mail.size > LARGE);
        let mut bodies = HashMap::new();
        for (mails, part) in [(whole, None), (large, Some((0, BEGINNING)))] {
            if !mails.is_empty() {
                let uids: Vec<u32> = mails.iter().map(|mail| mail.uid).collect();
                let found = self.fetch(i, &uids, async |imap, uids| imap.bodies(uids, part).await).await?;
                bodies.extend(found.into_iter().filter_map(|mail| Some((mail.uid, mail.text?))));
            }
        }
        for mail in new {
            let received = mail.received.unwrap_or_else(lihua_core::now);
            let read = bodies.remove(&mail.uid).and_then(|raw| mime::read(&raw, received, mail.size > LARGE));
            let Some(incoming) = read else { continue };
            let (role, at) = (role_of(&mail, role), Some((id, mail.uid)));
            let arrived =
                self.shared.store().arrive(&self.account.id, role, at, mail.flags.seen, self.first, &incoming)?;
            if arrived.notify {
                let (thread_id, message_id) = (arrived.thread_id, arrived.message_id);
                self.shared.tell(Event::Arrived { thread_id, message_id });
            }
            // Others on this thread get a turn between two messages.
            yield_now().await;
        }
        self.note_progress(i)?;
        self.shared.tell(Event::Changed);
        if self.first {
            self.done = self.total - self.folders.iter().map(|f| f.queue.len() as u32).sum::<u32>();
            let account_id = self.account.id.clone();
            self.shared.tell(Event::Progress { account_id, done: self.done, total: self.total });
        }
        Ok(())
    }

    /// Tells the server what the user changed.
    async fn push(&mut self) -> Result<()> {
        // What was moved on another device since the last connection shows once
        // every mailbox was looked at.
        if self.folders.iter().any(|f| f.last.is_none()) {
            return Ok(());
        }
        let retry = !mem::replace(&mut self.retried, true);
        // Flags first: what has moved has another uid.
        for moves in [false, true] {
            let mut work: Vec<Batch> = vec![];
            let wants = self.shared.store().wants(&self.account.id)?;
            for mut want in wants {
                let its_turn = matches!(want.change, ServerChange::Move(_)) == moves && (want.tries == 0 || retry);
                // Without a place, it was moved on another device. Where to is
                // known after a full round.
                want.locations.retain(|at| shows(&self.folders, at));
                if !its_turn || want.locations.is_empty() {
                    continue;
                }
                let copies = self.copies(&want);
                if copies.is_empty() {
                    self.shared.store().drop_want(&want)?;
                }
                for copy in copies {
                    let (at, change) = (copy.mailbox_id, want.change);
                    match work.iter_mut().find(|batch| batch.at == at && batch.change == change) {
                        Some(batch) => batch.wants.push((want.clone(), copy)),
                        None => work.push(Batch { at, change, wants: vec![(want.clone(), copy)] }),
                    }
                }
            }
            for Batch { at, change, wants } in work {
                for wants in wants.chunks(BATCH) {
                    let told = match change {
                        ServerChange::Seen(seen) => self.mark(at, seen, wants).await,
                        ServerChange::Move(to) => self.relocate(at, to, wants).await,
                    };
                    let error = match told {
                        Err(error @ (Error::Refused(..) | Error::Hidden(..))) => Problem::from(&error),
                        told => {
                            told?;
                            continue;
                        }
                    };
                    for (want, _) in wants {
                        self.shared.store().want_failed(want, &error)?;
                    }
                    // The first time a new connection may be all it takes: QQ
                    // Mail is said to list the same mailboxes throughout one.
                    let is_news = wants.iter().all(|(want, _)| want.tries == 0);
                    let again = self.started + if is_news { POLL } else { ROUND };
                    self.again = Some(self.again.unwrap_or(again).min(again));
                }
            }
        }
        Ok(())
    }

    /// The copies of a message that have to change for what the user wants.
    fn copies(&self, want: &Want) -> Vec<Location> {
        let copies = |which: &dyn Fn(&Location) -> bool| -> Vec<Location> {
            let known = want.locations.iter().filter(|l| self.folders.iter().any(|f| f.id == l.mailbox_id));
            known.filter(|l| which(l)).cloned().collect()
        };
        let thrown = |l: &Location| matches!(l.role, Role::Spam | Role::Trash);
        let first_of = |either: Vec<Location>, or: &dyn Fn(&Location) -> bool| {
            if either.is_empty() { copies(or) } else { either }
        };
        let mut found = match want.change {
            ServerChange::Seen(seen) => copies(&|l| l.seen != seen),
            ServerChange::Move(Role::Inbox) if want.locations.iter().any(|l| l.role == Role::Inbox) => vec![],
            // One in the inbox is enough, whatever the number of copies.
            ServerChange::Move(Role::Inbox) => {
                let mut one = first_of(copies(&thrown), &|l| l.role == Role::Archive);
                one.truncate(1);
                one
            }
            ServerChange::Move(Role::Archive) => first_of(copies(&|l| l.role == Role::Inbox), &thrown),
            ServerChange::Move(to) => copies(&|l| l.role != to && l.role != Role::Sent),
        };
        if self.imap.is_gmail() {
            // There they are labels on one message.
            found.truncate(1);
        }
        found
    }

    async fn mark(&mut self, at: i64, seen: bool, wants: &[(Want, Location)]) -> Result<()> {
        let at = self.folders.iter().position(|f| f.id == at);
        // With new uids, the next round finds the messages and tries again.
        let Some(at) = at else { return Ok(()) };
        if !self.enter(at).await? {
            return Ok(());
        }
        self.imap.mark(&uids(wants), seen).await?;
        for (want, copy) in wants {
            let marked = if self.imap.is_gmail() { &*want.locations } else { std::slice::from_ref(copy) };
            for copy in marked {
                self.shared.store().server_marked(want, copy, seen)?;
            }
        }
        Ok(())
    }

    async fn relocate(&mut self, from: i64, to: Role, wants: &[(Want, Location)]) -> Result<()> {
        let to = self.folder_for(to).await?;
        let from = self.folders.iter().position(|f| f.id == from);
        let Some(from) = from else { return Ok(()) };
        if !self.enter(from).await? {
            return Ok(());
        }
        let Folder { id: to_id, name: ref to_name, role: to_role, .. } = self.folders[to];
        // Whatever is taken out of Gmail's All Mail is deleted. It gets the
        // inbox's label and stays.
        let stays = self.imap.is_gmail() && self.folders[from].role == Role::Archive && to_role == Role::Inbox;
        // What is there in Trash or Spam is nowhere else.
        let alone = self.imap.is_gmail() && matches!(to_role, Role::Trash | Role::Spam);
        let moved = if stays {
            self.imap.copy(&uids(wants), to_name).await?
        } else {
            self.imap.relocate(&uids(wants), to_name).await?
        };
        let moved: HashMap<u32, u32> = moved.into_iter().collect();
        for (want, location) in wants {
            let from = (!stays).then_some(location);
            let to = moved.get(&location.uid).map(|uid| (to_id, *uid));
            self.shared.store().server_moved(want, from, to)?;
            for other in want.locations.iter().filter(|other| alone && *other != location) {
                self.shared.store().server_gone(other.mailbox_id, &[other.uid])?;
            }
        }
        if moved.len() < wants.len() {
            // The server does not say where they are now, so look.
            self.folders[to].due = Instant::now();
        }
        if !stays {
            // That they are missing there now is no news.
            let (from, left) = (&mut self.folders[from], wants.len() as u32);
            from.count = from.count.saturating_sub(left);
            if let Some(last) = &mut from.last {
                last.exists = last.exists.saturating_sub(left);
            }
        }
        self.shared.tell(Event::Changed);
        Ok(())
    }

    /// Puts what was sent into the server's Sent mailbox, unless it is there:
    /// some servers do it themselves. True when there is a reason to look again.
    async fn file_sent(&mut self) -> Result<bool> {
        let files = outbox::to_file(self.shared.store().dir(), &self.account.id);
        if files.is_empty() {
            return Ok(false);
        }
        let sent = self.folder_for(Role::Sent).await?;
        self.look(sent).await?;
        while !self.folders[sent].queue.is_empty() {
            self.download(sent).await?;
        }
        if self.folders[sent].behind.is_some() {
            // It may have been filed already, and not show yet.
            return Ok(false);
        }
        for (message_id, file) in files {
            let filed = self.shared.store().locations(&message_id)?.iter().any(|l| l.role == Role::Sent);
            if !filed {
                let raw = fs::read(&file).map_err(lihua_core::Error::Io)?;
                self.imap.append(&self.folders[sent].name, &raw).await?;
                self.folders[sent].due = Instant::now();
            }
            fs::remove_file(&file).map_err(lihua_core::Error::Io)?;
        }
        Ok(true)
    }
}

/// Whether the server lists a message where it was, so that it can be told to
/// change it.
fn shows(folders: &[Folder], at: &Location) -> bool {
    !folders.iter().any(|f| f.id == at.mailbox_id && f.leaves_out(at.uid))
}

/// Ends when there is something for the server to hear, or the user asks for
/// new mail.
async fn called(shared: &Shared, account: &Account, signal: &Signal, folders: &[Folder]) {
    loop {
        let wants = shared.store().wants(&account.id).unwrap_or_default();
        let news = wants.iter().any(|want| want.tries == 0 && want.locations.iter().any(|at| shows(folders, at)));
        if news || signal.refresh.get() {
            return;
        }
        signal.changed.notified().await;
    }
}

/// Which mailbox a message counts as being in. Gmail's archive is everything
/// there is, wherever it is.
fn role_of(mail: &Fetched, mailbox: Role) -> Role {
    let labelled = |name: &str| mail.labels.iter().any(|label| label == name);
    match mailbox {
        Role::Archive if labelled("\\Sent") => Role::Sent,
        Role::Archive if labelled("\\Inbox") => Role::Inbox,
        mailbox => mailbox,
    }
}

fn uids(wants: &[(Want, Location)]) -> Vec<u32> {
    wants.iter().map(|(_, at)| at.uid).collect()
}
