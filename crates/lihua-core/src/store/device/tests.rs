//! A server and its devices, with everything that may come between them.

use std::{
    fs,
    io::Write as _,
    path::PathBuf,
    slice,
    time::{Duration, SystemTime},
};

use serde::de::DeserializeOwned;
use serde_json::json;
use tempfile::TempDir;

use super::*;
use crate::{
    Counts, Draft, DraftKind, DraftState, Held, Kind as What, Look, Person, Place, Problem, ProblemKind, Role, Verb,
    mime,
    store::{
        Change, Filter, LARGEST_FILE, Letter, ListEntry, Outcome, Reading, Rows, Search, ThreadRef, View, Words, Write,
        moving::{TABLES as GO_ALONG, every_row},
    },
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

/// How many conversations a search finds.
fn found(store: &Store, text: &str) -> usize {
    store.search(&Actor::User, Search { text, limit: 9, ..Search::default() }).unwrap().threads.len()
}

fn server() -> Server {
    let mut server = computer();
    server.store.keep_feed().unwrap();
    server
}

/// The same with no devices to tell.
fn computer() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let post = json!({ "host": "mail.lihua.example", "port": 1, "security": "tls" });
    let service = json!({ "username": "hua", "imap": &post, "smtp": post, "keepsSent": false });
    let service = serde_json::from_value(service).unwrap();
    let account = store.add_account(ME, "Li Hua", "Letters", service).unwrap().id;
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
        let mail = mime::read(raw.as_bytes(), now(), Held::Whole).unwrap();
        self.store.arrive(&self.account, &Letter::new(role, &mail)).unwrap().thread_id
    }

    /// Takes the next letter whose time has come and sends it.
    fn send(&mut self) -> Option<Draft> {
        let draft = self.store.take_draft(&self.account, now() + 60_000).unwrap()?;
        let mail = self.store.compose(&draft.id).unwrap();
        self.store.draft_went_out(&draft.id, &mail.rfc_id).unwrap();
        self.store.file_draft(&draft.id, &mime::read(&mail.raw, now(), Held::Whole).unwrap()).unwrap();
        Some(draft)
    }

    /// Has it put back to how it was when `then` was made.
    fn restore(&mut self, then: &TempDir) {
        self.dir = tempfile::tempdir().unwrap();
        fs::copy(then.path().join("lihua.db"), self.dir.path().join("lihua.db")).unwrap();
        self.start_again();
    }

    fn start_again(&mut self) {
        self.store = Store::open(self.dir.path()).unwrap();
        self.store.keep_feed().unwrap();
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
        store
            .follow(&Link {
                server: "https://mail.lihua.example".into(),
                token: "lhd_x".into(),
                person: "per_hua".into(),
            })
            .unwrap();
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
    fn listen(&mut self, server: &Server, size: usize) -> (bool, Vec<Event>) {
        let mut after = self.store.cursor().unwrap();
        let page = match server.store.page(after.as_deref(), size).unwrap() {
            Some(page) => page,
            None => {
                self.store.start_over().unwrap();
                self.idle.start_over().unwrap();
                after = None;
                server.store.page(None, size).unwrap().unwrap()
            }
        };
        let page: Page = serde_json::from_str(&serde_json::to_string(&page).unwrap()).unwrap();
        self.idle.take(after.as_deref(), &page).unwrap();
        let news = self.store.take(after.as_deref(), &page).unwrap();
        // Without what the user did, it is what the server told.
        let tx = self.store.db.transaction().unwrap();
        take_back(&tx).unwrap();
        assert_same(&tx, &self.idle.db);
        (page.more, news)
    }

    fn listen_to_all(&mut self, server: &Server) -> Vec<Event> {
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
        let (answers, at) = server.store.carry(&queued, &[]).unwrap();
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
        signature: None,
        answer: None,
        remind_at: None,
    }
}

fn write(account: &str, body: &str) -> Command {
    Command::Write { over: None, write: letter(account, body), reason: None }
}

fn send(draft: &Draft) -> Command {
    Command::Send { draft: draft.version.clone(), at: None, reason: None }
}

fn problem() -> Problem {
    Problem { kind: ProblemKind::Refused, host: None, said: None, text: "no".into() }
}

#[test]
fn accounts_are_in_the_same_order_on_all_devices() {
    let mut server = server();
    let work = server.store.add_account("hua@work.example", "Li Hua", "Work", None).unwrap().id;
    let [mut laptop, mut phone] = [device_of(&server), device_of(&server)];
    let first = |store: &Store| store.accounts().unwrap().remove(0).id;
    laptop.order::<()>(Command::ArrangeAccounts { ids: vec![work.clone(), server.account.clone()] });
    assert_eq!([first(&laptop.store), first(&phone.store)], [&work, &server.account].map(String::clone));
    laptop.hand_over(&mut server);
    for device in [&mut laptop, &mut phone] {
        device.listen_to_all(&server);
        device.same_as(&server);
        assert_eq!(first(&device.store), work);
    }
}

#[test]
fn a_column_is_mirrored_or_known_to_stay_where_it_is() {
    let stays = [
        ("accounts", "sealed"),
        ("accounts", "read_until"),
        ("threads", "unsettled"),
        ("messages", "row"),
        ("messages", "rfc_id"),
        ("messages", "refs"),
        ("messages", "lacking"),
        ("attachments", "here"),
        ("drafts", "try_at"),
        ("drafts", "rfc_id"),
        ("drafts", "refs"),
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
    let sending: Draft = device.order(send(&draft));
    assert_eq!(sending.state, DraftState::Queued);
    // The time to take it back is over, but nobody has sent it yet.
    device.store.db.execute("UPDATE queue SET at = at - 60000", []).unwrap();
    device.order::<Draft>(Command::Unsend { draft: sending.version });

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
    server.store.order::<Draft>(&Actor::User, send(&draft)).unwrap();
    device.order::<()>(Command::Discard { draft: draft.version });
    assert!(device.store.drafts().unwrap().is_empty());
    assert!(matches!(&device.hand_over(&mut server)[..], [Answer::Refused(why)] if why.contains("has changed")));
    device.listen_to_all(&server);
    assert_eq!(device.store.drafts().unwrap()[0].state, DraftState::Queued);
    device.same_as(&server);
}

#[test]
fn a_signature_brings_its_pictures_along() {
    let mut server = server();
    let mut device = device_of(&server);
    let path = device.dir.path().join("logo.png");
    fs::write(&path, "logo").unwrap();
    let logo = device.store.attach(&path).unwrap();
    device.store.sign_with(None, &format!("Hua\n\n![logo.png]({})", logo.id), false, vec![logo]).unwrap();
    let draft: Draft = device.order(write(&server.account, "Tea?"));
    assert!(matches!(&device.hand_over(&mut server)[..], [Answer::Done(_), Answer::Done(_)]));

    let sent = mime::read(&server.store.compose(&draft.id).unwrap().raw, now(), Held::Whole).unwrap();
    assert_eq!(sent.files.iter().map(|file| &*file.data).collect::<Vec<_>>(), [b"logo"]);
    device.listen_to_all(&server);
    let here = device.idle.signatures().unwrap().remove(0);
    assert_eq!(fs::read(device.idle.file(&here.files[0].id).unwrap()).unwrap(), b"logo");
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
    let draft: Draft = device.order(Command::Write { over: None, write, reason: None });
    device.order::<Draft>(send(&draft));

    let answers = device.hand_over(&mut server);
    assert_eq!(answers[1..], [Answer::Needs(vec![file.id.clone()])]);
    assert_eq!(device.store.queued().unwrap().len(), 2);
    assert!(server.store.drafts().unwrap().is_empty());

    let kept = bring(&server.store, &file.id, "menu.txt", "tea, cake");
    let handed_over = device.store.queued().unwrap();
    device.hand_over(&mut server);
    assert_eq!(server.send().unwrap().files, [file]);
    // It is not asked for again when the answer was lost and the letter is gone.
    fs::remove_file(kept).unwrap();
    assert!(matches!(server.store.carry(&handed_over, &[]).unwrap().0[..], [Answer::Done(_), Answer::Done(_)]));
}

#[test]
fn a_file_stays_until_the_server_has_no_more_use_for_it() {
    let mut server = server();
    let mut device = device_of(&server);
    let path = device.dir.path().join("menu.txt");
    fs::write(&path, "tea, cake").unwrap();
    let file = device.store.attach(&path).unwrap();
    let write = Write { files: vec![file.clone()], ..letter(&server.account, "The menu") };
    let draft: Draft = device.order(Command::Write { over: None, write, reason: None });
    device.order::<()>(Command::Discard { draft: draft.version });

    // No draft here has it any more, but the server hears of one that had.
    let kept = device.store.file(&file.id).unwrap();
    let hours_ago = SystemTime::now() - Duration::from_secs(7200);
    fs::set_times(kept.parent().unwrap(), fs::FileTimes::new().set_modified(hours_ago)).unwrap();
    device.store.tidy(None).unwrap();
    assert!(kept.exists());
    bring(&server.store, &file.id, "menu.txt", "tea, cake");
    device.hand_over(&mut server);
    device.listen_to_all(&server);
    device.store.tidy(None).unwrap();
    assert!(!kept.exists());

    let film = device.dir.path().join("film.mov");
    fs::File::create(&film).unwrap().set_len(LARGEST_FILE + 1).unwrap();
    assert!(device.store.attach(&film).unwrap_err().to_string().contains("50 MB"));
}

/// A file comes from another machine.
fn bring(store: &Store, id: &str, name: &str, content: &str) -> PathBuf {
    let mut file = store.blank_file().unwrap();
    file.write_all(content.as_bytes()).unwrap();
    store.keep_file(id, name, file.into_temp_path()).unwrap()
}

#[test]
fn words_and_files_come_when_they_are_asked_for() {
    let mut server = server();
    server.receive("mei@pens.example", None, Role::Inbox);
    server.receive("tom@pens.example", None, Role::Inbox);
    let header = "From: <rex@pitch.example>\r\nMessage-ID: <deck@test>\r\n";
    let whole = format!("{header}Content-Type: text/csv; name=plan.csv\r\n\r\na,b\r\n");
    let listed = mime::read(header.as_bytes(), now(), Held::Nothing).unwrap();
    let deck = server.store.arrive(&server.account, &Letter::new(Role::Inbox, &listed)).unwrap().message_id;
    server.store.db.execute("UPDATE messages SET date = row", []).unwrap();
    let mut device = device_of(&server);
    // The server reads it only now, and the device has not heard of its file yet.
    let whole = mime::read(whole.as_bytes(), now(), Held::Whole);
    server.store.fill(&[(deck.clone(), whole)], false).unwrap();

    let without = |device: &Device, limit| device.store.without_words(&server.account, limit).unwrap();
    let newest = without(&device, 2);
    assert_eq!(newest[0], deck);
    let silent = |device: &Device| device.store.arrived_after(&Actor::User, 0, "-hello").unwrap();
    assert!(silent(&device).is_empty(), "nobody knows yet what they say");
    let said = |id: &String| (id.clone(), server.store.words(id).unwrap().unwrap());
    let files = server.store.tell_files(&newest.iter().collect::<Vec<_>>()).unwrap();
    let words = newest.iter().map(said).collect();
    for store in [&mut device.store, &mut device.idle] {
        store.keep_words(&words, &files).unwrap();
    }
    assert_eq!(device.store.message(&newest[1]).unwrap().text, "Hello 2");
    let found = |device: &Device, words| found(&device.store, words);
    assert_eq!((found(&device, "hello"), found(&device, "plan"), without(&device, 9).len()), (1, 1, 1));
    assert_eq!(silent(&device), slice::from_ref(&deck));
    // Somebody has fetched more of it already.
    let less = Words { held: Held::Beginning, text: "Hel".into(), history: String::new(), html: None };
    device.store.keep_words(&[(newest[1].clone(), less)].into(), &[]).unwrap();
    assert_eq!(device.store.message(&newest[1]).unwrap().text, "Hello 2");

    let plan = device.store.message(&deck).unwrap().attachments.remove(0);
    assert_eq!((&*plan.name, plan.path), ("plan.csv", None));
    assert_eq!(fs::read_to_string(bring(&device.store, &plan.id, "", "a,b")).unwrap(), "a,b");
    assert_eq!(device.store.file(&plan.id).unwrap(), device.store.place(&deck, 0, "plan.csv"));
    // A server has no say in where on this machine a file goes.
    server.store.db.execute("UPDATE attachments SET name = '../../../plan.csv'", []).unwrap();
    device.listen_to_all(&server);
    assert_eq!(device.store.attachment(&plan.id).unwrap().name, "plan.csv");
    let kept = bring(&device.store, "fil_x", "../../.profile", "");
    assert_eq!(kept, device.store.dir().join("drafts/fil_x/-..-.profile"));
}

#[test]
fn a_long_queue_goes_out_bit_by_bit() {
    let mut server = server();
    let mut device = device_of(&server);
    let long = "tea ".repeat(REQUEST as usize / 8);
    (0..5).for_each(|_| _ = device.order::<Draft>(write(&server.account, &long)));
    assert_eq!([(); 4].map(|()| device.hand_over(&mut server).len()), [2, 2, 1, 0]);
    device.listen_to_all(&server);
    device.same_as(&server);
}

#[test]
fn what_was_told_too_late_changes_nothing() {
    let mut server = server();
    let mut device = device_of(&server);
    // The app and a command ask at the same time, and one hears more.
    let after = device.store.cursor().unwrap();
    let thread = server.receive("mei@pens.example", None, Role::Archive);
    let page = server.store.page(after.as_deref(), 100).unwrap().unwrap();
    server.store.order::<Outcome>(&Actor::User, act(Change::Pin, &thread)).unwrap();
    device.listen_to_all(&server);
    assert_eq!(device.store.take(after.as_deref(), &page).unwrap(), []);
    device.same_as(&server);
}

#[test]
fn a_device_knows_how_much_deleted_mail_only_the_mail_service_has() {
    let mut server = server();
    let trash = ListEntry { name: "Trash".into(), role: Role::Trash, folder: None };
    server.store.set_mailboxes(&server.account, &[trash], false).unwrap();
    server.store.db.execute("UPDATE mailboxes SET older = 7, uid_next = 9", []).unwrap();
    server.store.synced(&server.account, None).unwrap();
    let mut device = device_of(&server);
    let older = |device: &Device| device.store.accounts().unwrap()[0].older_trash;
    assert_eq!(older(&device), 7);
    device.same_as(&server);

    // Emptied, none of that is there any more, before the server has heard of it and afterwards.
    let all = Command::Empty { place: Place::Trash, account: None, threads: vec![] };
    device.store.order::<()>(&Actor::User, all).unwrap();
    assert_eq!(older(&device), 0);
    device.hand_over(&mut server);
    device.listen_to_all(&server);
    assert_eq!(older(&device), 0);
    device.same_as(&server);
}

#[test]
fn an_agent_is_known_from_its_first_order() {
    let mut server = server();
    let order =
        Order { id: crate::ids::fresh("cmd"), agent: Some("codex".into()), age: 0, command: json!({ "do": "meet" }) };
    assert!(matches!(server.store.carry(&[order], &[]).unwrap().0[..], [Answer::Done(_)]));
    assert!(server.store.met("codex").unwrap().is_some());
}

#[test]
fn what_an_agent_reads_on_a_device_the_server_hears_later() {
    let mut server = server();
    let thread = server.receive("mei@pens.example", None, Role::Inbox);
    let mut device = device_of(&server);
    let read = vec![Reading::Open(thread.clone()), Reading::Search("tea".into())];
    device.store.note_readings(&Actor::Agent("codex".into()), read).unwrap();
    let log = |store: &Store| store.agents_at_work(9).unwrap().into_iter().map(|it| it.verb).collect::<Vec<_>>();
    assert_eq!(log(&device.store), [Verb::Search, Verb::Open]);
    assert_eq!(device.store.following().unwrap().unwrap().waiting, 0, "the user does not wait for that");
    device.hand_over(&mut server);
    device.listen_to_all(&server);
    device.same_as(&server);
    assert_eq!(log(&server.store), [Verb::Search, Verb::Open]);

    // After a month it is forgotten, and what was changed is not.
    server.store.order::<Outcome>(&Actor::User, act(Change::Done, &thread)).unwrap();
    server.store.db.execute("UPDATE activity SET at = at - ?", [31 * DAY]).unwrap();
    server.store.tidy(None).unwrap();
    assert_eq!(log(&server.store), []);
    assert_eq!(server.store.activity(&Actor::User, false, 9).unwrap().len(), 1);
    device.listen_to_all(&server);
    device.same_as(&server);
}

#[test]
fn what_a_server_has_done_it_is_not_asked_for_again_because_it_started_anew() {
    let mut server = server();
    let mut device = device_of(&server);
    let _: [Draft; 2] = ["Tea?", "The menu"].map(|body| device.order(write(&server.account, body)));
    device.hand_over(&mut server);
    server.start_again();
    // Not all of what that changed is here yet. The server does not remember
    // for ever what it answered, and would do some things a second time.
    assert!(device.listen(&server, 1).0);
    assert_eq!(device.store.queued().unwrap(), []);
    device.listen_to_all(&server);
    device.same_as(&server);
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
    device.order::<Draft>(Command::Write { over: Some(tea.version), write: change, reason: None });
    server.store.carry(&device.store.queued().unwrap(), &[]).unwrap();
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
    server.store.db.execute("UPDATE accounts SET notify = 'people'", []).unwrap();
    let known = server.receive("mei@pens.example", None, Role::Inbox);
    server.store.order::<Value>(&Actor::User, Command::Welcome { address: "mei@pens.example".into() }).unwrap();
    let mut device = device_of(&server);

    let stranger = server.receive("rex@pitch.example", None, Role::Inbox);
    let heard = device.listen_to_all(&server);
    assert!(matches!(&heard[..], [Event::Arrived { thread_id, .. }] if *thread_id == stranger), "a stranger knocks");
    server.receive("rex@pitch.example", None, Role::Inbox);
    assert_eq!(device.listen_to_all(&server), [], "but only once");
    server.receive("mei@pens.example", Some(1), Role::Inbox);
    let Event::Arrived { thread_id, message_id } = device.listen_to_all(&server).remove(0) else { panic!() };
    assert_eq!((&thread_id, &*device.store.message(&message_id).unwrap().subject), (&known, "Letter 4"));

    // Even when the conversation is on the next page.
    server.receive("mei@pens.example", None, Role::Inbox);
    server.store.db.execute("UPDATE threads SET pinned = 1 WHERE subject = 'Letter 5'", []).unwrap();
    while !matches!(device.listen(&server, 1).1[..], [Event::Arrived { .. }]) {}
    assert_eq!(device.listen_to_all(&server), []);

    server.store.order::<Value>(&Actor::User, act(Change::Later { until: Some(now() + DAY) }, &known)).unwrap();
    assert_eq!(device.listen_to_all(&server), []);
    server.store.wake(now() + DAY).unwrap();
    assert_eq!(device.listen_to_all(&server), [Event::Due { thread_id: known }]);

    let [sent, stuck] = ["Sent", "Stuck"].map(|body| {
        let draft: Draft = device.order(write(&server.account, body));
        device.order::<Draft>(send(&draft)).id
    });
    device.hand_over(&mut server);
    assert_eq!(server.send().unwrap().id, sent);
    server.store.take_draft(&server.account, now() + 60_000).unwrap();
    server.store.draft_failed(&stuck, &problem()).unwrap();
    let news = device.listen_to_all(&server);
    assert!(news.iter().any(|news| matches!(news, Event::Sent { draft_id, .. } if *draft_id == sent)), "{news:?}");
    assert!(news.contains(&Event::NotSent { draft_id: stuck, error: problem() }), "{news:?}");
    assert_eq!(news.len(), 2);

    server.store.note_refused(&server.account, "Bills", &problem()).unwrap();
    let refused = Event::FolderRefused { folder: "Bills".into(), error: problem() };
    assert_eq!(device.listen_to_all(&server), [refused]);
    server.store.order::<Value>(&Actor::User, act(Change::Done, &stranger)).unwrap();
    assert_eq!(device.listen_to_all(&server), [], "once");
}

#[test]
fn a_computer_moves_to_a_server_with_all_it_has() {
    let mut computer = computer();
    let account = computer.account.clone();
    let mut dice = Dice(7919);
    (0..80).for_each(|_| happen(&mut dice, &mut computer));
    let own = |name: &str, role| ListEntry { name: name.into(), role, folder: None };
    let mailboxes = [own("INBOX", Role::Inbox), own("Drafts", Role::Drafts), listed("Bills")];
    let mailboxes = computer.store.set_mailboxes(&account, &mailboxes, false).unwrap();
    let [inbox, drafts] =
        [Role::Inbox, Role::Drafts].map(|role| mailboxes.iter().find(|it| it.role == role).unwrap().id);
    let map = format!(
        "From: <mei@pens.example>\r\nTo: {ME}\r\nSubject: Map\r\nMessage-ID: <map@test>\r\n\
         Content-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\n\r\nTurn left.\r\n\
         --b\r\nContent-Disposition: attachment; filename=\"map.pdf\"\r\n\r\nx\r\n--b--\r\n"
    );
    let map = mime::read(map.as_bytes(), now(), Held::Whole).unwrap();
    let map = Letter { at: Some((inbox, 7)), ..Letter::new(Role::Inbox, &map) };
    let map = computer.store.arrive(&account, &map).unwrap();
    computer.store.number(&account, &[("AQMkADAw", 7000)]).unwrap();
    computer.store.sign_with(None, "Hua", false, vec![]).unwrap();
    let draft: Draft = computer.store.order(&Actor::User, write(&account, "Shall we?")).unwrap();
    let (copy, _) = computer.store.copy(&draft).unwrap();
    computer.store.copy_is_at(&copy, (drafts, 3)).unwrap();
    let mut order = |command| computer.store.order::<Value>(&Actor::User, command).unwrap();
    order(act(Change::Done, &map.thread_id));
    order(Command::SetSettings { change: serde_json::from_value(json!({ "undoSendSeconds": 20 })).unwrap() });

    let everything = |store: &Store| {
        GO_ALONG.map(|table| {
            let sql = every_row(&store.db, table).unwrap();
            let mut rows = all(&store.db, &sql, [0], |r| r.get::<_, String>(0)).unwrap();
            rows.sort();
            assert!(!rows.is_empty(), "nothing in {table}");
            (table, rows)
        })
    };
    let had = everything(&computer.store);
    let leave = || Store::open(computer.dir.path()).unwrap().moving().unwrap();
    // When the line breaks on the way, nothing has changed.
    let mut moving = leave();
    moving.part().unwrap().unwrap();
    drop(moving);

    let dir = tempfile::tempdir().unwrap();
    let mut server = Store::open(dir.path()).unwrap();
    server.keep_feed().unwrap();
    server.add_account(ME, "", "", None).unwrap();
    let mut moving = leave();
    while let Some(rows) = moving.part().unwrap() {
        let rows = serde_json::from_str(&serde_json::to_string(&rows).unwrap()).unwrap();
        // The answer to the first may be lost.
        (0..2).for_each(|_| server.take_rows(&rows).unwrap());
    }
    assert_eq!((everything(&server), moving.share()), (had, 1.0));
    assert_eq!(server.without_words(&account, 9).unwrap(), [&*map.message_id]);
    assert_eq!(found(&server, "map.pdf"), 1);
    for (table, row) in [("link", json!(["x"])), ("agents", json!(["codex"])), ("drafts", json!(["../../key"]))] {
        assert!(
            server.take_rows(&Rows { table: table.into(), rows: vec![serde_json::from_value(row).unwrap()] }).is_err()
        );
    }

    let mut copy = moving
        .arrived(&Link { server: "https://mail.lihua.example".into(), token: "lhd_x".into(), person: "per_hua".into() })
        .unwrap();
    let mut after = None;
    loop {
        let page = server.page(after.as_deref(), 100).unwrap().unwrap();
        assert_eq!(copy.take(after.as_deref(), &page).unwrap(), []);
        if !page.more {
            break;
        }
        after = Some(page.next);
    }
    assert_same(&copy.db, &server.db);
    assert_eq!(copy.message(&map.message_id).unwrap().held, Held::Whole);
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
    let views = [View::Inbox, View::Inbox, View::Later, View::Done, View::Screener, View::Trash];
    let view = dice.pick(&views)?.clone();
    let threads = store.threads(&Filter { view, limit: 20, ..Filter::default() }).unwrap();
    let drafts = store.drafts().unwrap();
    let draft = dice.pick(&drafts).cloned();
    let folder = |dice: &mut Dice| (*dice.pick(&["Bills", "Notes", "Notes/Old", "Taxes"]).unwrap()).to_owned();
    Some(match dice.roll(20) {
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
                Change::File { folder: "Bills".into(), new: false },
                Change::File { folder: "Notes".into(), new: true },
                Change::Unfile { folder: "Notes".into() },
                Change::Mute,
                Change::Note { text: format!("note {}", dice.roll(9)) },
            ];
            let some = threads.iter().skip(dice.roll(threads.len().max(1))).take(1 + dice.roll(3));
            let threads = some.map(|t| ThreadRef { id: t.id.clone(), seen: Some(t.count) }).collect();
            Command::Act { change: dice.pick(&changes).cloned()?, threads, reason: None }
        }
        7 => Command::Undo { id: store.last_batch(&Actor::User).unwrap()? },
        8 | 9 => {
            let all = [&PEOPLE[..], &["@pens.example"]].concat();
            let address = (*dice.pick(&all)?).into();
            if dice.one_in(2) { Command::Welcome { address } } else { Command::Block { address } }
        }
        10 => {
            let kind = *dice.pick(&[What::Person, What::Notice, What::Newsletter])?;
            Command::Sort { address: (*dice.pick(&PEOPLE)?).into(), kind }
        }
        11 | 12 => Command::Write {
            over: draft.filter(|_| dice.one_in(2)).map(|draft| draft.version),
            write: letter(account, &format!("draft {}", dice.roll(1000))),
            reason: None,
        },
        13 => send(&draft?),
        14 if dice.one_in(2) => Command::Unsend { draft: draft?.version },
        14 => Command::Discard { draft: draft?.version },
        15 if dice.one_in(2) => {
            let change = json!({ "undoSendSeconds": dice.roll(30), "screener": !dice.one_in(4) });
            Command::SetSettings { change: change.as_object()?.clone() }
        }
        16 => Command::MakeFolder { account: account.to_owned(), name: folder(dice) },
        17 if dice.one_in(3) => Command::DropFolder { account: account.to_owned(), folder: folder(dice) },
        17 => Command::RenameFolder { account: account.to_owned(), folder: folder(dice), name: folder(dice) },
        18 if dice.one_in(3) => Command::Deprioritize { address: (*dice.pick(&PEOPLE)?).into() },
        18 => Command::Prioritize { address: (*dice.pick(&PEOPLE)?).into() },
        19 => {
            let threads = store.thrown(Place::Trash, None).unwrap();
            Command::Empty { place: Place::Trash, account: None, threads }
        }
        _ => match (store.signatures().unwrap().first().map(|signature| signature.id.clone()), dice.roll(4)) {
            (Some(id), 0) => Command::DropSignature { id },
            (Some(id), 1) => {
                let change = json!({ "signature": if dice.one_in(2) { id } else { String::new() } });
                Command::UpdateAccount { id: account.to_owned(), change: change.as_object()?.clone() }
            }
            (id, _) => {
                let (id, body) = (id.filter(|_| dice.one_in(2)), format!("Hua {}", dice.roll(9)));
                Command::WriteSignature { id, body, html: false, files: vec![] }
            }
        },
    })
}

/// The mail service hears what the user did to their folders, one thing after
/// the other, and says each time which it has. Before that, it may have others.
fn tell_folders(dice: &mut Dice, Server { store, account, .. }: &mut Server) {
    let labels = store.account(account).unwrap().labels;
    let names = |store: &Store| -> Vec<_> {
        store.mailboxes(account).unwrap().into_iter().map(|mailbox| mailbox.name).collect()
    };
    let tell = |store: &mut Store, names: Vec<String>| {
        let listed: Vec<_> = names.into_iter().map(listed).collect();
        store.set_mailboxes(account, &listed, labels).unwrap();
    };
    if dice.one_in(3) {
        let others = ["Bills", "Notes", "Taxes"].into_iter().filter(|_| !dice.one_in(4));
        tell(store, others.map(String::from).collect());
    }
    while let Some(change) = store.folder_changes(account).unwrap().first() {
        let mut names = names(store);
        match (&change.name, &change.folder) {
            (_, Some(folder)) if names.contains(folder) => store.folder_refused(change).unwrap(),
            (Some(name), Some(_)) if !names.contains(name) => store.folder_refused(change).unwrap(),
            (None, folder) => names.extend(folder.clone()),
            (Some(name), None) => names.retain(|other| other != name),
            (Some(name), Some(folder)) => names.iter_mut().for_each(|other| {
                if other == name || other.starts_with(&format!("{name}/")) {
                    other.replace_range(..name.len(), folder);
                }
            }),
        }
        tell(store, names);
    }
}

fn listed(name: impl Into<String>) -> ListEntry {
    let name = name.into();
    ListEntry { folder: Some(name.clone()), role: Role::Other, name }
}

/// What goes on at the server without the user: mail, an agent, letters leaving.
fn happen(dice: &mut Dice, server: &mut Server) {
    match dice.roll(9) {
        0..=3 => {
            let answers = (server.letters > 0 && dice.one_in(2)).then(|| 1 + dice.roll(server.letters as usize) as u32);
            let role = *dice.pick(&[Role::Inbox, Role::Inbox, Role::Inbox, Role::Archive, Role::Sent]).unwrap();
            let from = if role == Role::Sent { ME } else { dice.pick(&PEOPLE).unwrap() };
            server.receive(from, answers, role);
        }
        4 => {
            let agent = Actor::Agent("codex".into());
            server.store.order::<()>(&agent, Command::Meet).unwrap();
            let over = server.store.drafts().unwrap().into_iter().find(|draft| draft.agent.is_some());
            let write = letter(&server.account, &format!("by an agent {}", dice.roll(1000)));
            let write = Command::Write { over: over.map(|draft| draft.version), write, reason: None };
            if let Ok(draft) = server.store.order(&agent, write) {
                let _ = server.store.order::<Draft>(&agent, send(&draft));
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
        7 => tell_folders(dice, server),
        _ => _ = server.store.wake(now() + 2 * DAY).unwrap(),
    }
}

/// Each of these once found something that was wrong.
#[test]
fn whatever_happens_everyone_ends_up_with_the_same_mail() {
    live_through([1, 7, 26, 74, 398, 1001, 1042, 2004, 3013]);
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
        let folders = ["Bills", "Notes"].map(listed);
        server.store.set_mailboxes(&account, &folders, seed % 2 == 0).unwrap();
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
                    // An agent reads what lies on top.
                    let top = device.store.threads(&Filter { limit: 1, ..Filter::default() }).unwrap();
                    let top = top.into_iter().map(|thread| Reading::Open(thread.id)).collect();
                    let _ = device.store.note_readings(&Actor::Agent("codex".into()), top);
                }
                // The line breaks before the answer has come.
                6 if dice.one_in(3) => _ = server.store.carry(&device.store.queued().unwrap(), &[]).unwrap(),
                6 => _ = device.hand_over(&mut server),
                7 => _ = device.listen(&server, 1 + dice.roll(20)),
                _ => match dice.roll(9) {
                    0 => backup = server.back_up(),
                    1 => server.restore(&backup),
                    2 => server.start_again(),
                    3 => device.store = Store::open(device.dir.path().join("used")).unwrap(),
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
            let counts = |store: &Store| Counts { look: Look::default(), ..store.counts(None).unwrap() };
            assert_eq!(counts(&device.store), counts(&server.store));
        }
        device_of(&server).same_as(&server);
    }
}
