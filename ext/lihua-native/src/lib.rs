//! Lihua's engine as the app sees it. Calls go in and results come out as
//! JSON; `src/native.ts` has their types.

mod calls;
mod command;
mod watch;

use std::{path::Path, sync::Mutex};

use lihua_core::Store;
use lihua_sync::{Engine, Event};
use nsh_core::prelude::*;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// The mail on this machine.
#[module]
pub struct Mail;

/// The mailbox that is open: the user's own, or the sample.
struct Open {
    store: Store,
    engine: Engine,
    _watch: watch::Watch,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);
static LISTENER: Mutex<Option<UnboundedSender<String>>> = Mutex::new(None);

/// Tells the app something, from whichever thread it happened on.
fn tell(event: &serde_json::Value) {
    if let Some(listener) = &*LISTENER.lock().unwrap() {
        let _ = listener.send(event.to_string());
    }
}

#[module]
impl Mail {
    /// Asks for or changes something, given as JSON: `{"do": "threads", …}`.
    /// Throws with a sentence the user can read when it cannot be done.
    pub fn call(request: String) -> Result<String, String> {
        calls::call(&request)
    }

    /// Like `call`, for what takes its time or waits for the network.
    pub async fn request(request: String) -> Result<String, String> {
        blocking(move || calls::request(&request)).await.map_err(|e| e.to_string())?
    }

    /// Calls the listener with JSON whenever something happens outside the
    /// app's own calls: mail comes in, an agent files it, a draft leaves.
    pub fn on(#[args(event)] listener: Callback<String>, cx: CallCx<'_>) -> Stop {
        let (sender, mut events) = unbounded_channel();
        *LISTENER.lock().unwrap() = Some(sender);
        cx.start(async move {
            while let Some(event) = events.recv().await {
                listener.post(event);
            }
        });
        Stop::new(|| *LISTENER.lock().unwrap() = None)
    }
}

/// Opens the mailbox in `dir` and starts keeping it in step with its servers.
fn open(dir: &Path) -> lihua_core::Result<()> {
    let mut open = OPEN.lock().unwrap();
    // The old one lets go of its files first.
    *open = None;
    let store = Store::open(dir)?;
    let engine = Engine::start(dir, |event| match event {
        // The watch sees every change to the store, whoever made it.
        Event::Changed => {}
        Event::Arrived { thread_id, message_id } => {
            tell(&serde_json::json!({ "type": "arrived", "threadId": thread_id, "messageId": message_id }));
        }
        Event::Progress { account_id, done, total } => {
            tell(&serde_json::json!({ "type": "progress", "accountId": account_id, "done": done, "total": total }));
        }
        Event::Sent { draft_id, thread_id } => {
            tell(&serde_json::json!({ "type": "sent", "draftId": draft_id, "threadId": thread_id }));
        }
        Event::NotSent { draft_id, error } => {
            tell(&serde_json::json!({ "type": "notSent", "draftId": draft_id, "error": error }));
        }
    })?;
    let watch = watch::Watch::start(dir, || tell(&serde_json::json!({ "type": "changed" })))?;
    *open = Some(Open { store, engine, _watch: watch });
    Ok(())
}

/// What the module gives TypeScript.
#[native_module("lihua-native")]
fn native(registry: &mut Registry) {
    registry.module::<Mail>();
}
