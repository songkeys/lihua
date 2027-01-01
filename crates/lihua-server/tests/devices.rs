//! Computers that follow a server: with the app open, with nothing but
//! commands, and while the server is out of reach.

mod running;
#[path = "../../lihua-sync/tests/support/mod.rs"]
mod support;

use std::{
    collections::BTreeSet,
    fs,
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
    thread::sleep,
    time::{Duration, Instant},
};

use lihua_core::{
    Draft, DraftKind, DraftState, Event, Held, Hosts, Level, Person, Place, ProblemKind, Server, Store, Thread,
    store::{Actor, Change, Command, Filter, Outcome, View, Write},
};
use lihua_sync::{
    Engine, Error, Machine, SignIn, Unsubscribed,
    protocol::{Code, Who},
};
use running::{Mailbox, Running};
use serde::de::DeserializeOwned;
use serde_json::json;
use support::{MEI, Wire, aged, letter, send, services::DRAFTS, use_memory_for_secrets};
use tempfile::TempDir;
use tokio::runtime::Runtime;

/// A server that looks after Hua's mail.
struct World {
    runtime: Runtime,
    server: Option<Running>,
    at: SocketAddr,
    hua: Mailbox,
    dir: TempDir,
}

impl World {
    fn new() -> World {
        let (runtime, dir) = (Runtime::new().unwrap(), TempDir::new().unwrap());
        let server = runtime.block_on(Running::new(dir.path()));
        let hua = Mailbox::new("hua@lihua.example");
        hua.imap.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Does Friday work?"));
        World { runtime, at: server.at, server: Some(server), hua, dir }
    }

    /// The first computer, which comes in with the password of the mailbox.
    fn first(&self, server: SocketAddr) -> Computer {
        let Code { code, .. } = lihua_server::invite(self.dir.path()).unwrap();
        let dir = TempDir::new().unwrap();
        lihua_sync::enter(dir.path(), &server.to_string(), &self.hua.enter("Laptop", Some(&code))).unwrap();
        Computer::new(dir)
    }

    /// Another one, which comes in with a code from the first.
    fn another(&self, first: &Computer) -> Computer {
        let dir = TempDir::new().unwrap();
        lihua_sync::join(dir.path(), &self.at.to_string(), &first.code()).unwrap();
        Computer::new(dir)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        if let Some(server) = self.server.take().filter(|_| !std::thread::panicking()) {
            self.runtime.block_on(server.stop());
        }
    }
}

struct Computer {
    store: Store,
    events: Arc<Mutex<Vec<Event>>>,
    app: Option<Engine>,
    dir: TempDir,
}

impl Computer {
    fn new(dir: TempDir) -> Computer {
        Computer { store: Store::open(dir.path()).unwrap(), events: Arc::default(), app: None, dir }
    }

    fn dir(&self) -> &Path {
        self.dir.path()
    }

    /// The user opens the app.
    fn open(&mut self) {
        let events = self.events.clone();
        let on_event = move |event| {
            if event != Event::Changed {
                events.lock().unwrap().push(event);
            }
        };
        self.app = Some(Engine::start(self.dir(), Machine::Own, on_event).unwrap());
    }

    fn close(&mut self) {
        self.app = None;
    }

    /// Nothing has its files open any more.
    fn put_away(self) -> TempDir {
        self.dir
    }

    /// Whether the app is ready, so that nobody else does its work.
    fn is_looked_after(&self) -> bool {
        lihua_sync::flush(self.dir(), &Machine::Own, Duration::ZERO).is_ok_and(|flushed| !flushed)
    }

    /// The user does something in the app.
    fn order<T: DeserializeOwned>(&mut self, command: Command) -> T {
        let answer = self.store.order(&Actor::User, command).unwrap();
        self.app.as_ref().unwrap().poke();
        answer
    }

    /// Somebody gives a command, as `lihua` does.
    fn command<T: DeserializeOwned>(&mut self, actor: &Actor, command: Command) -> Result<T, Error> {
        lihua_sync::order(&mut self.store, actor, command)
    }

    /// What a command does first, a while after the last one.
    fn catch_up(&mut self) {
        self.store.heard(Some(0), None).unwrap();
        lihua_sync::catch_up(self.dir.path()).unwrap();
    }

    /// What the user was told, apart from changes.
    fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }

    fn until(&mut self, what: &str, mut is: impl FnMut(&mut Computer) -> bool) {
        let start = Instant::now();
        while !is(self) {
            let (following, queued) = (self.store.following(), self.store.queued());
            assert!(start.elapsed() < Duration::from_secs(30), "still waiting for: {what}\n{following:?}\n{queued:?}");
            sleep(Duration::from_millis(30));
        }
    }

    /// What keeps it from the server.
    fn trouble(&self) -> Option<ProblemKind> {
        self.store.following().unwrap().unwrap().trouble.map(|trouble| trouble.kind)
    }

    fn thread(&self, subject: &str) -> Option<Thread> {
        let views = [View::Inbox, View::Done, View::Screener];
        let list = |view| self.store.threads(&Filter { view, limit: 100, ..Filter::default() }).unwrap();
        views.into_iter().flat_map(list).find(|thread| thread.subject == subject)
    }

    fn place(&self, subject: &str) -> Option<Place> {
        self.thread(subject).map(|thread| thread.place)
    }

    /// What the letter about something says, if that is here.
    fn says(&self, subject: &str) -> Option<String> {
        let message = self.store.messages(&self.thread(subject)?.id).unwrap().remove(0);
        (message.held == Held::Whole).then(|| message.text.trim().to_owned())
    }

    fn account(&self) -> String {
        self.store.accounts().unwrap()[0].id.clone()
    }

    /// What lets another device in.
    fn code(&self) -> String {
        lihua_sync::new_code(self.dir()).unwrap().code
    }

    /// The names of the devices and agents that the server lets in, with their
    /// tokens' ids.
    fn tokens(&self) -> Vec<(String, String)> {
        lihua_sync::tokens(self.dir()).unwrap().into_iter().map(|token| (token.name, token.id)).collect()
    }
}

fn act(computer: &Computer, change: Change, subject: &str) -> Command {
    Command::Act { change, threads: vec![(&*computer.thread(subject).unwrap().id).into()], reason: None }
}

fn note(text: &str) -> Change {
    Change::Note { text: text.into() }
}

fn draft(computer: &Computer, body: &str) -> Write {
    Write {
        account_id: computer.account(),
        from: "hua@lihua.example".into(),
        kind: DraftKind::New,
        message_id: None,
        to: vec![Person::new("Mei", "mei@pens.example")],
        cc: vec![],
        bcc: vec![],
        subject: "Tea".into(),
        body: body.into(),
        files: vec![],
        signature: None,
        answer: None,
        remind_at: None,
    }
}

/// A letter with a file.
fn the_house(drawing: &str) -> String {
    let parts = format!(
        "--part\r\nContent-Type: text/plain\r\n\r\nSee the file.\r\n--part\r\nContent-Type: text/csv\r\n\
         Content-Disposition: attachment; filename=\"house.csv\"\r\n\r\n{drawing}--part--"
    );
    let headers = "MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"part\"\r\nSubject:";
    letter("house@pens.example", MEI, "The house", &parts).replacen("Subject:", headers, 1)
}

#[test]
fn computers_keep_up_with_their_server() {
    let world = World::new();
    let mut laptop = world.first(world.at);
    laptop.open();
    laptop.until("what was there is here", |it| it.says("Friday").as_deref() == Some("Does Friday work?"));
    let mut desk = world.another(&laptop);
    desk.open();
    desk.until("it is there too", |it| it.says("Friday").is_some());

    let drawing = "A house\r\n".repeat(50);
    world.hua.imap.put(&["INBOX"], &the_house(&drawing));
    for computer in [&mut laptop, &mut desk] {
        computer.until("new mail is told", |it| it.says("The house").is_some());
        // Old mail was not, and new mail is once.
        let [Event::Arrived { thread_id, .. }] = &computer.events()[..] else { panic!("{:?}", computer.events()) };
        assert_eq!(*thread_id, computer.thread("The house").unwrap().id);
    }

    // What is done on one shows there at once, and on the other soon.
    let done = act(&laptop, Change::Done, "Friday");
    laptop.order::<Outcome>(done);
    assert_eq!(laptop.place("Friday"), Some(Place::Done));
    desk.until("it is done there too", |it| it.place("Friday") == Some(Place::Done));
    laptop.until("nothing waits for the server", |it| it.store.queued().unwrap().is_empty());

    // Files come when somebody wants them.
    let house = laptop.store.messages(&laptop.thread("The house").unwrap().id).unwrap().remove(0);
    assert_eq!(house.attachments[0].path, None);
    let id = &house.attachments[0].id;
    lihua_sync::fetch_files(laptop.dir(), &Machine::Own, std::slice::from_ref(id)).unwrap();
    let file = laptop.store.file(id).unwrap();
    assert_eq!(lihua_sync::file(laptop.dir(), &Machine::Own, id).unwrap(), file);
    assert_eq!(fs::read_to_string(file).unwrap().trim_end(), drawing.trim_end());
}

#[test]
fn a_server_hands_on_old_letters_and_keeps_none() {
    let mut world = World::new();
    for day in [40, 400] {
        let raw = letter(&format!("{day}@pens.example"), MEI, &format!("Day {day}"), "Long ago");
        world.hua.imap.put(&["INBOX"], &aged(day, &raw));
    }
    let are_here = |it: &mut Computer| ["Friday", "Day 40", "Day 400"].iter().all(|about| it.says(about).is_some());
    let mut laptop = world.first(world.at);
    laptop.open();
    laptop.until("they are here", are_here);

    world.runtime.block_on(world.server.take().unwrap().stop());
    let server = world.runtime.block_on(Running::new(world.dir.path()));
    (world.at, world.server) = (server.at, Some(server));
    let person = fs::read_dir(world.dir.path().join("people")).unwrap().next().unwrap().unwrap();
    let mut server = Computer { store: Store::open(person.path()).unwrap(), ..laptop };
    server.until("the server has forgotten them", |it| it.says("Day 40").is_none() && it.says("Day 400").is_none());
    assert!(server.says("Friday").is_some() && server.thread("Day 400").unwrap().snippet == "Long ago");

    // For the next computer it fetches them again.
    let mut desk = world.first(world.at);
    desk.open();
    desk.until("they are here as well", are_here);
}

#[test]
fn what_is_done_without_the_server_reaches_it_later() {
    let world = World::new();
    let wire = Wire::to(world.at);
    let mut laptop = world.first(wire.at);
    laptop.open();
    laptop.until("the mail is here", |it| it.says("Friday").is_some());
    let mut desk = world.another(&laptop);
    desk.open();
    let write = Command::Write { over: None, write: draft(&laptop, "At four?"), reason: None };
    let tea: Draft = laptop.order(write);
    desk.until("the draft is there", |it| it.store.draft(&tea.id).is_ok());

    wire.cut();
    laptop.until("it says so", |it| it.trouble() == Some(ProblemKind::Lost));
    let done = act(&laptop, Change::Done, "Friday");
    laptop.order::<Outcome>(done);
    let plan = laptop.dir().join("plan.txt");
    fs::write(&plan, "First the walls").unwrap();
    let file = laptop.store.attach(&plan).unwrap();
    let account = laptop.account();
    let sent = send(&mut laptop.store, &account, "tom@pens.example", "The plan", "Here it is.", vec![file]);
    let too_late: Draft = laptop.order(Command::Send { draft: tea.version.clone(), at: None, reason: None });
    assert_eq!((laptop.place("Friday"), too_late.state), (Some(Place::Done), DraftState::Queued));

    // Meanwhile that letter becomes another one.
    let write = draft(&desk, "At five?");
    let tea: Draft = desk.order(Command::Write { over: Some(tea.version), write, reason: None });
    desk.until("the server knows", |it| it.store.queued().unwrap().is_empty());

    // Nobody waits for a server that is not there.
    let start = Instant::now();
    laptop.close();
    assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());
    laptop.open();
    assert!(world.hua.smtp.taken().is_empty());
    wire.mend();
    laptop.app.as_ref().unwrap().refresh();
    laptop.until("the letter has left", |it| it.store.draft(&sent).unwrap().state == DraftState::Sent);
    laptop.until("all is well", |it| it.trouble().is_none() && it.store.queued().unwrap().is_empty());
    let taken = world.hua.smtp.taken();
    assert!(taken.len() == 1 && taken[0].contains("plan.txt"), "{taken:?}");
    desk.until("it is done there too", |it| it.place("Friday") == Some(Place::Done));
    // What the user had not seen does not go out, and they hear of it.
    laptop.until("the draft is what it became", |it| it.store.draft(&tea.id).is_ok_and(|now| now.body == "At five?"));
    assert_eq!(laptop.store.draft(&tea.id).unwrap().state, DraftState::Editing);
    let refused = laptop.events().into_iter().filter(|event| matches!(event, Event::Refused { .. })).count();
    assert_eq!(refused, 1, "{:?}", laptop.events());
}

#[test]
fn commands_do_without_the_app() {
    let world = World::new();
    world.hua.imap.put_cut(&the_house("A house"));
    let wire = Wire::to(world.at);
    let (user, claude) = (&Actor::User, &Actor::Agent("claude".into()));
    let mut laptop = world.first(wire.at);
    laptop.until("the mail is here", |it| {
        assert!(lihua_sync::flush(it.dir(), &Machine::Own, Duration::ZERO).unwrap());
        it.says("Friday").is_some()
    });
    let mut desk = world.another(&laptop);
    lihua_sync::flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap();

    // A letter shows its file at once, though the server reads it only now.
    world.hua.imap.mend();
    let house = desk.thread("The house").unwrap().id;
    let listed = desk.store.messages(&house).unwrap().remove(0);
    assert_eq!((listed.held, listed.attachments.len()), (Held::Nothing, 0));
    lihua_sync::download(desk.dir(), &Machine::Own, &[listed.id]).unwrap();
    let read = desk.store.messages(&house).unwrap().remove(0);
    assert_eq!((read.text.trim(), &*read.attachments[0].name), ("See the file.", "house.csv"));

    // Who gives a command sees what came of it, wherever that was done.
    let pin = act(&laptop, Change::Pin, "Friday");
    laptop.command::<Outcome>(user, pin).unwrap();
    assert!(laptop.store.queued().unwrap().is_empty());
    let noted = act(&laptop, note("He wants an answer"), "Friday");
    laptop.command::<Outcome>(claude, noted).unwrap();
    assert_eq!(laptop.thread("Friday").unwrap().note.unwrap().agent.as_deref(), Some("claude"));
    desk.catch_up();
    let friday = desk.thread("Friday").unwrap();
    assert!(friday.pinned && friday.note.is_some());

    // The server says what goes.
    let change = [("agentLevel".to_owned(), json!("read"))].into_iter().collect();
    desk.command::<()>(user, Command::SetSettings { change }).unwrap();
    desk.command::<()>(user, Command::AgentLevel { name: "claude".into(), level: lihua_core::Level::Read }).unwrap();
    let noted = act(&laptop, note("Or not"), "Friday");
    let why = laptop.command::<Outcome>(claude, noted).unwrap_err().to_string();
    assert!(why.contains("this takes \"triage\""), "{why}");
    let tea: Draft =
        laptop.command(user, Command::Write { over: None, write: draft(&laptop, "At four?"), reason: None }).unwrap();
    desk.catch_up();
    let write = draft(&desk, "At five?");
    desk.command::<Draft>(user, Command::Write { over: Some(tea.version.clone()), write, reason: None }).unwrap();
    let sending = laptop.command::<Draft>(user, Command::Send { draft: tea.version, at: None, reason: None });
    assert!(matches!(sending, Err(Error::Store(lihua_core::Error::Refused(_)))), "{sending:?}");
    assert_eq!(laptop.store.draft(&tea.id).unwrap().body, "At five?");

    // Out of its reach the user can go on, and agents only read.
    wire.cut();
    laptop.catch_up();
    assert_eq!(laptop.trouble(), Some(ProblemKind::Lost));
    let unpin = act(&laptop, Change::Unpin, "Friday");
    laptop.command::<Outcome>(user, unpin.clone()).unwrap();
    assert_eq!(laptop.store.queued().unwrap().len(), 1);
    assert!(matches!(laptop.command::<Outcome>(claude, unpin), Err(Error::Lost(..))));
    wire.mend();
    laptop.catch_up();
    assert_eq!((laptop.trouble(), laptop.store.queued().unwrap().len()), (None, 0));
    desk.catch_up();
    assert!(!desk.thread("Friday").unwrap().pinned);

    // While the app is open the news is for the app.
    laptop.open();
    laptop.until("the app looks after it", |it| it.is_looked_after());
    world.hua.imap.put(&["INBOX"], &letter("2@pens.example", MEI, "Tea", "At four?"));
    let account = laptop.account();
    let change = [("label".to_owned(), json!("Letters"))].into_iter().collect();
    laptop.command::<()>(user, Command::UpdateAccount { id: account, change }).unwrap();
    laptop.until("the app has told of it", |it| it.events().iter().any(|it| matches!(it, Event::Arrived { .. })));
    laptop.until("the server knows", |it| it.store.queued().unwrap().is_empty());
}

#[test]
fn a_phone_hears_of_mail_while_nobody_looks_at_it() {
    let world = World::new();
    let wire = Wire::to(world.at);
    let mut laptop = world.first(world.at);
    laptop.open();
    laptop.until("the mail is here", |it| it.says("Friday").is_some());
    let dir = TempDir::new().unwrap();
    lihua_sync::join(dir.path(), &wire.at.to_string(), &laptop.code()).unwrap();
    let mut phone = Computer::new(dir);
    let visit = |phone: &Computer| {
        let events = phone.events.clone();
        let on_event = move |event| events.lock().unwrap().push(event);
        lihua_sync::visit(phone.dir(), &Machine::Own, Duration::from_secs(20), on_event)
    };
    assert!(visit(&phone).unwrap() && phone.says("Friday").is_some() && phone.events().is_empty());

    world.hua.imap.put(&["INBOX"], &letter("2@pens.example", MEI, "Saturday", "Or Saturday?"));
    laptop.until("it is on the server", |it| it.says("Saturday").is_some());
    for _ in 0..2 {
        assert!(visit(&phone).unwrap());
        let [Event::Arrived { thread_id, .. }] = &phone.events()[..] else { panic!("{:?}", phone.events()) };
        assert_eq!(*thread_id, phone.thread("Saturday").unwrap().id);
        assert_eq!(phone.says("Saturday").as_deref(), Some("Or Saturday?"));
    }

    wire.cut();
    assert!(visit(&phone).is_err() && phone.trouble().is_none(), "it may be over before anybody opens the app");
    wire.mend();
    phone.open();
    phone.until("the app looks after it again", |it| it.is_looked_after());
    assert!(!visit(&phone).unwrap());
}

#[test]
fn accounts_are_kept_by_the_server() {
    let world = World::new();
    let list = "List-Unsubscribe: <https://bakery.example/out>\r\nSubject:";
    let news = letter("2@bakery.example", "Bakery <news@bakery.example>", "New bread", "Rye.");
    world.hua.imap.put(&["INBOX"], &news.replacen("Subject:", list, 1));
    let mut laptop = world.first(world.at);
    laptop.open();
    laptop.until("the mail is here", |it| it.says("New bread").is_some());

    // Whether the app is open or not, what came of it is here at once.
    laptop.close();
    let work = Mailbox::new("hua@work.example");
    let second = lihua_sync::sign_in(&mut laptop.store, &Machine::Own, work.sign_in()).unwrap();
    assert_eq!(laptop.store.account(&second).unwrap().email, work.email);
    work.smtp.is(support::Manner::LetsNobodyIn);
    let again = SignIn { id: Some(second.clone()), ..work.sign_in() };
    let problem = lihua_sync::sign_in(&mut laptop.store, &Machine::Own, again).unwrap_err();
    assert_eq!(problem.kind, ProblemKind::Password, "{problem:?}");
    laptop.open();
    lihua_sync::remove_account(&mut laptop.store, &Machine::Own, &second).unwrap();
    assert!(laptop.store.account(&second).is_err());

    let message = laptop.store.messages(&laptop.thread("New bread").unwrap().id).unwrap().remove(0);
    let asked = lihua_sync::unsubscribe(&mut laptop.store, &Machine::Own, &Actor::User, &message, None).unwrap();
    assert_eq!(asked, Unsubscribed::Page("https://bakery.example/out".into()));
}

#[test]
fn a_computer_moves_its_mail_to_a_server() {
    use_memory_for_secrets();
    let world = World::new();
    let wire = Wire::to(world.at);
    let work = Mailbox::new("hua@work.example");
    let mut laptop = Computer::new(TempDir::new().unwrap());
    for (mailbox, keeps_sent) in [(&world.hua, true), (&work, false)] {
        let server = Server::Hosts(Hosts { keeps_sent, ..mailbox.hosts() });
        lihua_sync::sign_in(&mut laptop.store, &Machine::Own, SignIn { server, ..mailbox.sign_in() }).unwrap();
    }
    laptop.open();
    laptop.until("the mail is here", |it| it.says("Friday").is_some());
    let noted = act(&laptop, note("He wants an answer"), "Friday");
    laptop.order::<Outcome>(noted);
    let (plan, walls) = (laptop.dir().join("plan.txt"), "First the walls\r\n".repeat(150_000));
    fs::write(&plan, &walls).unwrap();
    let write = Write { files: vec![laptop.store.attach(&plan).unwrap()], ..draft(&laptop, "At four?") };
    let tea: Draft = laptop.order(Command::Write { over: None, write, reason: None });

    let Code { code, .. } = lihua_server::invite(world.dir.path()).unwrap();
    let come = |from: &Path, code: &str, who, tell: &dyn Fn(Event)| {
        lihua_sync::move_in(from, &wire.at.to_string(), Some(code.into()), who, tell)
    };
    let go = |from: &Path, tell: &dyn Fn(Event)| come(from, &code, Who::Anybody, tell);
    laptop.until("the app looks after it", |it| it.is_looked_after());
    assert!(go(laptop.dir(), &|_| {}).unwrap_err().to_string().contains("Lihua is open"));
    laptop.close();
    // The server is not let in to one of the accounts.
    work.smtp.is(support::Manner::LetsNobodyIn);
    let refused = go(laptop.dir(), &|_| {});
    assert!(matches!(&refused, Err(Error::Told(problem)) if problem.kind == ProblemKind::Password), "{refused:?}");
    work.smtp.is(support::Manner::Takes);
    // The line breaks when half of it is there.
    let cut = |event| {
        if matches!(event, Event::Moving { share, .. } if share > 0.0) {
            wire.cut();
        }
    };
    assert!(matches!(go(laptop.dir(), &cut), Err(Error::Lost(..))));
    wire.mend();
    // Another device finds nothing there yet, and does not take the place of what is on its way.
    let phone = TempDir::new().unwrap();
    let refused = lihua_sync::enter(phone.path(), &world.at.to_string(), &world.hua.enter("Phone", None));
    assert!(matches!(&refused, Err(Error::Told(problem)) if problem.kind == ProblemKind::Stranger), "{refused:?}");
    // The computer goes on by itself.
    laptop.open();
    work.imap.put(&["INBOX"], &letter("2@pens.example", MEI, "Monday", "Or on Monday?"));
    laptop.until("new mail comes", |it| it.says("Monday").is_some());

    // A letter has only just left, and nobody but this computer has it yet.
    let account = laptop.store.accounts().unwrap()[1].id.clone();
    send(&mut laptop.store, &account, "tom@pens.example", "Thanks", "It was good.", vec![]);
    laptop.app.as_ref().unwrap().poke();
    laptop.until("it is here", |it| it.says("Thanks").is_some());
    laptop.close();
    let laptop = laptop.put_away();
    let told = Mutex::new(vec![]);
    go(laptop.path(), &|event| told.lock().unwrap().push(event)).unwrap();
    let [first, second, .., last] = &told.into_inner().unwrap()[..] else { panic!("it tells how far it is") };
    let signing_in = |mailbox: &Mailbox| Event::Moving { account: Some(mailbox.email.into()), share: 0.0 };
    assert_eq!((first, second), (&signing_in(&world.hua), &signing_in(&work)));
    assert_eq!(last, &Event::Moving { account: None, share: 1.0 });
    let mut laptop = Computer::new(laptop);
    for account in laptop.store.accounts().unwrap() {
        let kept = keyring_core::Entry::new("Lihua", &account.id).unwrap().get_password();
        assert!(matches!(kept, Err(keyring_core::Error::NoEntry)), "a password has stayed");
    }

    // From now on the server hears of new mail first.
    laptop.open();
    work.imap.put(&["INBOX"], &letter("3@pens.example", MEI, "Tuesday", "Or on Tuesday?"));
    laptop.until("new mail comes", |it| it.says("Tuesday").is_some());
    let [Event::Arrived { thread_id, .. }] = &laptop.events()[..] else { panic!("{:?}", laptop.events()) };
    assert_eq!(*thread_id, laptop.thread("Tuesday").unwrap().id);
    // It has all that only this computer had.
    let mut desk = world.another(&laptop);
    desk.open();
    let all = ["Friday", "Monday", "Tuesday", "Thanks"];
    desk.until("all is there", |it| all.iter().all(|about| it.says(about).is_some()));
    for computer in [&laptop, &desk] {
        assert_eq!(computer.thread("Friday").unwrap().note.unwrap().text, "He wants an answer");
        assert_eq!(computer.store.accounts().unwrap().len(), 2);
    }
    // The server knows its draft by the copy at the mail service, and takes in what is begun there.
    let cake = letter("4@lihua.example", "Li Hua <hua@lihua.example>", "Cake", "Shall I bring one?");
    world.hua.imap.put(&[DRAFTS], &cake);
    desk.app.as_ref().unwrap().refresh();
    desk.until("both are there", |it| it.store.drafts().unwrap().len() > 1);
    let drafts = desk.store.drafts().unwrap();
    assert_eq!(drafts.iter().map(|draft| &*draft.subject).collect::<BTreeSet<_>>(), ["Cake", "Tea"].into());

    desk.order::<()>(Command::SetSettings { change: [("undoSendSeconds".to_owned(), json!(0))].into_iter().collect() });
    desk.order::<Draft>(Command::Send { draft: tea.version, at: None, reason: None });
    desk.until("the letter has left", |it| it.store.draft(&tea.id).unwrap().state == DraftState::Sent);
    let taken = world.hua.smtp.taken();
    assert!(taken.len() == 1 && taken[0].contains(&walls), "{} letters", taken.len());
    assert_eq!(work.smtp.taken().len(), 1, "it is not sent again");

    // The mail of another computer cannot come on top of that.
    let mut old = Computer::new(TempDir::new().unwrap());
    lihua_sync::sign_in(&mut old.store, &Machine::Own, world.hua.sign_in()).unwrap();
    let refused = go(old.dir(), &|_| {});
    assert!(matches!(&refused, Err(Error::Told(problem)) if problem.kind == ProblemKind::LivesThere), "{refused:?}");
    // One whose mailbox is there but signs nobody in may be somebody else's, who then says so.
    let mut mei = Computer::new(TempDir::new().unwrap());
    lihua_sync::sign_in(&mut mei.store, &Machine::Own, work.sign_in()).unwrap();
    let Code { code, .. } = lihua_server::invite(world.dir.path()).unwrap();
    let refused = come(mei.dir(), &code, Who::Anybody, &|_| {});
    assert!(matches!(&refused, Err(Error::Told(problem)) if problem.kind == ProblemKind::Shut), "{refused:?}");
    come(mei.dir(), &code, Who::New, &|_| {}).unwrap();
}

#[test]
fn a_computer_comes_and_goes() {
    let world = World::new();
    let wire = Wire::to(world.at);
    let mut laptop = world.first(wire.at);
    laptop.open();
    laptop.until("the mail is here", |it| it.says("Friday").is_some());
    let mut desk = world.another(&laptop);
    lihua_sync::flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap();

    // The laptop is lost. What is on it stays there, and goes nowhere.
    let (name, token) = desk.tokens().remove(0);
    assert_eq!(name, "Laptop");
    lihua_sync::revoke(desk.dir(), &token).unwrap();
    laptop.app.as_ref().unwrap().refresh();
    laptop.until("it is let in no more", |it| it.trouble() == Some(ProblemKind::SignedOut));
    let done = act(&laptop, Change::Done, "Friday");
    laptop.order::<Outcome>(done);
    // Somebody else has a code for it. That would hand them what was done here.
    let (mei, theirs) = (Mailbox::new("mei@lihua.example"), TempDir::new().unwrap());
    let Code { code, .. } = lihua_server::invite(world.dir.path()).unwrap();
    lihua_sync::enter(theirs.path(), &world.at.to_string(), &mei.enter("Tablet", Some(&code))).unwrap();
    let theirs = Computer::new(theirs);
    let refused = lihua_sync::join(laptop.dir(), &wire.at.to_string(), &theirs.code());
    assert!(matches!(refused, Err(Error::Told(why)) if why.kind == ProblemKind::Stranger));
    assert_eq!((laptop.store.queued().unwrap().len(), theirs.tokens().len()), (1, 1));
    // It is found again, and goes on where it was.
    lihua_sync::join(laptop.dir(), &wire.at.to_string(), &desk.code()).unwrap();
    laptop.until("all is well", |it| it.trouble().is_none() && it.store.queued().unwrap().is_empty());
    desk.catch_up();
    assert_eq!(desk.place("Friday"), Some(Place::Done));
    assert_eq!(desk.tokens().len(), 2);

    // One that has mail of its own, or is open, cannot come, and does not use
    // up the code by trying.
    let code = desk.code();
    let join = |dir: &TempDir| lihua_sync::join(dir.path(), &world.at.to_string(), &code).map_err(|e| e.to_string());
    let alone = TempDir::new().unwrap();
    Store::open(alone.path()).unwrap().add_account("hua@work.example", "Li Hua", "Work", None).unwrap();
    assert!(join(&alone).unwrap_err().contains("mail of its own"));
    let mut tablet = Computer::new(TempDir::new().unwrap());
    tablet.open();
    tablet.until("the app looks after it", |it| it.is_looked_after());
    assert!(join(&tablet.dir).unwrap_err().contains("Lihua is open"));
    let tablet = tablet.put_away();
    join(&tablet).unwrap();

    // It leaves for good, but not while something would be lost by that.
    let leave = |dir: &Path, anyway| lihua_sync::leave(dir, anyway, || {}).map_err(|error| error.to_string());
    assert!(leave(laptop.dir(), true).unwrap_err().contains("Lihua is open"));
    laptop.close();
    wire.cut();
    assert!(leave(laptop.dir(), false).is_err());
    wire.mend();
    let laptop = laptop.put_away();
    leave(laptop.path(), false).unwrap();
    let left: Vec<_> = fs::read_dir(laptop.path()).unwrap().map(|file| file.unwrap().file_name()).collect();
    assert_eq!(left, ["sync.lock"]);
    let [_, (_, token)] = &desk.tokens()[..] else { panic!("{:?}", desk.tokens()) };
    lihua_sync::revoke(desk.dir(), token).unwrap();
    leave(tablet.path(), false).unwrap();
    // Whoever moves out is not let in any more, and neither are their agents.
    lihua_sync::let_agent_in(desk.dir(), "Codex", Level::Read).unwrap();
    assert_eq!(desk.tokens()[1].0, "codex");
    let agents = desk.store.agents().unwrap();
    assert_eq!((agents[0].name.as_str(), agents[0].level, agents[0].last_seen), ("codex", Level::Read, None));
    lihua_sync::move_out(desk.dir()).unwrap();
    assert!(lihua_sync::tokens(desk.dir()).is_err());
    // A server that is no more keeps nobody.
    drop(world);
    let desk = desk.put_away();
    assert!(leave(desk.path(), false).is_err());
    leave(desk.path(), true).unwrap();
}
