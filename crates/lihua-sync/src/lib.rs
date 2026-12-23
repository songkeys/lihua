//! Keeps the store and the mail servers in step, and sends what is due.
//!
//! One process does this for a store at a time: the app while it runs, or the
//! command line for as long as its command takes.

use std::{
    path::PathBuf,
    sync::mpsc::{RecvTimeoutError, Sender, channel},
    thread::JoinHandle,
    time::Duration,
};

use lihua_core::{Result, Store};

/// What the engine tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The store changed.
    Changed,
    /// Mail came that the user should hear about.
    Arrived {
        thread_id: String,
        message_id: String,
    },
    /// How far the first sync of an account is.
    Progress {
        account_id: String,
        done: u32,
        total: u32,
    },
    Sent {
        draft_id: String,
        thread_id: String,
    },
    /// A draft did not go out, or nobody can say whether it did.
    NotSent {
        draft_id: String,
        error: String,
    },
}

enum Call {
    Poke,
    Refresh,
    Stop,
}

/// Runs on a thread of its own until it is dropped.
pub struct Engine {
    calls: Sender<Call>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(dir: impl Into<PathBuf>, on_event: impl Fn(Event) + Send + Sync + 'static) -> Result<Engine> {
        let mut store = Store::open(dir)?;
        let (calls, received) = channel();
        let thread = std::thread::spawn(move || {
            loop {
                if let Err(error) = work(&mut store, &on_event) {
                    eprintln!("lihua-sync: {error}");
                }
                match received.recv_timeout(Duration::from_secs(1)) {
                    Ok(Call::Poke | Call::Refresh) | Err(RecvTimeoutError::Timeout) => {}
                    Ok(Call::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Ok(Engine { calls, thread: Some(thread) })
    }

    /// Call it after changing the store: it may have given the engine work.
    pub fn poke(&self) {
        let _ = self.calls.send(Call::Poke);
    }

    /// Looks for new mail now.
    pub fn refresh(&self) {
        let _ = self.calls.send(Call::Refresh);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.calls.send(Call::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn work(store: &mut Store, on_event: &impl Fn(Event)) -> Result<()> {
    let now = lihua_core::now();
    if !store.wake(now)?.is_empty() {
        on_event(Event::Changed);
    }
    for draft in store.due_drafts(now)? {
        if store.account(&draft.account_id)?.server.is_none() && store.take_draft(&draft.id)? {
            // An account without a server is part of the sample mailbox: its
            // mail goes no further than this machine.
            let outgoing = store.compose(&draft.id)?;
            let arrived = store.draft_sent(&draft.id, &outgoing.raw)?;
            on_event(Event::Sent { draft_id: draft.id, thread_id: arrived.thread_id });
            on_event(Event::Changed);
        }
    }
    Ok(())
}
