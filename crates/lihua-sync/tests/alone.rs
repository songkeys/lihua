//! A mailbox without a server, like the sample: what an engine does for it
//! stays on this machine.

mod support;

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread::sleep,
    time::{Duration, Instant},
};

use lihua_core::{
    DraftState, Level, Message, Place, Role, Server, Settings, Store, Verb, mime,
    store::{Actor, Change},
};
use lihua_sync::{Engine, Event, Unsubscribed, flush, unsubscribe};
use support::{MEI, letter, plain, send};

/// A mailbox with one letter in it: the store, the account and the conversation.
fn mailbox(dir: &Path) -> (Store, String, String) {
    let mut store = Store::open(dir).unwrap();
    let account = store.add_account("hua@lihua.example", "Li Hua", "Letters", None).unwrap().id;
    let mail = mime::read(letter("1@pens.example", MEI, "Friday", "Hello").as_bytes(), lihua_core::now(), false);
    let thread = store.arrive(&account, Role::Inbox, None, false, true, &mail.unwrap()).unwrap().thread_id;
    (store, account, thread)
}

fn later(store: &mut Store, thread: &str) {
    let soon = lihua_core::now() + 300;
    store.act(&Actor::User, &Change::Later(Some(soon)), &[thread.parse().unwrap()], None).unwrap();
    assert_eq!(store.thread(thread).unwrap().place, Place::Later);
}

fn until(what: &str, mut is: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is() {
        assert!(start.elapsed() < Duration::from_secs(8), "still waiting for: {what}");
        sleep(Duration::from_millis(30));
    }
}

/// An engine, and how often it has said something.
fn engine(dir: &Path) -> (Engine, Arc<AtomicUsize>) {
    let said = Arc::new(AtomicUsize::new(0));
    let count = said.clone();
    let on_event = move |_: Event| {
        count.fetch_add(1, Ordering::Relaxed);
    };
    (Engine::start(dir, on_event).unwrap(), said)
}

#[test]
fn letters_come_back_and_go_out_without_a_server() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, account, thread) = mailbox(dir.path());
    let (engine, _) = engine(dir.path());
    later(&mut store, &thread);
    engine.poke();
    until("it is back in the inbox", || store.thread(&thread).unwrap().place == Place::Inbox);

    let draft = send(&mut store, &account, "mei@pens.example", "Saturday", "Or Saturday?", vec![]);
    engine.poke();
    until("it is sent", || store.draft(&draft).unwrap().state == DraftState::Sent);
    assert!(!dir.path().join("outbox").exists(), "there is no server to file it on");
}

#[test]
fn a_letter_that_could_be_taken_back_leaves_before_the_engine_stops() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, account, _) = mailbox(dir.path());
    let mut send = |subject, at| {
        let draft = send(&mut store, &account, "mei@pens.example", subject, "Or Saturday?", vec![]);
        store.unsend_draft(&Actor::User, &draft).unwrap();
        store.set_settings(&Settings { undo_send_seconds: 10, ..store.settings().unwrap() }).unwrap();
        store.send_draft(&Actor::User, &draft, None, at, None).unwrap();
        draft
    };
    let now = send("Saturday", None);
    let tomorrow = send("Sunday", Some(lihua_core::now() + 86_400_000));
    drop(engine(dir.path()));
    assert_eq!(store.draft(&now).unwrap().state, DraftState::Sent);
    assert_eq!(store.draft(&tomorrow).unwrap().state, DraftState::Queued);
}

#[test]
#[cfg(unix)]
fn a_letter_that_went_out_is_sent_even_if_it_cannot_be_filed() {
    use lihua_core::DraftFile;
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = tempfile::tempdir().unwrap();
    let (mut store, account, _) = mailbox(dir.path());
    let (plan, files) = (dir.path().join("plan.txt"), dir.path().join("files"));
    fs::write(&plan, "Tea at three").unwrap();
    let attached = DraftFile { name: "plan.txt".into(), path: plan.display().to_string(), size: 0 };
    let draft = send(&mut store, &account, "mei@pens.example", "Saturday", "Or Saturday?", vec![attached]);

    // There is no room for the files of the message it becomes.
    fs::set_permissions(&files, fs::Permissions::from_mode(0o500)).unwrap();
    flush(dir.path()).unwrap();
    let sent = store.draft(&draft).unwrap();
    assert_eq!((sent.state, sent.error, sent.thread_id), (DraftState::Sent, None, None));
    fs::set_permissions(&files, fs::Permissions::from_mode(0o700)).unwrap();
    flush(dir.path()).unwrap();
    flush(dir.path()).unwrap();
    let sent = store.draft(&draft).unwrap();
    let messages = store.messages(&sent.thread_id.unwrap()).unwrap();
    assert_eq!((sent.state, messages.len(), messages[0].attachments.len()), (DraftState::Sent, 1, 1));
    assert!(!store.files_of(&draft).exists());
}

#[test]
fn one_engine_at_a_time_looks_after_a_store() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _, thread) = mailbox(dir.path());
    let (first, said_first) = engine(dir.path());
    until("the first has the store", || !flush(dir.path()).unwrap());
    let (_second, said_second) = engine(dir.path());
    later(&mut store, &thread);
    until("it is back in the inbox", || store.thread(&thread).unwrap().place == Place::Inbox);
    until("the first says so", || said_first.load(Ordering::Relaxed) > 0);
    assert_eq!(said_second.load(Ordering::Relaxed), 0);

    drop(first);
    later(&mut store, &thread);
    until("it is back again", || store.thread(&thread).unwrap().place == Place::Inbox);
    until("the second says so", || said_second.load(Ordering::Relaxed) > 0);
}

#[test]
fn only_a_real_mailbox_asks_to_be_taken_off_a_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let page = "https://news.example/out";
    let way = format!("List-Unsubscribe: <{page}>\r\nSubject:");
    let news = letter("1@news.example", "News <news@news.example>", "This week", "Hello").replace("Subject:", &way);
    let news = mime::read(news.as_bytes(), lihua_core::now(), false).unwrap();
    let mut newsletter = |name: &str, server: Option<Server>| -> Message {
        let account = store.add_account(name, "Li Hua", name, server).unwrap().id;
        let arrived = store.arrive(&account, Role::Inbox, None, false, true, &news).unwrap();
        store.message(&arrived.message_id).unwrap()
    };
    let nowhere = plain("127.0.0.1:1".parse().unwrap());
    let server = Server { username: "hua".into(), imap: nowhere.clone(), smtp: nowhere, keeps_sent: false };
    let (sample, real) = (newsletter("sample@lihua.example", None), newsletter("hua@lihua.example", Some(server)));

    let mut leave = |actor: &Actor, message| unsubscribe(&mut store, actor, message, Some("too many"));
    assert_eq!(leave(&Actor::User, &sample).unwrap(), Unsubscribed::Done);
    assert_eq!(leave(&Actor::User, &real).unwrap(), Unsubscribed::Page(page.into()));
    let log = store.activity(false, 5).unwrap();
    assert!(log.len() == 2 && log.iter().all(|it| it.verb == Verb::Unsubscribe), "{log:?}");
    assert_eq!(log[0].reason.as_deref(), Some("too many"));

    let mut account = store.account(&real.account_id).unwrap();
    account.agent_level = Level::Read;
    store.update_account(&account).unwrap();
    assert!(unsubscribe(&mut store, &Actor::Agent("codex".into()), &real, None).is_err());
}
