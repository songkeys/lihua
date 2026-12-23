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
    DraftState, Place, Role, Store, mime,
    store::{Actor, Change},
};
use lihua_sync::{Engine, Event, flush};
use support::{MEI, letter, send};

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

    let draft = send(&mut store, &account, "mei@pens.example", "Saturday", "Or Saturday?");
    engine.poke();
    until("it is sent", || store.draft(&draft).unwrap().state == DraftState::Sent);
    assert!(!dir.path().join("outbox").exists(), "there is no server to file it on");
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
