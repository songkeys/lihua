//! Lihua's engine as the app sees it. Calls go in and results come out as
//! JSON; `src/native.ts` has their types.

mod apps;
#[cfg(any(target_os = "ios", target_os = "android"))]
mod away;
#[cfg(any(target_os = "ios", target_os = "android"))]
mod bell;
mod calls;
mod command;
#[cfg(target_os = "android")]
mod java;
#[cfg(target_os = "macos")]
mod live_text;
mod notices;
mod print;
mod viewer;
#[cfg(any(target_os = "ios", target_os = "android"))]
mod visits;
mod watch;

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use lihua_core::{Event, Store};
use lihua_sync::{Engine, Machine};
use nsh_core::prelude::*;
use serde_json::json;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// The mail on this machine.
#[module]
pub struct Mail;

/// The mailbox that is open: the user's own, or the sample.
struct Open {
    store: Store,
    /// The same once more, for the app to go on while something is looked for.
    searched: Arc<Mutex<Option<Store>>>,
    /// What keeps it in step with its servers.
    engine: Option<Engine>,
    _watch: watch::Watch,
}

impl Open {
    /// Has it kept in step from now on. On a phone that is for as long as somebody looks: iOS may start all of the app
    /// where nobody sees it, only for `visits` to do its work.
    fn go_on(&mut self) -> lihua_core::Result<()> {
        #[cfg(any(target_os = "ios", target_os = "android"))]
        {
            if away::is_away() {
                return Ok(());
            }
            notices::stop(&self.store);
        }
        if self.engine.is_none() {
            self.engine = Some(keep(self.store.dir())?);
            #[cfg(any(target_os = "ios", target_os = "android"))]
            bell::hang();
        }
        Ok(())
    }
}

impl Drop for Open {
    /// A search that is still going on ends first and lets go of the files, so
    /// that they can be deleted.
    fn drop(&mut self) {
        self.searched.lock().unwrap().take();
    }
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);
static LISTENER: Mutex<Option<UnboundedSender<String>>> = Mutex::new(None);

/// Tells the app something, from whichever thread it happened on.
fn tell(event: &Event) {
    if let Some(listener) = &*LISTENER.lock().unwrap() {
        let _ = listener.send(json!(event).to_string());
    }
}

#[module]
impl Mail {
    /// Asks for or changes something, given as JSON: `{"do": "threads", …}`.
    /// Throws with a sentence the user can read when it cannot be done.
    pub fn call(request: String) -> Result<String, String> {
        calls::call(&request)
    }

    /// Looks for letters, without keeping the app waiting.
    pub async fn search(search: String) -> Result<String, String> {
        blocking(move || calls::search(&search)).await.map_err(|e| e.to_string())?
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

/// The other apps on this computer.
#[module]
pub struct Apps;

#[module]
impl Apps {
    /// Who opens links with these schemes, as JSON.
    pub async fn openers(schemes: Vec<String>) -> Result<String, String> {
        blocking(move || json!(apps::openers(schemes)).to_string()).await.map_err(|e| e.to_string())
    }

    /// Has a Mac or a phone tell of something: a `notice` as JSON, and the face of whoever wrote, at a `data:` address.
    pub async fn notify(notice: String, face: Option<String>) -> Result<(), String> {
        let notice = serde_json::from_str(&notice).map_err(|e| e.to_string())?;
        let face = face.and_then(|face| STANDARD.decode(face.split_once(',')?.1).ok());
        blocking(move || notices::show(&notice, face.as_deref())).await.map_err(|e| e.to_string())
    }

    /// Takes away what a phone told of while Lihua was not open, as far as it does not wait for the user any more or they
    /// have it `open`.
    pub async fn tidy(open: Option<String>) -> Result<(), String> {
        let tidy = move || {
            let waits = notices::waits();
            notices::tidy(|id| {
                let mailbox = OPEN.lock().unwrap();
                let Some(mailbox) = mailbox.as_ref().filter(|_| open.as_deref() != Some(id)) else { return Ok(false) };
                waits(&mailbox.store, id)
            });
        };
        blocking(tidy).await.map_err(|e| e.to_string())
    }

    /// Whether links to mail addresses lead here.
    pub async fn is_mail_app() -> Result<bool, String> {
        blocking(apps::is_mail_app).await.map_err(|e| e.to_string())
    }

    /// Asks for that, whoever has the say in it.
    pub async fn become_mail_app() -> Result<(), String> {
        apps::become_mail_app().await
    }

    /// Shows a file on a phone, over the app.
    pub async fn show(path: String) -> Result<(), String> {
        viewer::show(path).await
    }

    /// Has a Mac show the first of these files over the app, and go on to the others by the arrows. Says which of them it
    /// goes to that is not here yet, or nothing once the user is done.
    pub async fn look(names: Vec<String>, first: u32, path: String, place: Vec<f64>) -> Result<Option<u32>, String> {
        viewer::look(names, first, path, place).await
    }

    /// Brings it that one, unless it could not be had, and says the same.
    pub async fn look_on(at: u32, path: Option<String>) -> Result<Option<u32>, String> {
        viewer::look_on(at, path).await
    }

    /// Has the system print a page, or make a PDF of it, which both begins in a window of its own over the app. On an iPad
    /// that hangs from a `place` in the app's window.
    pub async fn print(page: String, title: String, place: Vec<f64>) -> Result<(), String> {
        print::print(page, title, place).await
    }

    /// Puts a copy of a file where the user says, on Android.
    pub async fn keep(path: String) -> Result<(), String> {
        viewer::keep(path).await
    }

    /// Puts copies of several files among the downloads there.
    pub async fn keep_all(paths: Vec<String>) -> Result<(), String> {
        viewer::keep_all(paths).await
    }
}

/// Opens the mailbox in `dir` and starts keeping it in step with its servers.
fn open(dir: &Path) -> lihua_core::Result<()> {
    #[cfg(target_os = "macos")]
    live_text::ask_once();
    let mut open = OPEN.lock().unwrap();
    // The old one lets go of its files first.
    *open = None;
    let store = Store::open(dir)?;
    let searched = Arc::new(Mutex::new(Some(Store::open(dir)?)));
    let watch = watch::Watch::start(dir, || tell(&Event::Changed))?;
    let mut opened = Open { store, searched, engine: None, _watch: watch };
    opened.go_on()?;
    *open = Some(opened);
    Ok(())
}

fn keep(dir: &Path) -> lihua_core::Result<Engine> {
    #[cfg(any(target_os = "ios", target_os = "android"))]
    let mail = dir.to_owned();
    // Of what comes from now on the user hears here, whatever an iPhone may be told meanwhile.
    #[cfg(target_os = "ios")]
    let told = lihua_notices::told();
    Engine::start(dir, Machine::Own, move |event| {
        #[cfg(any(target_os = "ios", target_os = "android"))]
        match &event {
            // Nobody sees what the app would say.
            Event::Arrived { .. } | Event::Due { .. } | Event::NotSent { .. } if away::is_away() => {
                // The engine waits for this, and cannot look for a face from here.
                let _ = Store::open(&mail).and_then(|store| notices::tell(&store, &[event], std::time::Duration::ZERO));
                return;
            }
            // The phone has said so before the user came.
            Event::Due { thread_id }
                if Store::open(&mail).and_then(|store| store.was_reminded(thread_id)).unwrap_or(false) =>
            {
                return;
            }
            // So it has if the server told it.
            #[cfg(target_os = "ios")]
            Event::Arrived { thread_id, .. } | Event::Due { thread_id }
                if told.get(thread_id).is_some_and(|said| {
                    Store::open(&mail).and_then(|store| store.came(thread_id)).is_ok_and(|came| came <= said.notice.at)
                }) =>
            {
                return;
            }
            _ => {}
        }
        // The watch sees every change to the store, whoever made it.
        if event != Event::Changed {
            tell(&event);
        }
    })
}

/// Stops keeping the mailbox in step, once what the user did last has left. The app may still ask for things meanwhile.
fn finish() {
    let engine = OPEN.lock().unwrap().as_mut().and_then(|open| open.engine.take());
    drop(engine);
}

/// Keeps it in step again after that.
#[cfg(any(target_os = "ios", target_os = "android"))]
fn go_on() {
    if let Some(open) = &mut *OPEN.lock().unwrap() {
        let _ = open.go_on();
    }
}

/// What the module gives TypeScript.
#[native_module("lihua-native")]
fn native(registry: &mut Registry) {
    #[cfg(any(target_os = "ios", target_os = "android"))]
    away::watch();
    #[cfg(target_os = "ios")]
    visits::expect();
    registry.module::<Mail>();
    registry.module::<Apps>();
}
