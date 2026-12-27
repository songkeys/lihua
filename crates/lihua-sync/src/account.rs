//! One account over one connection: what the user changed goes to the server,
//! and what changed on the server comes into the store.

mod drafts;
mod folders;

use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    fs, mem,
    rc::Rc,
    time::Duration,
};

use lihua_core::{
    Account, Event, Held, Problem, Role, Server, mime,
    store::{DraftCopy, Flag, Flags, Letter, Location, Mailbox, ServerChange, Want},
};
use tokio::{
    sync::Notify,
    task::yield_now,
    time::{Instant, sleep, sleep_until, timeout},
};
use tracing::{error, warn};

use self::drafts::Tried;
use crate::{
    Shared,
    imap::{Fetched, Imap, Listed, Opened},
    mailboxes,
    net::{Error, Result},
    outbox,
};

/// How often to look at every mailbox. The inbox tells by itself.
const ROUND: Duration = Duration::from_secs(5 * 60);
/// How often to look at the inbox where it does not, and whether the network
/// is back.
const POLL: Duration = Duration::from_secs(60);
/// How soon to look again when the server is still putting mail away.
const SOON: Duration = Duration::from_secs(20);
/// The most messages to ask for or to change at once, so that the store fills
/// as the user watches and commands stay short.
const BATCH: usize = 100;
const BATCH_BYTES: u32 = 2 << 20;
/// Of a message larger than this only the beginning is downloaded.
const LARGE: u32 = 1 << 20;
const BEGINNING: u32 = 256 << 10;

/// Mail that was there before Lihua comes bit by bit, the newest first: lists
/// of this many messages, and what this many of them say. Files come when
/// somebody wants them, so of each no more than its beginning is read.
const PAGE: u32 = 500;
const LETTERS: usize = 32;
const MUCH: u32 = 128 << 10;
/// What letters from this last while say comes before the list of all others.
const RECENT: i64 = 30 * DAY;
/// How many bytes of it a day may bring, after twice as many on the first.
/// Gmail closes for the rest of the day at 2,500 MB.
const PACE: u64 = 1_000 << 20;
/// How often to look for new mail meanwhile.
const GLANCE: Duration = Duration::from_secs(10);
/// How many of the newest messages to look at for what has changed, before
/// looking at all of them.
const NEWEST: usize = 1_000;

const DAY: i64 = 24 * 60 * 60 * 1000;

/// What the rest of the engine asks of an account's session.
#[derive(Default)]
pub struct Signal {
    changed: Notify,
    refresh: Cell<bool>,
    leaving: Cell<bool>,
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

    /// Finish what is there to do, and stop.
    pub fn leave(&self) {
        self.leaving.set(true);
        self.changed.notify_one();
    }
}

/// Keeps an account and its server in step until it is told to leave.
pub async fn keep(shared: Rc<Shared>, account: Account, server: Server, signal: Rc<Signal>) {
    let mut failures = 0;
    loop {
        failures += 1;
        let error = match Session::start(&shared, &account, &server, &signal).await {
            Ok(mut session) => match session.stay().await {
                Ok(()) => {
                    session.imap.logout().await;
                    if signal.leaving.get() {
                        return;
                    }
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
        if signal.leaving.get() {
            return;
        }
        // Trying again changes nothing about these. A server may lock an
        // account after many wrong passwords, and the system may ask the user
        // each time the keychain is read.
        let lasting =
            matches!(error, Error::Password { .. } | Error::NoPasswords(_) | Error::NoPassword | Error::Keychain(_));
        if lasting || failures > 1 {
            if let Err(error) = shared.store().synced(&account.id, Some(&Problem::from(&error))) {
                error!("{error}");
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
            while !signal.refresh.take() && !signal.leaving.get() {
                signal.changed.notified().await;
            }
        };
        tokio::select! {
            () = sleep(pause) => {}
            () = asked => failures = 0,
        }
    }
}

/// Brings an account and its server into step once, and goes on with old mail for
/// so long.
pub async fn visit(shared: &Shared, account: &Account, server: &Server, patience: Duration) -> Result<()> {
    let signal = Signal::default();
    signal.leave();
    let mut session = Session::start(shared, account, server, &signal).await?;
    session.catch_up().await?;
    while session.started.elapsed() < patience && session.look_back().await? {
        session.catch_up().await?;
    }
    session.imap.logout().await;
    Ok(())
}

/// A mailbox that is kept in step.
struct Folder {
    /// How far it has been read. The store hears of it once all of that is here.
    mailbox: Mailbox,
    /// What the server said at the last look over this connection.
    last: Option<Opened>,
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
    /// What has to be asked for, the newest at the end.
    queue: Vec<u32>,
    /// What the server did not hand over. The next look asks again.
    missed: Vec<u32>,
}

impl Folder {
    fn new(mailbox: Mailbox) -> Folder {
        Folder {
            mailbox,
            last: None,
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

    /// Whether nothing has changed since the last look, which may have been over
    /// an earlier connection.
    fn is_as(&self, opened: &Opened) -> bool {
        let Mailbox { uid_validity, mod_seq, count, .. } = self.mailbox;
        let known = (uid_validity, mod_seq, count);
        opened.mod_seq.is_some() && known == (Some(opened.uid_validity), opened.mod_seq, Some(opened.exists))
    }
}

/// What a mailbox has, as far as the server was asked.
struct Look {
    /// Lowest uid first: what is new or has changed, at least.
    mails: Vec<Fetched>,
    /// Known messages from this uid on are gone if they are not among these.
    from: u32,
    /// These are all there are from the first that is known on.
    all: bool,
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
    listed_at: Instant,
    /// The inbox first: whatever there is to do, it goes first there. The drafts
    /// come last, for some answer what is in the others.
    folders: Vec<Folder>,
    /// Copies of drafts that are no longer where they were.
    gone: Vec<DraftCopy>,
    tried: Tried,
    /// Until the newest of every mailbox was listed once.
    first: bool,
    done: u32,
    total: u32,
    /// What came earlier is old mail, and nothing to tell the user about.
    since: i64,
    started: Instant,
    /// When there was last a look at whether something has come.
    glanced: Instant,
    /// What was refused over earlier connections was tried over this one.
    retried: bool,
    /// When to try over another one what was refused over this one.
    again: Option<Instant>,
    /// When to go on with old mail, once the server has refused some.
    later: Option<Instant>,
    /// Old mail has to wait: for that, or because the day has brought enough.
    held_up: bool,
}

impl<'a> Session<'a> {
    async fn start(
        shared: &'a Shared,
        account: &'a Account,
        server: &Server,
        signal: &'a Signal,
    ) -> Result<Session<'a>> {
        let imap = Imap::connect(server, &shared.password(account).await?, &shared.machine).await?;
        shared.store().reached(&account.id)?;
        // There is a connection again.
        shared.store().retry_drafts(&account.id)?;
        let synced_at = shared.store().account(&account.id)?.synced_at;
        signal.refresh.set(false);
        Ok(Session {
            shared,
            account,
            signal,
            imap,
            listed: vec![],
            listed_at: Instant::now(),
            folders: vec![],
            gone: vec![],
            tried: HashSet::new(),
            first: synced_at.is_none(),
            done: 0,
            total: 0,
            // Servers say to the second when something came, and may have been
            // late with it.
            since: synced_at.map_or_else(|| lihua_core::now() / 1000 * 1000, |at| at - DAY),
            started: Instant::now(),
            glanced: Instant::now(),
            retried: false,
            again: None,
            later: None,
            held_up: false,
        })
    }

    /// Learns which mailboxes there are, and which of them to look at.
    async fn list(&mut self) -> Result<()> {
        self.listed = self.imap.list().await?;
        let gmail = self.imap.is_gmail();
        let entries = mailboxes::entries(&self.listed, gmail);
        let mailboxes = self.shared.store().set_mailboxes(&self.account.id, &entries, gmail)?;
        let mut known = mem::take(&mut self.folders);
        let main = [Role::Inbox, Role::Sent, Role::Archive, Role::Trash, Role::Spam];
        let main = main.iter().filter_map(|role| mailboxes.iter().find(|m| m.role == *role));
        let own = mailboxes.iter().filter(|m| m.folder.is_some() || m.deleted);
        for mailbox in main.chain(own).chain(mailboxes.iter().find(|m| m.role == Role::Drafts)) {
            let mut folder = match known.iter().position(|f| f.mailbox.id == mailbox.id) {
                Some(i) => {
                    // How far it was read may be further than the store knows.
                    let Mailbox { name, folder, deleted, .. } = mailbox.clone();
                    let known = known.swap_remove(i);
                    Folder { mailbox: Mailbox { name, folder, deleted, ..known.mailbox }, ..known }
                }
                None => Folder::new(mailbox.clone()),
            };
            let status = self.listed.iter().find(|m| m.name == mailbox.name).and_then(|m| m.status);
            if let Some(status) = status.filter(|status| folder.missed.is_empty() && folder.is_as(status)) {
                folder.last = Some(status);
                folder.due = Instant::now() + ROUND;
            }
            self.folders.push(folder);
        }
        self.listed_at = Instant::now();
        Ok(())
    }

    /// The mailbox for a role, made if the server has none.
    async fn folder_for(&mut self, role: Role) -> Result<usize> {
        let is_it = |folder: &Folder| folder.mailbox.role == role;
        if let Some(i) = self.folders.iter().position(is_it) {
            return Ok(i);
        }
        // Another client may have made it since the last look.
        self.list().await?;
        if let Some(i) = self.folders.iter().position(is_it) {
            return Ok(i);
        }
        let (name, attribute) = mailboxes::new(role);
        let mut made = self.imap.create(name, Some(attribute)).await;
        // Some want every mailbox under the inbox. Tencent may have made it
        // before, and only hide it.
        if matches!(made, Err(Error::Refused(..))) && !self.imap.tencent {
            made = self.imap.create(&mailboxes::under_inbox(name, &self.listed), Some(attribute)).await;
        }
        let said = match made {
            Err(Error::Refused(_, said)) if !self.imap.tencent => Some(said),
            Err(Error::Refused(..)) => None,
            made => made.map(|()| None)?,
        };
        self.list().await?;
        self.folders.iter().position(is_it).ok_or_else(|| self.does_not_show(name, said))
    }

    /// Why there is no mailbox that should be there: what the server said, or that
    /// it does not list what it has made.
    fn does_not_show(&self, name: &str, said: Option<String>) -> Error {
        let hint = match self.imap.tencent {
            true => "turn on 收取“我的文件夹” in its settings on the web",
            false => "it does not list what it has made",
        };
        Error::Hidden(self.imap.host.clone(), name.to_owned(), said.unwrap_or_else(|| hint.to_owned()))
    }

    /// Opens a mailbox anew, to hear how it is now. What the store knows of it
    /// is forgotten when the server has numbered it anew.
    async fn open(&mut self, i: usize) -> Result<Opened> {
        let opened = self.imap.open(&self.folders[i].mailbox.name).await?;
        let Folder { mailbox, .. } = &mut self.folders[i];
        if mailbox.uid_validity.is_some_and(|known| known != opened.uid_validity) {
            let anew = self.shared.store().mailbox_renumbered(mailbox.id)?;
            self.folders[i] = Folder::new(anew);
        }
        let Folder { mailbox, .. } = &mut self.folders[i];
        if mailbox.uid_validity.is_none() {
            // Kept from the start: a first sync may end before it is over.
            mailbox.uid_validity = Some(opened.uid_validity);
            self.shared.store().mailbox_read(mailbox)?;
        }
        Ok(opened)
    }

    /// Opens a mailbox unless it is open. False when the uids that were known
    /// in it are void.
    async fn enter(&mut self, i: usize) -> Result<bool> {
        if self.imap.opened.as_ref() == Some(&self.folders[i].mailbox.name) {
            return Ok(true);
        }
        let known = self.folders[i].mailbox.uid_validity;
        let opened = self.open(i).await?;
        Ok(known.is_none_or(|known| known == opened.uid_validity))
    }

    /// Keeps the account in step for as long as the connection holds, or until
    /// it is time to try another one. Old mail comes when there is nothing else
    /// to do.
    async fn stay(&mut self) -> Result<()> {
        loop {
            if self.signal.refresh.take() {
                self.folders.iter_mut().for_each(|f| f.due = Instant::now());
                self.again = self.again.map(|_| Instant::now());
            }
            if self.again.is_some_and(|again| again <= Instant::now()) {
                return Ok(());
            }
            self.catch_up().await?;
            if self.signal.leaving.get() {
                return Ok(());
            }
            if !self.look_back().await? {
                self.wait().await?;
            } else if self.glanced.elapsed() > GLANCE {
                self.glance().await?;
            }
        }
    }

    /// Works until neither side has anything to tell the other.
    async fn catch_up(&mut self) -> Result<()> {
        let mut news = self.folders.is_empty();
        if news {
            self.list().await?;
        }
        loop {
            news |= self.push().await?;
            let now = Instant::now();
            let due = self.folders.iter().position(|f| f.due <= now);
            let queued = self.folders.iter().position(|f| !f.queue.is_empty());
            match (due, queued) {
                // New mail in the inbox comes before a look at the archive,
                // except at first, when the user wants to know how much there is.
                (Some(due), Some(queued)) if queued < due && !self.first => self.download(queued).await?,
                // One question may tell which of the others need no look.
                (Some(due), _) if due > 0 && self.listed_at < self.folders[due].due => self.list().await?,
                (Some(due), _) => self.look(due).await?,
                (None, Some(queued)) => self.download(queued).await?,
                (None, None) => {
                    let filed = match self.file_sent().await {
                        // What was sent stays here for the next time.
                        Err(error @ (Error::Refused(..) | Error::Hidden(..))) => {
                            warn!(account = self.account.id, "sent mail is not filed: {error}");
                            false
                        }
                        filed => filed?,
                    };
                    if !filed && !self.copy_drafts().await? {
                        break;
                    }
                }
            }
            news = true;
        }
        if !news {
            return Ok(());
        }
        // Every mailbox has been read, so what is missing now has not just
        // moved from one to another. What QQ Mail leaves out may be back any
        // moment, and little of it is gone for sure. As long as it counts more
        // than it lists, nothing is.
        for folder in self.folders.iter_mut().filter(|f| !f.left_out.is_empty() && f.behind.is_none()) {
            let gone = self.shared.store().surely_gone(folder.mailbox.id, &folder.left_out)?;
            self.shared.store().server_gone(folder.mailbox.id, &gone)?;
            folder.left_out.retain(|uid| !gone.contains(uid));
        }
        let wants = self.shared.store().wants(&self.account.id)?;
        for want in wants.iter().filter(|w| w.locations.is_empty()) {
            self.shared.store().drop_want(want)?;
        }
        while self.shared.store().settle(&self.account.id)? {
            // Others on this thread get a turn in between.
            yield_now().await;
        }
        self.shared.store().synced(&self.account.id, None)?;
        self.first = false;
        self.shared.tell(Event::Changed);
        Ok(())
    }

    /// Looks whether something has come since the last look at the inbox.
    async fn glance(&mut self) -> Result<bool> {
        let opened = self.open(0).await?;
        self.glanced = Instant::now();
        let news = self.folders[0].last != Some(opened);
        if news {
            self.folders[0].due = self.glanced;
        }
        Ok(news)
    }

    /// Waits until there may be something to do.
    async fn wait(&mut self) -> Result<()> {
        if self.glance().await? {
            return Ok(());
        }
        let round = self.folders.iter().map(|f| f.due).chain(self.again).min().unwrap_or_else(Instant::now);
        let round = if self.imap.can_idle() { round } else { round.min(Instant::now() + POLL) };
        let (shared, account, signal) = (self.shared, self.account, self.signal);
        let (folders, tried, may_read) = (&self.folders, &self.tried, !self.held_up);
        let until = async {
            tokio::select! {
                () = sleep_until(round) => {}
                () = called(shared, account, signal, folders, tried, may_read) => {}
            }
        };
        if !self.imap.can_idle() {
            until.await;
        } else if self.imap.idle(until).await? {
            self.folders[0].due = Instant::now();
        }
        Ok(())
    }

    /// Takes a step towards having all old mail here. First comes what the
    /// letters of the last month say, then the list of all others, and then what
    /// those say. Of what a server does not keep, it reads what a device waits
    /// for. False when nothing is left to do, or it has to wait.
    async fn look_back(&mut self) -> Result<bool> {
        let takes = mem::take(&mut self.imap.read) * DAY as u64 / PACE;
        let now = lihua_core::now();
        let is_enough = self.shared.store().account_read(&self.account.id, takes as i64)? > now + DAY;
        self.held_up = is_enough || self.later.is_some_and(|later| later > Instant::now());
        if self.held_up {
            return Ok(false);
        }
        let kept = self.shared.machine.keeps_since().unwrap_or(i64::MIN);
        let step = async {
            Ok(self.read_on(kept.max(now - RECENT), false).await?
                || self.list_on().await?
                || self.read_on(kept, false).await?
                || self.read_on(i64::MIN, true).await?)
        };
        match step.await {
            Err(error @ Error::Refused(..)) => {
                warn!(account = self.account.id, "old mail has to wait: {error}");
                self.later = Some(Instant::now() + ROUND);
                self.held_up = true;
                Ok(false)
            }
            step => step,
        }
    }

    /// Whether all of a mailbox is listed that is wanted here. Of Spam and Trash
    /// that is only the newest: what is older there is about to go, and stays on
    /// the server until then.
    fn is_listed(&self, mailbox: &Mailbox) -> Result<bool> {
        if mailbox.older == 0 || !mailbox.role.is_thrown() {
            return Ok(mailbox.older == 0);
        }
        Ok(self.shared.store().uids(mailbox.id)?.len() >= PAGE as usize)
    }

    /// Lists the next messages of a mailbox, from the newest to the oldest.
    /// False when all are listed.
    async fn list_on(&mut self) -> Result<bool> {
        let listed: Vec<bool> = self.folders.iter().map(|f| self.is_listed(&f.mailbox)).collect::<Result<_>>()?;
        let Some(i) = listed.iter().position(|listed| !listed) else { return Ok(false) };
        // What was deleted since has moved the others up. So this may show some
        // for the second time, but none are left out.
        let opened = self.open(i).await?;
        let last = self.folders[i].mailbox.older.min(opened.exists);
        let first = last.saturating_sub(PAGE - 1).max(1);
        let page = if last > 0 { self.imap.page(first, last).await? } else { vec![] };
        let known = self.shared.store().uids(self.folders[i].mailbox.id)?;
        let folder = &mut self.folders[i];
        let mut page: Vec<u32> = page.iter().filter(|mail| !mail.hidden()).map(|mail| mail.uid).collect();
        page.retain(|uid| known.binary_search_by_key(uid, |(uid, _)| *uid).is_err() && !folder.queue.contains(uid));
        folder.queue.splice(0..0, page);
        folder.mailbox.older = first - 1;
        self.note_progress(i)?;
        Ok(true)
    }

    /// Gets what the newest letters since then say that were only listed, or only
    /// those of them that somebody waits for. False when there are none.
    async fn read_on(&mut self, since: i64, waited_for: bool) -> Result<bool> {
        let unread = unread(self.shared, self.account, &self.folders, since, waited_for)?;
        let Some((i, mut letters)) = unread else { return Ok(false) };
        if !self.enter(i).await? {
            return Ok(true);
        }
        let uids: Vec<u32> = letters.keys().copied().collect();
        let beginnings = async |imap: &mut Imap, uids: &[u32]| imap.bodies(uids, Some((0, MUCH))).await;
        let (found, mut missing) = self.fetch(i, &uids, true, beginnings).await?;
        let mut words = vec![];
        for Fetched { uid, text, .. } in found {
            let raw = text.unwrap_or_default();
            let held = if raw.len() < MUCH as usize { Held::Whole } else { Held::Beginning };
            words.extend(letters.remove(&uid).map(|id| (id, mime::read(&raw, 0, held))));
        }
        if !missing.is_empty() {
            // They may just have been deleted, or moved to another mailbox.
            self.folders[i].due = Instant::now();
        }
        if self.imap.tencent && !missing.is_empty() {
            // Or it has only just stopped listing them, and then they come later.
            let listed = self.imap.listed(&missing).await?;
            let left_out = missing.extract_if(.., |uid| !listed.contains(uid));
            self.folders[i].left_out.extend(left_out);
            self.folders[i].left_out.sort_unstable();
        }
        words.extend(missing.iter().filter_map(|uid| Some((letters.remove(uid)?, None))));
        self.shared.store().fill(&words, false)?;
        Ok(true)
    }

    /// Asks what has changed in a mailbox since the last look, and queues what
    /// is new.
    async fn look(&mut self, i: usize) -> Result<()> {
        let opened = self.open(i).await;
        let folder = &mut self.folders[i];
        folder.due = Instant::now() + ROUND;
        let opened = match opened {
            // The user may see that others have a folder, and not what is in it.
            Err(error @ Error::Refused(..)) if matches!(folder.mailbox.role, Role::Other | Role::Drafts) => {
                warn!(account = self.account.id, "a folder does not open: {error}");
                folder.last = Some(Opened::default());
                return Ok(());
            }
            opened => opened?,
        };
        folder.queue.append(&mut folder.missed);
        if folder.is_as(&opened) {
            folder.last = Some(opened);
            return Ok(());
        }
        if folder.mailbox.role == Role::Drafts {
            return self.look_at_drafts(i, opened).await;
        }
        let Mailbox { id, uid_next: next, older, .. } = folder.mailbox;
        let known = self.shared.store().uids(id)?;
        let Look { mails, from, all } = self.list_mail(i, opened, &known).await?;

        // A whole list leaves out no number up to the last. Where it does, the
        // server is behind: QQ Mail counts new mail a minute or two before it
        // hands it over. Such a list says nothing about what is gone.
        let exists = exists(&opened, &mails);
        let first = mails.first().map(|mail| mail.number);
        let missing = match first {
            _ if !all => 0,
            Some(first) => (exists + 1).saturating_sub(first + mails.len() as u32),
            None => exists,
        };
        // What it leaves out may still come. So the next look for new mail
        // starts at the first gap, however old that is.
        let unbroken = mails.iter().zip(first.unwrap_or(0)..).take_while(|(mail, at)| !all || mail.number == *at);
        let end = unbroken.last().map_or(1, |(mail, _)| mail.uid + 1);
        let folder = &mut self.folders[i];
        let behind = (missing > 0).then(|| folder.behind.unwrap_or_else(Instant::now));
        folder.behind = behind.filter(|at| at.elapsed() < ROUND);

        let (mut flags, mut gone) = (vec![], vec![]);
        let mut left_out: Vec<u32> = folder.left_out.iter().copied().filter(|uid| *uid < from).collect();
        for (uid, were) in &known {
            match mails.binary_search_by_key(uid, |mail| mail.uid).map(|at| mails[at].flags) {
                Ok(now) if now.deleted => gone.push(*uid),
                Ok(now) if now.kept != *were => flags.push((*uid, now.kept)),
                Err(_) if *uid < from => {}
                Err(_) if self.imap.tencent => left_out.push(*uid),
                Err(_) if folder.behind.is_none() => gone.push(*uid),
                _ => {}
            }
        }
        self.shared.store().server_flags(id, &flags)?;
        if !gone.is_empty() {
            self.shared.store().server_gone(id, &gone)?;
        }
        if !gone.is_empty() || left_out.iter().any(|uid| !self.folders[i].leaves_out(*uid)) {
            // They may have moved to any of the others.
            self.folders.iter_mut().filter(|f| f.mailbox.id != id).for_each(|f| f.due = Instant::now());
        }

        let folder = &mut self.folders[i];
        folder.left_out = left_out;
        let is_new = |mail: &&Fetched| {
            let is_known = known.binary_search_by_key(&mail.uid, |(uid, _)| *uid).is_ok();
            !is_known && !mail.hidden() && !folder.queue.contains(&mail.uid)
        };
        let new: Vec<u32> = mails.iter().filter(is_new).map(|mail| mail.uid).collect();
        self.total += new.len() as u32;
        folder.queue.extend(new);

        folder.last = Some(opened);
        folder.mailbox.uid_next = Some(end.max(next.unwrap_or(1)));
        folder.mailbox.mod_seq = opened.mod_seq;
        folder.mailbox.count = (missing == 0).then_some(exists);
        if all {
            folder.mailbox.listed_at = Some(lihua_core::now());
        }
        // Those below the first that is known were never listed. No more of them
        // turn up later, unless QQ Mail had left them out: what else is found
        // there is marked as deleted.
        let first = first.filter(|_| all);
        let most = if next.is_some() && !self.imap.tencent { older } else { exists };
        folder.mailbox.older = first.map_or(older, |first| first - 1).min(most).min(exists);
        if folder.behind.is_some() {
            folder.due = Instant::now() + SOON;
        }
        self.note_progress(i)
    }

    /// Asks which messages are in a mailbox that was just opened, in as few
    /// words as will do.
    ///
    /// SEARCH and QRESYNC would tell it in fewer, but what iCloud, QQ Mail and
    /// NetEase answer to them is not to be relied on.
    async fn list_mail(&mut self, i: usize, opened: Opened, known: &[(u32, Flags)]) -> Result<Look> {
        let Folder { hidden_below, ref mailbox, ref left_out, .. } = self.folders[i];
        let Mailbox { uid_next, mod_seq, count, listed_at, .. } = *mailbox;
        if opened.exists == 0 {
            return Ok(Look { mails: vec![], from: hidden_below, all: true });
        }
        let Some(next) = uid_next else {
            let mails = self.imap.page(opened.exists.saturating_sub(PAGE) + 1, opened.exists).await?;
            let from = mails.first().map_or(0, |mail| mail.uid);
            return Ok(Look { mails, from, all: true });
        };
        let new = |mails: &[Fetched]| mails.iter().filter(|mail| mail.uid >= next).count() as u32;
        let first = known.first().map_or(next, |(uid, _)| next.min(*uid));
        if let Some(count) = count {
            // It may be enough to ask what has changed. What is gone shows in
            // the number of messages.
            let since = mod_seq.filter(|_| self.imap.has("CONDSTORE"));
            let mut mails = vec![];
            if since.is_some() {
                mails = self.imap.flags(first, since).await?;
                if count + new(&mails) == exists(&opened, &mails) {
                    return Ok(Look { mails, from: u32::MAX, all: false });
                }
            }
            // Most of what goes is not old. And flags may change unnoticed on
            // older messages, but not for longer than a day.
            let noticed = since.is_some() || listed_at.is_some_and(|at| at > lihua_core::now() - DAY);
            let newest = &known[known.len().saturating_sub(NEWEST)..];
            if noticed && newest.len() < known.len() {
                let from = newest[0].0;
                let listed = self.imap.flags(from, None).await?;
                let is_gone = |uid: &u32| listed.binary_search_by_key(uid, |mail| mail.uid).is_err();
                let gone =
                    newest.iter().filter(|(uid, _)| is_gone(uid) && left_out.binary_search(uid).is_err()).count();
                if count + new(&listed) == exists(&opened, &listed) + gone as u32 {
                    mails.retain(|mail| mail.uid < from);
                    mails.extend(listed);
                    return Ok(Look { mails, from, all: false });
                }
            }
        }
        let mails = self.imap.flags(first, None).await?;
        // What is out of sight in Spam is as good as cleared. In Trash it may be
        // what the user has just deleted, and wants back.
        if let Some(oldest) = mails.first()
            && self.folders[i].mailbox.role != Role::Spam
            && self.imap.may_hide_some(opened.exists)
        {
            self.folders[i].hidden_below = oldest.uid;
        }
        Ok(Look { mails, from: self.folders[i].hidden_below, all: true })
    }

    /// Notes how far a mailbox has been read, once all of that is here.
    fn note_progress(&self, i: usize) -> Result<()> {
        let Folder { mailbox, queue, missed, .. } = &self.folders[i];
        if queue.is_empty() {
            let mut mailbox = mailbox.clone();
            if let Some(first) = missed.iter().min() {
                // The next connection asks again for what is missing.
                mailbox.uid_next = mailbox.uid_next.min(Some(*first));
                mailbox.count = None;
            }
            self.shared.store().mailbox_read(&mailbox)?;
        }
        Ok(())
    }

    /// Asks for messages in the mailbox that is open: for their headers, or for
    /// their `words`. Gives what came, and the uids of what did not.
    ///
    /// A server may list messages that it cannot hand over, and then refuses
    /// whatever is asked together with them: Gmail and Yahoo are known for it.
    /// Those must not keep the others from coming.
    async fn fetch(
        &mut self,
        i: usize,
        uids: &[u32],
        words: bool,
        ask: impl AsyncFn(&mut Imap, &[u32]) -> Result<Vec<Fetched>>,
    ) -> Result<(Vec<Fetched>, Vec<u32>)> {
        let (mut found, mut sets, mut refused) = (vec![], vec![uids], None);
        while let Some(set) = sets.pop() {
            match ask(&mut self.imap, set).await {
                Err(error @ Error::Refused(..)) => {
                    if refused.is_none() {
                        // A server in trouble also refuses what it had no
                        // trouble with before.
                        let before = self.shared.store().handed_over(self.folders[i].mailbox.id, words)?;
                        if let Some(uid) = before {
                            ask(&mut self.imap, &[uid]).await?;
                        }
                        refused = Some((error, before));
                    }
                    if set.len() > 1 {
                        let (some, others) = set.split_at(set.len() / 2);
                        sets.extend([some, others]);
                    }
                }
                answer => found.extend(answer?),
            }
        }
        if let Some((error, None)) = refused
            && found.is_empty()
        {
            return Err(error);
        }
        let missing = uids.iter().copied().filter(|uid| found.iter().all(|mail| mail.uid != *uid)).collect();
        Ok((found, missing))
    }

    /// Asks about the newest of what is queued in a mailbox. What is old, here
    /// already or thrown away is filed by its header. The rest is downloaded.
    async fn download(&mut self, i: usize) -> Result<()> {
        if !self.enter(i).await? {
            return Ok(());
        }
        let folder = &mut self.folders[i];
        let Mailbox { id, role, .. } = folder.mailbox;
        if role == Role::Drafts {
            return self.take_in_draft(i).await;
        }
        let uids = folder.queue.split_off(folder.queue.len().saturating_sub(BATCH));
        let (listed, missing) = self.fetch(i, &uids, false, Imap::summaries).await?;
        self.folders[i].missed.extend(missing);
        let received = |mail: &Fetched| mail.received.unwrap_or_else(lihua_core::now);
        let read = |mail: Fetched| {
            let header = mime::read(mail.text.as_deref()?, received(&mail), Held::Nothing)?;
            Some((mail, header))
        };
        let mut listed: Vec<_> = listed.into_iter().filter(|mail| !mail.hidden()).filter_map(read).collect();
        let mut new = vec![];
        while !listed.is_empty() {
            let some: Vec<_> = listed.drain(..listed.len().min(BATCH / 4)).collect();
            let letter = |(mail, header)| Letter {
                mail: header,
                role: role_of(mail, role),
                at: Some((id, mail.uid)),
                flags: mail.flags.kept,
                old: self.first || received(mail) < self.since || role.is_thrown(),
            };
            let letters: Vec<_> = some.iter().map(|(mail, header)| letter((mail, header))).collect();
            let here = self.shared.store().list(&self.account.id, &letters)?;
            let news = some.into_iter().zip(here).filter(|(_, here)| !here);
            new.extend(news.map(|((mail, _), _)| mail));
            // Others on this thread get a turn in between.
            yield_now().await;
        }

        // What is too much for now goes back to wait for its turn.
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
                let ask = async |imap: &mut Imap, uids: &[u32]| imap.bodies(uids, part).await;
                let (found, missing) = self.fetch(i, &uids, true, ask).await?;
                self.folders[i].missed.extend(missing);
                bodies.extend(found.into_iter().filter_map(|mail| Some((mail.uid, mail.text?))));
            }
        }
        for mail in new {
            let held = if mail.size > LARGE { Held::Beginning } else { Held::Whole };
            let read = bodies.remove(&mail.uid).and_then(|raw| mime::read(&raw, received(&mail), held));
            let Some(incoming) = read else { continue };
            let (role, at) = (role_of(&mail, role), Some((id, mail.uid)));
            let letter = Letter { at, flags: mail.flags.kept, ..Letter::new(role, &incoming) };
            let arrived = self.shared.store().arrive(&self.account.id, &letter)?;
            if arrived.notify {
                let (thread_id, message_id) = (arrived.thread_id, arrived.message_id);
                self.shared.tell(Event::Arrived { thread_id, message_id });
            }
            yield_now().await;
        }
        self.note_progress(i)?;
        self.tell_progress();
        Ok(())
    }

    /// Has the app show what has come and, at first, how much is still to come.
    fn tell_progress(&mut self) {
        self.shared.tell(Event::Changed);
        if self.first {
            self.done = self.total - self.folders.iter().map(|f| f.queue.len() as u32).sum::<u32>();
            let account_id = self.account.id.clone();
            self.shared.tell(Event::Progress { account_id, done: self.done, total: self.total });
        }
    }

    /// Tells the server what the user changed. False when that is nothing.
    async fn push(&mut self) -> Result<bool> {
        // What was moved on another device since the last connection shows once
        // every mailbox was looked at.
        if self.folders.iter().any(|f| f.last.is_none()) {
            return Ok(false);
        }
        let retry = !mem::replace(&mut self.retried, true);
        // A letter can go into a folder once there is one.
        let mut news = self.tell_folders(false, retry).await?;
        let labels = self.imap.is_gmail();
        let turn = |change| match change {
            // First, for what has moved has another uid.
            ServerChange::Flag(..) => 0,
            // Into a folder that is no label a letter goes from wherever it is.
            ServerChange::Folder(_, true) if !labels => 1,
            ServerChange::Move(_) => 2,
            ServerChange::Folder(..) => 3,
        };
        for now in 0..=3 {
            let mut work: Vec<Batch> = vec![];
            let wants = self.shared.store().wants(&self.account.id)?;
            for mut want in wants {
                let its_turn = turn(want.change) == now && (want.tries == 0 || retry);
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
            news |= !work.is_empty();
            for Batch { at, change, wants } in work {
                for wants in wants.chunks(BATCH) {
                    let told = match change {
                        ServerChange::Flag(flag, on) => self.mark(at, flag, on, wants).await,
                        _ => self.relocate(at, change, wants).await,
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
                    self.try_again(wants.iter().all(|(want, _)| want.tries == 0));
                }
            }
        }
        // And one goes when whatever was to leave it has left.
        Ok(self.tell_folders(true, retry).await? | news)
    }

    /// Has another connection try what this one could not do. The first time that
    /// may be all it takes, and it is soon: QQ Mail is said to list the same
    /// mailboxes throughout one.
    fn try_again(&mut self, soon: bool) {
        let again = self.started + if soon { POLL } else { ROUND };
        self.again = Some(self.again.unwrap_or(again).min(again));
    }

    /// The copies of a message that have to change for what the user wants.
    fn copies(&self, want: &Want) -> Vec<Location> {
        let copies = |which: &dyn Fn(&Location) -> bool| -> Vec<Location> {
            let known = want.locations.iter().filter(|l| self.folders.iter().any(|f| f.mailbox.id == l.mailbox_id));
            known.filter(|l| which(l)).cloned().collect()
        };
        let thrown = |l: &Location| l.role.is_thrown();
        let first_of = |either: Vec<Location>, or: &dyn Fn(&Location) -> bool| {
            if either.is_empty() { copies(or) } else { either }
        };
        let mut found = match want.change {
            ServerChange::Flag(flag, on) => copies(&|l| l.flags.has(flag) != on),
            ServerChange::Move(Role::Inbox) if want.locations.iter().any(|l| l.role == Role::Inbox) => vec![],
            // One in the inbox is enough, whatever the number of copies.
            ServerChange::Move(Role::Inbox) => {
                let mut one = first_of(copies(&thrown), &|l| matches!(l.role, Role::Archive | Role::Other));
                one.truncate(1);
                one
            }
            ServerChange::Move(Role::Archive) => first_of(copies(&|l| l.role == Role::Inbox), &thrown),
            ServerChange::Move(to) => copies(&|l| l.role != to && l.role != Role::Sent),
            ServerChange::Folder(at, true) if want.locations.iter().any(|l| l.mailbox_id == at) => vec![],
            ServerChange::Folder(_, true) => {
                let mut one = first_of(copies(&|l| l.role != Role::Sent), &|_| true);
                one.truncate(1);
                one
            }
            ServerChange::Folder(at, false) => copies(&|l| l.mailbox_id == at),
        };
        if self.imap.is_gmail() {
            // There they are labels on one message.
            found.truncate(1);
        }
        found
    }

    async fn mark(&mut self, at: i64, flag: Flag, on: bool, wants: &[(Want, Location)]) -> Result<()> {
        let at = self.folders.iter().position(|f| f.mailbox.id == at);
        // With new uids, the next round finds the messages and tries again.
        let Some(at) = at else { return Ok(()) };
        if !self.enter(at).await? {
            return Ok(());
        }
        self.imap.mark(&uids(wants), flag, on).await?;
        for (want, copy) in wants {
            let marked = if self.imap.is_gmail() { &*want.locations } else { std::slice::from_ref(copy) };
            for copy in marked {
                self.shared.store().server_marked(want, copy, flag, on)?;
            }
        }
        Ok(())
    }

    async fn relocate(&mut self, from: i64, change: ServerChange, wants: &[(Want, Location)]) -> Result<()> {
        let to = match change {
            ServerChange::Move(role) => self.folder_for(role).await?,
            ServerChange::Folder(id, true) => {
                let to = self.folders.iter().position(|f| f.mailbox.id == id);
                to.ok_or_else(|| self.does_not_show("for this folder", None))?
            }
            _ => self.folder_for(Role::Archive).await?,
        };
        let Some(from) = self.folders.iter().position(|f| f.mailbox.id == from) else { return Ok(()) };
        if !self.enter(from).await? {
            return Ok(());
        }
        let Mailbox { id: to_id, name: ref to_name, role: to_role, .. } = self.folders[to].mailbox;
        // Whatever is taken out of Gmail's All Mail is deleted. It gets the
        // label, as the inbox is one too, and stays.
        let from_role = self.folders[from].mailbox.role;
        let stays =
            self.imap.is_gmail() && (to_role == Role::Other || from_role == Role::Archive && to_role == Role::Inbox);
        // What is there in Trash or Spam is nowhere else.
        let alone = self.imap.is_gmail() && to_role.is_thrown();
        let moved = if stays {
            self.imap.copy(&uids(wants), to_name).await?
        } else {
            self.imap.relocate(&uids(wants), to_name).await?
        };
        let moved: HashMap<u32, u32> = moved.into_iter().collect();
        for (want, location) in wants {
            let left = match () {
                _ if stays => &[],
                _ if alone => &*want.locations,
                _ => std::slice::from_ref(location),
            };
            let to = moved.get(&location.uid).map(|uid| (to_id, *uid));
            self.shared.store().server_moved(want, left, to)?;
        }
        if moved.len() < wants.len() {
            // The server does not say where they are now, so look.
            self.folders[to].due = Instant::now();
        }
        if !stays {
            // That they are missing there now is no news.
            let (Folder { mailbox, last, .. }, left) = (&mut self.folders[from], wants.len() as u32);
            mailbox.count = mailbox.count.map(|count| count.saturating_sub(left));
            if let Some(last) = last {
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
                self.imap.append(&self.folders[sent].mailbox.name, "\\Seen", &raw).await?;
                self.folders[sent].due = Instant::now();
            }
            fs::remove_file(&file).map_err(lihua_core::Error::Io)?;
        }
        Ok(true)
    }
}

/// The newest letters since then that were only listed and can be read now, or
/// only those of them that somebody waits for: which mailbox they are in, and
/// their ids by their uids there. Each mailbox has to be opened, so these are
/// from the one that has most of them.
fn unread(
    shared: &Shared,
    account: &Account,
    folders: &[Folder],
    since: i64,
    waited_for: bool,
) -> Result<Option<(usize, HashMap<u32, String>)>> {
    let left_out: usize = folders.iter().map(|f| f.left_out.len()).sum();
    let mut letters = vec![HashMap::new(); folders.len()];
    for (id, at, uid) in shared.store().to_read(&account.id, since, waited_for, 3 * LETTERS + left_out)? {
        let at = folders.iter().position(|f| f.mailbox.id == at && !f.leaves_out(uid));
        if let Some(letters) = at.map(|i| &mut letters[i]).filter(|letters| letters.len() < LETTERS) {
            letters.insert(uid, id);
        }
    }
    let most = letters.into_iter().enumerate().rev().max_by_key(|(_, letters)| letters.len());
    Ok(most.filter(|(_, letters)| !letters.is_empty()))
}

/// Whether the server lists a message where it was, so that it can be told to
/// change it.
fn shows(folders: &[Folder], at: &Location) -> bool {
    !folders.iter().any(|f| f.mailbox.id == at.mailbox_id && f.leaves_out(at.uid))
}

/// How many messages a mailbox has. One may have come after it was opened.
fn exists(opened: &Opened, mails: &[Fetched]) -> u32 {
    mails.last().map_or(0, |mail| mail.number).max(opened.exists)
}

/// Ends when there is something for the server to hear, when the user asks for
/// new mail or leaves, or when somebody waits for old mail and there `may` be some
/// now.
async fn called(
    shared: &Shared,
    account: &Account,
    signal: &Signal,
    folders: &[Folder],
    tried: &Tried,
    may_read: bool,
) {
    let waited_for = || unread(shared, account, folders, i64::MIN, true).is_ok_and(|unread| unread.is_some());
    loop {
        let wants = shared.store().wants(&account.id).unwrap_or_default();
        let changes = shared.store().folder_changes(&account.id).unwrap_or_default();
        let left = drafts::left(shared, account, tried).unwrap_or_default();
        let ripe = left.drafts.first().map(|(_, at)| *at);
        let news = wants.iter().any(|want| want.tries == 0 && want.locations.iter().any(|at| shows(folders, at)))
            || changes.iter().any(|change| change.tries == 0)
            || ripe.is_some_and(|at| drafts::is_ripe(signal, at))
            || !left.copies.is_empty();
        if news || signal.refresh.get() || signal.leaving.get() || may_read && waited_for() {
            return;
        }
        let rest = ripe.map_or(ROUND, |at| Duration::from_millis((at - lihua_core::now()).max(0) as u64));
        let _ = timeout(rest, signal.changed.notified()).await;
    }
}

/// Which mailbox a message counts as being in. Gmail's archive is everything
/// there is, wherever it is, and its folders are labels.
fn role_of(mail: &Fetched, mailbox: Role) -> Role {
    let labelled = |name: &str| mail.labels.iter().any(|label| label == name);
    match mailbox {
        Role::Archive | Role::Other if labelled("\\Sent") => Role::Sent,
        Role::Archive | Role::Other if labelled("\\Inbox") => Role::Inbox,
        mailbox => mailbox,
    }
}

fn uids(wants: &[(Want, Location)]) -> Vec<u32> {
    wants.iter().map(|(_, at)| at.uid).collect()
}
