//! What the tests play against an engine: the user at the app, the user's
//! other mail client, a mail server that takes mail or fails to, and a
//! network that breaks.

#![allow(dead_code, reason = "each test file uses some of it")]

pub mod services;

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs},
    sync::{
        Arc, Mutex, Once,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use lihua_core::{
    Account, Draft, DraftFile, DraftKind, DraftState, Endpoint, Event, Hosts, Person, Place, Problem, ProblemKind,
    Security, Server, Store, Thread,
    store::{Actor, By, Change, Command, Filter, Outcome, View, Write as Letter},
};
use lihua_sync::{Engine, Key, Machine, SignIn, check};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tempfile::TempDir;

pub const PASSWORD: &str = "letters";
pub const MEI: &str = "Mei <mei@pens.example>";

/// Puts the passwords of this process into memory instead of the keychain.
pub fn use_memory_for_secrets() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| keyring_core::set_default_store(keyring_core::mock::Store::new().unwrap()));
}

/// The IMAP server to test against, or `None` to skip the test.
pub fn imap_server() -> Option<SocketAddr> {
    let named = std::env::var("LIHUA_TEST_IMAP").ok();
    if named.is_none() {
        eprintln!("skipped: LIHUA_TEST_IMAP names no server");
    }
    named.map(|at| at.to_socket_addrs().unwrap().next().unwrap())
}

pub fn plain(at: SocketAddr) -> Endpoint {
    Endpoint { host: at.ip().to_string(), port: at.port(), security: Security::Plain }
}

/// Signs in to both servers of a mailbox.
pub fn try_out(hosts: Hosts, password: &str) -> Result<(), Problem> {
    let [email, name, password] = [&hosts.username, "Li Hua", password].map(str::to_owned);
    check(SignIn { id: None, email, name, password, server: Server::Hosts(hosts) }, &Machine::Own).map(drop)
}

/// Lihua on a user's machine, with the same user's other mail client.
pub struct Desk<Other = Client> {
    pub machine: Machine,
    pub store: Store,
    pub account: Account,
    pub other: Other,
    pub smtp: Post,
    secret: String,
    events: Arc<Mutex<Vec<Event>>>,
    engine: Option<Engine>,
    dir: TempDir,
}

impl Desk {
    /// A new user, named after the test.
    pub fn new(test: &str) -> Option<Desk> {
        let at = imap_server()?;
        Some(Desk::through(test, at, at))
    }

    /// Lihua reaches the server at `lihua`, the other client at `other`.
    pub fn through(test: &str, lihua: SocketAddr, other: SocketAddr) -> Desk {
        let email = format!("{test}-{}@lihua.example", lihua_core::now());
        let (other, smtp) = (Client::login(other, &email), Post::new(Manner::Takes));
        let hosts = Hosts { username: email.clone(), imap: plain(lihua), smtp: plain(smtp.at), keeps_sent: false };
        Desk::with(&email, Server::Hosts(hosts), other, smtp, PASSWORD.into())
    }

    pub fn hosts(&self) -> Hosts {
        let Some(Server::Hosts(hosts)) = self.account().server else { panic!("it is at Microsoft") };
        hosts
    }

    /// The user changes how Lihua reaches the servers.
    pub fn reconnect(&mut self, by: impl FnOnce(&mut Hosts)) {
        let mut hosts = self.hosts();
        by(&mut hosts);
        change(&mut self.store, &self.account.id, "server", hosts);
    }
}

impl<Other> Desk<Other> {
    pub fn with(email: &str, server: Server, other: Other, smtp: Post, secret: String) -> Desk<Other> {
        use_memory_for_secrets();
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        let account = store.add_account(email, "Li Hua", "Letters", Some(server)).unwrap();
        let (machine, events) = (Machine::Own, Arc::default());
        let mut desk = Desk { machine, store, account, other, smtp, secret: secret.clone(), events, engine: None, dir };
        desk.password(&secret);
        desk
    }

    /// The user enters the password of the account.
    pub fn password(&mut self, password: &str) {
        self.machine.keep_password(&mut self.store, &self.account, password).unwrap();
    }

    /// It is a server for the user's devices, and keeps what letters say for so
    /// many days.
    pub fn serve(&mut self, keep_days: u32) {
        let key = Arc::new(Key::at(&self.dir().join("key")).unwrap());
        self.machine = Machine::Serving { key, anywhere: true, keep_days };
        self.password(&self.secret.clone());
    }

    pub fn dir(&self) -> &std::path::Path {
        self.dir.path()
    }

    pub fn start(&mut self) {
        let events = self.events.clone();
        let on_event = move |event| events.lock().unwrap().push(event);
        self.engine = Some(Engine::start(self.dir.path(), self.machine.clone(), on_event).unwrap());
    }

    pub fn stop(&mut self) {
        self.engine = None;
    }

    pub fn refresh(&self) {
        self.engine.as_ref().unwrap().refresh();
    }

    /// Everything has been looked at again. It takes two rounds: one that is under way may be past what has changed.
    pub fn look_again(&mut self) {
        for _ in 0..2 {
            let synced = self.account().synced_at;
            self.refresh();
            self.until("another round is over", |desk| desk.account().synced_at > synced);
        }
    }

    /// Everything that is there has been read.
    pub fn start_and_sync(&mut self) {
        let before = self.account().synced_at;
        self.start();
        self.until("everything has been read", |desk| {
            let Account { synced_at, reaches, .. } = desk.account();
            synced_at > before && reaches.is_none()
        });
    }

    pub fn account(&self) -> Account {
        self.store.account(&self.account.id).unwrap()
    }

    /// What the user is told about the account.
    pub fn trouble(&self) -> Option<ProblemKind> {
        self.account().error.map(|error| error.kind)
    }

    /// How far a letter is, and what keeps it.
    pub fn sending(&self, draft: &str) -> (DraftState, Option<ProblemKind>) {
        let draft = self.store.draft(draft).unwrap();
        (draft.state, draft.error.map(|error| error.kind))
    }

    pub fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }

    /// How many letters the user was told about.
    pub fn told(&self) -> usize {
        self.events().iter().filter(|event| matches!(event, Event::Arrived { .. })).count()
    }

    /// Waits for something to become true, as the user would.
    pub fn until(&mut self, what: &str, mut is: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        while !is(self) {
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "still waiting for: {what}\nerror: {:?}\nthreads: {:#?}",
                self.account().error,
                self.threads().iter().map(|t| (&t.subject, t.place, t.unread, t.count)).collect::<Vec<_>>()
            );
            thread::sleep(Duration::from_millis(30));
        }
    }

    /// Waits until a letter has gone out and is among the messages here.
    pub fn until_sent(&mut self, draft: &str) {
        self.until("it is sent", |desk| desk.store.draft(draft).unwrap().state == DraftState::Sent);
    }

    /// Waits until the server has heard of everything the user did.
    pub fn until_told(&mut self) {
        self.until("the server has heard it all", |desk| {
            let (wants, changes) = (desk.store.wants(&desk.account.id), desk.store.folder_changes(&desk.account.id));
            wants.unwrap().is_empty() && changes.unwrap().is_empty()
        });
    }

    pub fn threads(&self) -> Vec<Thread> {
        let views = [View::Inbox, View::Later, View::Done, View::Screener, View::Spam, View::Trash];
        let list = |view| self.store.threads(&Filter { view, limit: 10_000, ..Filter::default() }).unwrap();
        views.into_iter().flat_map(list).collect()
    }

    /// The conversation about something.
    pub fn thread(&self, subject: &str) -> Option<Thread> {
        let mut found: Vec<_> = self.threads().into_iter().filter(|t| t.subject == subject).collect();
        // One that moves while the lists are read, one after the other, may
        // be in two of them.
        assert!(found.iter().all(|t| t.id == found[0].id), "two conversations about {subject}");
        found.pop()
    }

    /// Where a conversation is, whether it is unread, and its messages' number.
    pub fn about(&self, subject: &str) -> Option<(Place, bool, u32)> {
        self.thread(subject).map(|t| (t.place, t.unread, t.count))
    }

    /// The user does something to a conversation. Returns what undoes it.
    pub fn act(&mut self, change: Change, subject: &str) -> String {
        self.act_on(change, &[subject])
    }

    pub fn act_on(&mut self, change: Change, subjects: &[&str]) -> String {
        let threads = subjects.iter().map(|s| self.thread(s).unwrap().id.into()).collect();
        let outcome: Outcome = order(&mut self.store, Command::Act { change, threads, reason: None });
        assert_eq!(outcome.failed(), 0);
        self.poke();
        outcome.batch.unwrap()
    }

    /// The same, for whoever does it on another thread.
    pub fn deed(&self, change: Change, subject: &str) -> impl FnOnce() + Send + 'static {
        let (mut store, thread) = (Store::open(self.dir.path()).unwrap(), self.thread(subject).unwrap().id);
        move || {
            let act = Command::Act { change, threads: vec![thread.into()], reason: None };
            assert_eq!(order::<Outcome>(&mut store, act).failed(), 0);
        }
    }

    /// The user deletes for good what is in Spam or Trash.
    pub fn empty(&mut self, place: Place) {
        let threads = self.store.thrown(place, None).unwrap();
        order::<()>(&mut self.store, Command::Empty { place, account: None, threads });
        self.poke();
    }

    /// The user makes a folder.
    pub fn make(&mut self, name: &str) {
        let (account, name) = (self.account.id.clone(), name.into());
        order::<String>(&mut self.store, Command::MakeFolder { account, name });
        self.poke();
    }

    /// The user gives a folder another name.
    pub fn rename(&mut self, folder: &str, name: &str) {
        let (account, folder, name) = (self.account.id.clone(), folder.into(), name.into());
        order::<String>(&mut self.store, Command::RenameFolder { account, folder, name });
        self.poke();
    }

    /// The user deletes a folder.
    pub fn delete(&mut self, folder: &str) {
        let (account, folder) = (self.account.id.clone(), folder.into());
        order::<()>(&mut self.store, Command::DropFolder { account, folder });
        self.poke();
    }

    pub fn undo(&mut self, batch: &str) {
        assert_eq!(order::<Outcome>(&mut self.store, Command::Undo { id: batch.into() }).failed(), 0);
        self.poke();
    }

    /// The user sends a letter. Returns its draft.
    pub fn send(&mut self, to: &str, subject: &str, body: &str) -> String {
        let draft = send(&mut self.store, &self.account.id, to, subject, body, vec![]);
        self.poke();
        draft
    }

    /// The user began a letter a while ago, or went on with one, and left it.
    pub fn write(&mut self, over: Option<&Draft>, subject: &str, body: &str) -> Draft {
        self.write_with(over, subject, body, vec![])
    }

    pub fn write_with(&mut self, over: Option<&Draft>, subject: &str, body: &str, files: Vec<DraftFile>) -> Draft {
        let blank = letter_of(&self.account(), "mei@pens.example", subject, body, files);
        let write = match over {
            Some(draft) => Letter { kind: draft.kind, message_id: draft.message_id.clone(), ..blank },
            None => blank,
        };
        let over = over.map(|draft| draft.version.clone());
        let by = By { at: lihua_core::now() - 60_000, ..By::now(&Actor::User) };
        let draft = self.store.order_as(&by, Command::Write { over, write, reason: None }).unwrap();
        self.poke();
        draft
    }

    /// Whether everything that was sent is in the server's Sent mailbox.
    pub fn all_filed(&self) -> bool {
        let outbox = std::fs::read_dir(self.dir().join("outbox").join(&self.account.id));
        outbox.is_ok_and(|files| files.count() == 0)
    }

    pub fn poke(&self) {
        if let Some(engine) = &self.engine {
            engine.poke();
        }
    }
}

/// The user gives a command.
pub fn order<T: DeserializeOwned>(store: &mut Store, command: Command) -> T {
    store.order(&Actor::User, command).unwrap()
}

/// The user changes one thing about an account.
pub fn change(store: &mut Store, account_id: &str, field: &str, to: impl serde::Serialize) {
    let change = [(field.to_owned(), json!(to))].into_iter().collect();
    order::<()>(store, Command::UpdateAccount { id: account_id.into(), change });
}

/// How long the user has to take a letter back.
pub fn undo_send(store: &mut Store, seconds: u32) {
    let change = [("undoSendSeconds".to_owned(), Value::from(seconds))].into_iter().collect();
    order::<()>(store, Command::SetSettings { change });
}

/// Sends a draft as it is now.
pub fn post(store: &mut Store, draft: &str, at: Option<i64>) {
    let draft = store.draft(draft).unwrap().version;
    let sending: Draft = order(store, Command::Send { draft, at, reason: None });
    assert_eq!(sending.state, DraftState::Queued);
}

pub fn unsend(store: &mut Store, draft: &str) {
    let draft = store.draft(draft).unwrap().version;
    order::<Draft>(store, Command::Unsend { draft });
}

/// Sends a letter from an account, without the time to think again.
pub fn send(store: &mut Store, account_id: &str, to: &str, subject: &str, body: &str, files: Vec<DraftFile>) -> String {
    let write = letter_of(&store.account(account_id).unwrap(), to, subject, body, files);
    let draft = order::<Draft>(store, Command::Write { over: None, write, reason: None }).id;
    undo_send(store, 0);
    post(store, &draft, None);
    draft
}

/// A letter from an account.
pub fn letter_of(account: &Account, to: &str, subject: &str, body: &str, files: Vec<DraftFile>) -> Letter {
    Letter {
        account_id: account.id.clone(),
        from: account.email.clone(),
        kind: DraftKind::New,
        message_id: None,
        to: vec![Person::new("", to)],
        cc: vec![],
        bcc: vec![Person::new("", "hidden@pens.example")],
        subject: subject.into(),
        body: body.into(),
        files,
        answer: None,
        signature: None,
        remind_at: None,
    }
}

/// A letter to the user. Its date is when it is written.
pub fn letter(id: &str, from: &str, subject: &str, body: &str) -> String {
    reply(id, "", from, subject, body)
}

/// The Message-ID of a letter.
pub fn id_of(raw: &str) -> &str {
    raw.split_once("Message-ID: <").unwrap().1.split_once('>').unwrap().0
}

/// A letter that answers the one with the Message-ID `to`.
pub fn reply(id: &str, to: &str, from: &str, subject: &str, body: &str) -> String {
    let date = jiff::Timestamp::now().strftime("%a, %d %b %Y %H:%M:%S +0000");
    let answers = if to.is_empty() { String::new() } else { format!("In-Reply-To: <{to}>\r\n") };
    format!(
        "From: {from}\r\nTo: hua@lihua.example\r\nDate: {date}\r\nMessage-ID: <{id}>\r\n{answers}Subject: {subject}\r\n\r\n{body}\r\n"
    )
}

/// The same letter, written so many days ago.
pub fn aged(days: i64, letter: &str) -> String {
    let (start, rest) = letter.split_once("Date: ").unwrap();
    let date = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(24 * days);
    let (date, rest) = (date.strftime("%a, %d %b %Y %H:%M:%S +0000"), rest.split_once("\r\n").unwrap().1);
    format!("{start}Date: {date}\r\n{rest}")
}

/// The user's other mail client.
pub struct Client {
    stream: BufReader<TcpStream>,
    commands: u32,
}

impl Client {
    pub fn login(at: SocketAddr, user: &str) -> Client {
        let stream = TcpStream::connect(at).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut client = Client { stream: BufReader::new(stream), commands: 0 };
        client.line();
        client.run(&format!("LOGIN {user} {PASSWORD}"));
        client
    }

    fn line(&mut self) -> String {
        let mut line = String::new();
        self.stream.read_line(&mut line).unwrap();
        line.trim_end().to_owned()
    }

    /// Runs a command that has to work and returns what the server said.
    pub fn run(&mut self, command: &str) -> Vec<String> {
        self.try_run(command).unwrap_or_else(|said| panic!("{command}: {said}"))
    }

    pub fn try_run(&mut self, command: &str) -> Result<Vec<String>, String> {
        self.commands += 1;
        let tag = format!("c{} ", self.commands);
        self.stream.get_mut().write_all(format!("{tag}{command}\r\n").as_bytes()).unwrap();
        let mut said = vec![];
        loop {
            let line = self.line();
            assert!(!line.is_empty(), "the server hung up on {command}");
            match line.strip_prefix(&tag) {
                Some(end) if end.starts_with("OK") => return Ok(said),
                Some(end) => return Err(end.to_owned()),
                None => said.push(line),
            }
        }
    }

    pub fn append(&mut self, mailbox: &str, flags: &str, raw: &str) {
        self.append_at(mailbox, flags, "", raw);
    }

    /// `date` is when the server is to say it got the message.
    pub fn append_at(&mut self, mailbox: &str, flags: &str, date: &str, raw: &str) {
        self.run(&format!("APPEND \"{mailbox}\" ({flags}) {date}{{{}+}}\r\n{raw}", raw.len()));
    }

    /// The uids in a mailbox, as it is now.
    pub fn uids(&mut self, mailbox: &str, that: &str) -> Vec<u32> {
        if self.try_run(&format!("SELECT \"{mailbox}\"")).is_err() {
            return vec![];
        }
        let said = self.run(&format!("UID SEARCH {that}"));
        let found = said.iter().filter_map(|line| line.strip_prefix("* SEARCH"));
        found.flat_map(|uids| uids.split_whitespace()).map(|uid| uid.parse().unwrap()).collect()
    }

    /// How many messages about something there are in a mailbox.
    pub fn count(&mut self, mailbox: &str, subject: &str) -> usize {
        self.uids(mailbox, &format!("UNDELETED SUBJECT \"{subject}\"")).len()
    }

    /// Deletes what has these words from a mailbox.
    pub fn delete(&mut self, mailbox: &str, words: &str) {
        for uid in self.uids(mailbox, &format!("UNDELETED BODY \"{words}\"")) {
            self.run(&format!("UID STORE {uid} +FLAGS (\\Deleted)"));
        }
        self.run("EXPUNGE");
    }

    /// Moves a message the way every server understands.
    pub fn relocate(&mut self, subject: &str, from: &str, to: &str) {
        let uid = self.uids(from, &format!("SUBJECT \"{subject}\""))[0];
        self.run(&format!("UID COPY {uid} \"{to}\""));
        self.run(&format!("UID STORE {uid} +FLAGS (\\Deleted)"));
        self.run("EXPUNGE");
    }

    /// The mailbox for something, by the names servers give it.
    pub fn mailbox(&mut self, like: &str) -> Option<String> {
        let listed = self.run("LIST \"\" \"*\"");
        let names = listed.iter().filter_map(|line| line.rsplit_once("\" ")).map(|(_, name)| name.trim_matches('"'));
        names.into_iter().find(|name| name.contains(like)).map(str::to_owned)
    }

    pub fn mailbox_or_new(&mut self, name: &str) -> String {
        self.mailbox(name).unwrap_or_else(|| {
            // Some servers want every mailbox under INBOX.
            let mut names = [name.to_owned(), format!("INBOX.{name}")].into_iter();
            names.find(|name| self.try_run(&format!("CREATE \"{name}\"")).is_ok()).unwrap()
        })
    }
}

/// How a server for outgoing mail behaves.
#[derive(Clone, Copy, PartialEq)]
pub enum Manner {
    Takes,
    /// Says nothing until it changes its ways.
    Dawdles,
    LetsNobodyIn,
    /// Knows nobody.
    Refuses,
    /// Hangs up when it has all of the message, without an answer.
    HangsUpAfter,
    /// Hangs up as soon as the message begins.
    HangsUpDuring,
}

/// A server for outgoing mail.
pub struct Post {
    pub at: SocketAddr,
    taken: Arc<Mutex<Vec<String>>>,
    logins: Arc<AtomicUsize>,
    manner: Arc<Mutex<Manner>>,
}

impl Post {
    pub fn new(manner: Manner) -> Post {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let (taken, logins, manner) = (Arc::default(), Arc::default(), Arc::new(manner.into()));
        let post = Post { at: listener.local_addr().unwrap(), taken, logins, manner };
        let (taken, logins, manner) = (post.taken.clone(), post.logins.clone(), post.manner.clone());
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (taken, logins, manner) = (taken.clone(), logins.clone(), manner.clone());
                thread::spawn(move || {
                    while *manner.lock().unwrap() == Manner::Dawdles {
                        thread::sleep(Duration::from_millis(20));
                    }
                    let manner = *manner.lock().unwrap();
                    serve(stream, manner, &taken, &logins)
                });
            }
        });
        post
    }

    pub fn is(&self, manner: Manner) {
        *self.manner.lock().unwrap() = manner;
    }

    /// The messages that got here in full.
    pub fn taken(&self) -> Vec<String> {
        self.taken.lock().unwrap().clone()
    }

    /// How often somebody tried to log in.
    pub fn logins(&self) -> usize {
        self.logins.load(Ordering::Relaxed)
    }
}

fn serve(stream: TcpStream, manner: Manner, taken: &Mutex<Vec<String>>, logins: &AtomicUsize) -> Option<()> {
    let mut stream = BufReader::new(stream);
    let say = |stream: &mut BufReader<TcpStream>, line: &str| {
        stream.get_mut().write_all(format!("{line}\r\n").as_bytes()).ok()
    };
    say(&mut stream, "220 post.example")?;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).ok()? == 0 {
            return None;
        }
        match line.get(..4)?.to_uppercase().as_str() {
            "EHLO" => say(&mut stream, "250-post.example\r\n250 AUTH PLAIN LOGIN")?,
            "AUTH" => {
                logins.fetch_add(1, Ordering::Relaxed);
                let nobody = manner == Manner::LetsNobodyIn;
                say(&mut stream, if nobody { "535 5.7.8 wrong password" } else { "235 welcome" })?;
            }
            "RCPT" if manner == Manner::Refuses => say(&mut stream, "550 5.1.1 nobody here by that name")?,
            "MAIL" | "RCPT" | "RSET" => say(&mut stream, "250 fine")?,
            "DATA" => {
                say(&mut stream, "354 go ahead")?;
                if manner == Manner::HangsUpDuring {
                    let _ = stream.read_exact(&mut [0; 64]);
                    return stream.get_ref().shutdown(Shutdown::Both).ok();
                }
                let mut raw = String::new();
                while !raw.ends_with("\r\n.\r\n") {
                    if stream.read_line(&mut raw).ok()? == 0 {
                        return None;
                    }
                }
                taken.lock().unwrap().push(raw[..raw.len() - 3].replace("\r\n..", "\r\n."));
                if manner == Manner::HangsUpAfter {
                    return None;
                }
                say(&mut stream, "250 taken")?;
            }
            "QUIT" => return say(&mut stream, "221 bye"),
            _ => say(&mut stream, "500 what?")?,
        }
    }
}

/// A connection to a server that can break.
pub struct Wire {
    pub at: SocketAddr,
    open: Arc<Mutex<Vec<TcpStream>>>,
    up: Arc<Mutex<bool>>,
}

impl Wire {
    pub fn to(server: SocketAddr) -> Wire {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let wire = Wire { at: listener.local_addr().unwrap(), open: Arc::default(), up: Arc::new(Mutex::new(true)) };
        let (open, up) = (wire.open.clone(), wire.up.clone());
        thread::spawn(move || {
            for here in listener.incoming().flatten() {
                if !*up.lock().unwrap() {
                    continue;
                }
                let there = TcpStream::connect(server).unwrap();
                for (mut from, mut to) in [
                    (here.try_clone().unwrap(), there.try_clone().unwrap()),
                    (there.try_clone().unwrap(), here.try_clone().unwrap()),
                ] {
                    thread::spawn(move || {
                        let _ = std::io::copy(&mut from, &mut to);
                        let _ = to.shutdown(Shutdown::Both);
                    });
                }
                open.lock().unwrap().extend([here, there]);
            }
        });
        wire
    }

    /// Breaks every connection there is, and any that is made until `mend`.
    pub fn cut(&self) {
        *self.up.lock().unwrap() = false;
        for stream in self.open.lock().unwrap().drain(..) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    pub fn mend(&self) {
        *self.up.lock().unwrap() = true;
    }
}
