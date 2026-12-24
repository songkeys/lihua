//! A server and its devices, with everything that may come between them.

use std::fs;

use serde::de::DeserializeOwned;
use serde_json::json;
use tempfile::TempDir;

use super::*;
use crate::{
    Draft, DraftKind, DraftState, Kind as What, Person, Place, ProblemKind, Role, mime,
    store::{Change, Filter, Outcome, Sending, ThreadRef, View, Write},
};

const ME: &str = "hua@lihua.example";
const PEOPLE: [&str; 5] =
    ["mei@pens.example", "tom@pens.example", "rex@pitch.example", "news@bakery.example", "leslie@grant.example"];
const DAY: i64 = 24 * 3_600_000;

struct Server {
    store: Store,
    account: String,
    letters: u32,
    dir: TempDir,
}

fn server() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.keep_feed().unwrap();
    let account = store.add_account(ME, "Li Hua", "Letters", None).unwrap().id;
    Server { store, account, letters: 0, dir }
}

impl Server {
    /// Receives a letter, which may answer the letter with the number `to`.
    /// Gives its conversation.
    fn receive(&mut self, from: &str, to: Option<u32>, role: Role) -> String {
        self.letters += 1;
        let n = self.letters;
        let answers = to.map(|to| format!("In-Reply-To: <{to}@test>\r\n")).unwrap_or_default();
        let list = if from.starts_with("news") { "List-Unsubscribe: <https://bakery.example/out>\r\n" } else { "" };
        let raw = format!(
            "From: <{from}>\r\nTo: {ME}\r\nSubject: Letter {n}\r\nMessage-ID: <{n}@test>\r\n{answers}{list}\r\nHello {n}\r\n"
        );
        let mail = mime::read(raw.as_bytes(), now(), false).unwrap();
        self.store.arrive(&self.account, role, None, false, false, &mail).unwrap().thread_id
    }

    /// Takes the next letter whose time has come and sends it.
    fn send(&mut self) -> Option<Draft> {
        let draft = self.store.take_draft(&self.account, now() + 60_000).unwrap()?;
        let raw = self.store.compose(&draft.id).unwrap().raw;
        self.store.draft_sent(&draft.id).unwrap();
        self.store.file_draft(&draft.id, &mime::read(&raw, now(), false).unwrap()).unwrap();
        Some(draft)
    }

    /// Has it put back to how it was when `then` was made.
    fn restore(&mut self, then: &TempDir) {
        let dir = tempfile::tempdir().unwrap();
        fs::copy(then.path().join("lihua.db"), dir.path().join("lihua.db")).unwrap();
        self.store = Store::open(dir.path()).unwrap();
        self.store.db.execute("UPDATE feed SET epoch = ?", [crate::ids::fresh("feed")]).unwrap();
        self.dir = dir;
    }

    fn back_up(&self) -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lihua.db");
        self.store.db.execute("VACUUM INTO ?", [path.to_str()]).unwrap();
        dir
    }
}

struct Device {
    store: Store,
    /// Hears the same, and has nobody who does anything.
    idle: Store,
    dir: TempDir,
}

fn device() -> Device {
    let dir = tempfile::tempdir().unwrap();
    let [store, idle] = ["used", "idle"].map(|name| {
        let mut store = Store::open(dir.path().join(name)).unwrap();
        store.follow("https://mail.lihua.example").unwrap();
        store
    });
    Device { store, idle, dir }
}

/// One that knows what the server has.
fn device_of(server: &Server) -> Device {
    let mut device = device();
    assert_eq!(device.listen_to_all(server), []);
    device
}

impl Device {
    fn order<T: DeserializeOwned>(&mut self, command: Command) -> T {
        self.store.order(&Actor::User, command).unwrap()
    }

    /// Hears one page of what is new, and whether there is more.
    fn listen(&mut self, server: &Server, size: usize) -> (bool, Vec<News>) {
        let page = match server.store.page(self.store.cursor().unwrap().as_deref(), size).unwrap() {
            Some(page) => page,
            None => {
                self.store.start_over().unwrap();
                self.idle.start_over().unwrap();
                server.store.page(None, size).unwrap().unwrap()
            }
        };
        let page: Page = serde_json::from_str(&serde_json::to_string(&page).unwrap()).unwrap();
        self.idle.take(&page).unwrap();
        let news = self.store.take(&page).unwrap();
        // Without what the user did, it is what the server told.
        let tx = self.store.db.transaction().unwrap();
        take_back(&tx).unwrap();
        assert_same(&tx, &self.idle.db);
        (page.more, news)
    }

    fn listen_to_all(&mut self, server: &Server) -> Vec<News> {
        let mut news = vec![];
        loop {
            let (more, new) = self.listen(server, 7);
            news.extend(new);
            if !more {
                return news;
            }
        }
    }

    /// Hands over what is queued, and hears the answers.
    fn hand_over(&mut self, server: &mut Server) -> Vec<Answer> {
        let queued = self.store.queued().unwrap();
        let (answers, at) = server.store.carry(&queued).unwrap();
        self.store.answered(&queued, &answers, at).unwrap();
        answers
    }

    /// It has what the server has, and nothing is left to be settled.
    fn same_as(&self, server: &Server) {
        assert_same(&self.store.db, &server.store.db);
        for table in ["queue", "bases", "stale"] {
            let left = format!("SELECT count(*) FROM {table}");
            assert_eq!(self.store.db.query_row(&left, [], |r| r.get(0)), Ok(0), "{table}");
        }
    }

    fn place(&self, thread: &str) -> Place {
        self.store.thread(thread).unwrap().place
    }
}

/// Everything a server and its devices both have.
fn rows(db: &Connection) -> Vec<(&'static str, String, Row)> {
    let mut rows = vec![];
    for kind in &KINDS {
        // What was sent long ago is told as the message it became.
        let which = if kind.name == "draft" { "state <> 'sent'" } else { "true" };
        let sql = format!("SELECT {} FROM {} WHERE {which}", kind.key, kind.table);
        for id in all(db, &sql, [], |r| r.get::<_, String>(0)).unwrap() {
            let row = mirror::find(db, kind, &id).unwrap().unwrap();
            rows.push((kind.name, id, row));
        }
    }
    rows
}

fn assert_same(here: &Connection, there: &Connection) {
    let (here, there) = (rows(here), rows(there));
    let differ: Vec<_> = here.iter().filter(|row| !there.contains(row)).collect();
    let lacking: Vec<_> = there.iter().filter(|row| !here.contains(row)).collect();
    assert!(differ.is_empty() && lacking.is_empty(), "here: {differ:#?}\nthere: {lacking:#?}");
}

fn letter(account: &str, body: &str) -> Write {
    Write {
        account_id: account.to_owned(),
        kind: DraftKind::New,
        message_id: None,
        from: ME.into(),
        to: vec![Person::new("", "tom@pens.example")],
        cc: vec![],
        bcc: vec![],
        subject: "Tea".into(),
        body: body.into(),
        files: vec![],
    }
}

fn write(account: &str, body: &str) -> Command {
    Command::Write { over: None, write: letter(account, body) }
}

fn send(draft: &Draft) -> Command {
    Command::Send { draft: draft.version.clone(), at: None, reason: None }
}

fn problem() -> Problem {
    Problem { kind: ProblemKind::Refused, host: None, said: None, text: "no".into() }
}

#[test]
fn a_column_is_mirrored_or_known_to_stay_where_it_is() {
    let stays = [
        ("threads", "unsettled"),
        ("messages", "row"),
        ("messages", "rfc_id"),
        ("messages", "refs"),
        ("attachments", "here"),
        ("drafts", "try_at"),
        ("drafts", "rfc_id"),
        ("activity", "row"),
    ];
    let store = server().store;
    for kind in &KINDS {
        let columns = format!("SELECT name FROM pragma_table_info('{}')", kind.table);
        for column in all(&store.db, &columns, [], |r| r.get::<_, String>(0)).unwrap() {
            let mirrored = kind.columns().any(|(name, _)| name == column);
            assert!(mirrored != stays.contains(&(kind.table, &column)), "{}.{column}", kind.table);
        }
    }
}

#[test]
fn a_letter_taken_back_before_the_server_hears_of_it_never_leaves() {
    let mut server = server();
    let mut device = device_of(&server);
    let draft: Draft = device.order(write(&server.account, "Tomorrow?"));
    let sending: Sending = device.order(send(&draft));
    assert_eq!(sending.draft.state, DraftState::Queued);
    // The time to take it back is over, but nobody has sent it yet.
    device.store.db.execute("UPDATE queue SET at = at - 60000", []).unwrap();
    device.order::<Draft>(Command::Unsend { draft: sending.draft.version });

    device.hand_over(&mut server);
    assert_eq!(server.send(), None);
    device.listen_to_all(&server);
    device.same_as(&server);
    let drafts = device.store.drafts().unwrap();
    assert_eq!((drafts[0].state, &*drafts[0].body), (DraftState::Editing, "Tomorrow?"));
}

#[test]
fn what_the_server_refuses_is_taken_back() {
    let mut server = server();
    let thread = server.receive("mei@pens.example", None, Role::Archive);
    server.store.order::<Outcome>(&Actor::User, act(Change::Inbox, &thread)).unwrap();
    let mut device = device_of(&server);

    // A second letter comes while the user puts the first one away.
    let seen = ThreadRef { id: thread.clone(), seen: Some(1) };
    device.order::<Outcome>(Command::Act { change: Change::Done, threads: vec![seen], reason: None });
    assert_eq!(device.place(&thread), Place::Done);
    server.receive("mei@pens.example", Some(1), Role::Inbox);
    let Answer::Done(outcome) = device.hand_over(&mut server).remove(0) else { panic!() };
    assert_eq!(serde_json::from_value::<Outcome>(outcome).unwrap().failed(), 1);
    device.listen_to_all(&server);
    assert_eq!(device.place(&thread), Place::Inbox);
    device.same_as(&server);

    // A letter that somebody else has sent meanwhile cannot be changed.
    let draft: Draft = device.order(write(&server.account, "Tea?"));
    device.hand_over(&mut server);
    device.listen_to_all(&server);
    server.store.order::<Sending>(&Actor::User, send(&draft)).unwrap();
    device.order::<()>(Command::Discard { draft: draft.version });
    assert!(device.store.drafts().unwrap().is_empty());
    assert!(matches!(&device.hand_over(&mut server)[..], [Answer::Refused(why)] if why.contains("has changed")));
    device.listen_to_all(&server);
    assert_eq!(device.store.drafts().unwrap()[0].state, DraftState::Queued);
    device.same_as(&server);
}

#[test]
fn the_server_asks_for_the_files_it_lacks() {
    let mut server = server();
    let mut device = device_of(&server);
    let path = device.dir.path().join("menu.txt");
    fs::write(&path, "tea, cake").unwrap();
    let file = device.store.attach(&path).unwrap();
    let write = Write { files: vec![file.clone()], ..letter(&server.account, "The menu") };
    device.order::<Outcome>(Command::Act { change: Change::Done, threads: vec![], reason: None });
    let draft: Draft = device.order(Command::Write { over: None, write });
    device.order::<Sending>(send(&draft));

    let answers = device.hand_over(&mut server);
    assert_eq!(answers[1..], [Answer::Needs(vec![file.id.clone()])]);
    assert_eq!(device.store.queued().unwrap().len(), 2);
    assert!(server.store.drafts().unwrap().is_empty());

    let folder = server.dir.path().join("drafts").join(&file.id);
    fs::create_dir(&folder).unwrap();
    fs::copy(device.store.file(&file.id).unwrap(), folder.join("menu.txt")).unwrap();
    let handed_over = device.store.queued().unwrap();
    device.hand_over(&mut server);
    assert_eq!(server.send().unwrap().files, [file]);
    // It is not asked for again when the answer was lost and the letter is gone.
    fs::remove_dir_all(folder).unwrap();
    assert!(matches!(server.store.carry(&handed_over).unwrap().0[..], [Answer::Done(_), Answer::Done(_)]));
}

#[test]
fn a_server_that_was_put_back_to_an_earlier_day_is_followed_from_there() {
    let mut server = server();
    server.receive("mei@pens.example", None, Role::Inbox);
    let earlier = server.back_up();
    server.receive("tom@pens.example", None, Role::Inbox);
    let mut device = device_of(&server);

    // Of what the user did since, the server knew one thing that the device
    // was not answered yet, and does not know another.
    let [tea, menu]: [Draft; 2] = ["Tea?", "The menu"].map(|body| device.order(write(&server.account, body)));
    device.hand_over(&mut server);
    device.listen_to_all(&server);
    let change = letter(&server.account, "Tea at five?");
    device.order::<Draft>(Command::Write { over: Some(tea.version), write: change });
    server.store.carry(&device.store.queued().unwrap()).unwrap();
    device.listen_to_all(&server);
    device.order::<()>(Command::Discard { draft: menu.version });

    server.restore(&earlier);
    device.hand_over(&mut server);
    device.listen_to_all(&server);
    device.same_as(&server);
    assert_eq!(device.store.threads(&Filter { view: View::Screener, limit: 9, ..Filter::default() }).unwrap().len(), 1);
    let drafts = device.store.drafts().unwrap();
    assert_eq!(drafts.iter().map(|draft| &*draft.body).collect::<Vec<_>>(), ["Tea at five?"]);
}

#[test]
fn a_device_tells_the_user_what_is_new() {
    let mut server = server();
    let known = server.receive("mei@pens.example", None, Role::Inbox);
    server.store.order::<Value>(&Actor::User, Command::Welcome { address: "mei@pens.example".into() }).unwrap();
    let mut device = device_of(&server);

    server.receive("rex@pitch.example", None, Role::Inbox);
    assert_eq!(device.listen_to_all(&server), [], "a stranger waits in the screener");
    server.receive("mei@pens.example", Some(1), Role::Inbox);
    let News::Arrived { thread_id, message_id } = device.listen_to_all(&server).remove(0) else { panic!() };
    assert_eq!((thread_id, device.store.message(&message_id).unwrap().subject), (known, "Letter 3".to_owned()));

    // Even when the conversation is on the next page.
    server.receive("mei@pens.example", None, Role::Inbox);
    server.store.db.execute("UPDATE threads SET pinned = 1 WHERE subject = 'Letter 4'", []).unwrap();
    while !matches!(device.listen(&server, 1).1[..], [News::Arrived { .. }]) {}
    assert_eq!(device.listen_to_all(&server), []);

    let [sent, stuck] = ["Sent", "Stuck"].map(|body| {
        let draft: Draft = device.order(write(&server.account, body));
        device.order::<Sending>(send(&draft)).draft.id
    });
    device.hand_over(&mut server);
    assert_eq!(server.send().unwrap().id, sent);
    server.store.take_draft(&server.account, now() + 60_000).unwrap();
    server.store.draft_failed(&stuck, &problem()).unwrap();
    let news = device.listen_to_all(&server);
    assert!(news.iter().any(|news| matches!(news, News::Sent { draft_id, .. } if *draft_id == sent)), "{news:?}");
    assert!(news.contains(&News::NotSent { draft_id: stuck, error: problem() }), "{news:?}");
    assert_eq!(news.len(), 2);
}

fn act(change: Change, thread: &str) -> Command {
    Command::Act { change, threads: vec![thread.into()], reason: None }
}

/// Random enough, and the same every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.roll(n) == 0
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        if of.is_empty() { None } else { Some(&of[self.roll(of.len())]) }
    }
}

/// Something a user might do, going by what they have before them.
fn whim(dice: &mut Dice, store: &Store, account: &str) -> Option<Command> {
    let view = *dice.pick(&[View::Inbox, View::Inbox, View::Later, View::Done, View::Screener, View::Trash])?;
    let threads = store.threads(&Filter { view, limit: 20, ..Filter::default() }).unwrap();
    let drafts = store.drafts().unwrap();
    let draft = dice.pick(&drafts).cloned();
    Some(match dice.roll(16) {
        0..=6 => {
            let changes = [
                Change::Done,
                Change::Inbox,
                Change::Later { until: None },
                Change::Later { until: Some(now() + DAY) },
                Change::Trash,
                Change::Read,
                Change::Unread,
                Change::Pin,
                Change::Unpin,
                Change::Mute,
                Change::Note { text: format!("note {}", dice.roll(9)) },
            ];
            let some = threads.iter().skip(dice.roll(threads.len().max(1))).take(1 + dice.roll(3));
            let threads = some.map(|t| ThreadRef { id: t.id.clone(), seen: Some(t.count) }).collect();
            Command::Act { change: dice.pick(&changes).cloned()?, threads, reason: None }
        }
        7 => Command::Undo { id: store.last_batch(&Actor::User).unwrap()? },
        8 => Command::Welcome { address: (*dice.pick(&PEOPLE)?).into() },
        9 => Command::Block { address: (*dice.pick(&PEOPLE)?).into() },
        10 => {
            let kind = *dice.pick(&[What::Person, What::Notice, What::Newsletter])?;
            Command::Sort { address: (*dice.pick(&PEOPLE)?).into(), kind }
        }
        11 | 12 => Command::Write {
            over: draft.filter(|_| dice.one_in(2)).map(|draft| draft.version),
            write: letter(account, &format!("draft {}", dice.roll(1000))),
        },
        13 => send(&draft?),
        14 if dice.one_in(2) => Command::Unsend { draft: draft?.version },
        14 => Command::Discard { draft: draft?.version },
        _ if dice.one_in(2) => {
            let change = json!({ "undoSendSeconds": dice.roll(30), "screener": !dice.one_in(4) });
            Command::SetSettings { change: change.as_object()?.clone() }
        }
        _ => {
            let change = json!({ "signature": format!("Hua {}", dice.roll(9)) });
            Command::UpdateAccount { id: account.to_owned(), change: change.as_object()?.clone() }
        }
    })
}

/// What goes on at the server without the user: mail, an agent, letters leaving.
fn happen(dice: &mut Dice, server: &mut Server) {
    match dice.roll(8) {
        0..=3 => {
            let answers = (server.letters > 0 && dice.one_in(2)).then(|| 1 + dice.roll(server.letters as usize) as u32);
            let role = *dice.pick(&[Role::Inbox, Role::Inbox, Role::Inbox, Role::Archive, Role::Sent]).unwrap();
            let from = if role == Role::Sent { ME } else { dice.pick(&PEOPLE).unwrap() };
            server.receive(from, answers, role);
        }
        4 => {
            let agent = Actor::Agent("codex".into());
            server.store.meet("codex").unwrap();
            let over = server.store.drafts().unwrap().into_iter().find(|draft| draft.agent.is_some());
            let write = letter(&server.account, &format!("by an agent {}", dice.roll(1000)));
            let write = Command::Write { over: over.map(|draft| draft.version), write };
            if let Ok(draft) = server.store.order(&agent, write) {
                let _ = server.store.order::<Sending>(&agent, send(&draft));
            }
        }
        5 if dice.one_in(2) => _ = server.send(),
        5 => {
            let Some(draft) = server.store.take_draft(&server.account, now() + 60_000).unwrap() else { return };
            match dice.roll(3) {
                0 => server.store.draft_failed(&draft.id, &problem()).unwrap(),
                1 => server.store.draft_unsure(&draft.id, &problem()).unwrap(),
                _ => server.store.draft_waits(&draft.id, &problem()).unwrap(),
            }
        }
        6 => server.store.synced(&server.account, None).unwrap(),
        _ => _ = server.store.wake(now() + 2 * DAY).unwrap(),
    }
}

/// Each of these once found something that was wrong.
#[test]
fn whatever_happens_everyone_ends_up_with_the_same_mail() {
    live_through([1, 26, 74, 1001, 1042, 2004, 3013]);
}

#[test]
#[ignore = "takes minutes; run it with --release after a change to how devices follow"]
fn whatever_happens_a_thousand_times() {
    std::thread::scope(|scope| {
        (0..4).for_each(|n| _ = scope.spawn(move || live_through((1..=1000).filter(|seed| seed % 4 == n))));
    });
}

fn live_through(seeds: impl IntoIterator<Item = u64>) {
    for seed in seeds {
        let mut dice = Dice(seed * 7919);
        let mut server = server();
        let account = server.account.clone();
        (0..dice.roll(30)).for_each(|_| happen(&mut dice, &mut server));
        let mut backup = server.back_up();
        let mut devices = [device(), device()];
        for _ in 0..120 {
            let n = dice.roll(2);
            let device = &mut devices[n];
            match dice.roll(9) {
                0..=2 => happen(&mut dice, &mut server),
                3..=5 => {
                    if let Some(whim) = whim(&mut dice, &device.store, &account) {
                        // It may be refused, as on a computer alone.
                        let _ = device.store.order::<Value>(&Actor::User, whim);
                    }
                }
                // The line breaks before the answer has come.
                6 if dice.one_in(3) => _ = server.store.carry(&device.store.queued().unwrap()).unwrap(),
                6 => _ = device.hand_over(&mut server),
                7 => _ = device.listen(&server, 1 + dice.roll(20)),
                _ => match dice.roll(9) {
                    0 => backup = server.back_up(),
                    1 => server.restore(&backup),
                    2 | 3 => device.store = Store::open(device.dir.path().join("used")).unwrap(),
                    _ => _ = device.listen_to_all(&server),
                },
            }
        }
        for device in &mut devices {
            device.listen_to_all(&server);
            device.hand_over(&mut server);
        }
        for device in &mut devices {
            device.listen_to_all(&server);
            device.same_as(&server);
            assert_eq!(device.store.counts(None).unwrap(), server.store.counts(None).unwrap());
        }
        device_of(&server).same_as(&server);
    }
}
