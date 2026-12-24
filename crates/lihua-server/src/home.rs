use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::JoinHandle,
};

use lihua_core::{Event, Result, Store};
use lihua_sync::{Engine, Machine};
use tokio::sync::watch;
use tracing::info_span;

use crate::{
    desk::{Desk, away},
    failure::Failure,
};

/// The mail of one person, and the engine that keeps it in step.
pub struct Home {
    /// The person's id.
    pub id: String,
    pub dir: PathBuf,
    pub store: Desk<Store>,
    engine: Mutex<Engine>,
    /// Rings when something was written.
    bell: watch::Sender<()>,
    /// Held by whoever talks to a mail server for this person.
    errand: tokio::sync::Mutex<()>,
}

impl Home {
    pub fn open(id: &str, dir: PathBuf, machine: &Machine) -> Result<Arc<Home>> {
        let mut store = Store::open(&dir)?;
        store.keep_feed()?;
        let bell = watch::Sender::new(());
        let ring = bell.clone();
        // The engine takes it along, so that its messages say whose they are.
        let _span = info_span!("home", id).entered();
        let engine = Engine::start(&dir, machine.clone(), move |event| {
            if event == Event::Changed {
                ring.send_replace(());
            }
        })?;
        let (store, engine) = (Desk::new(store), Mutex::new(engine));
        Ok(Arc::new(Home { id: id.to_owned(), dir, store, engine, bell, errand: Default::default() }))
    }

    /// Hears of everything that is written from now on.
    pub fn listen(&self) -> watch::Receiver<()> {
        self.bell.subscribe()
    }

    /// Something was written, which the devices and the engine want to know.
    pub fn changed(&self) {
        self.bell.send_replace(());
        self.engine.lock().unwrap().poke();
    }

    /// Looks for new mail now, and tries again what has failed.
    pub fn refresh(&self) {
        self.engine.lock().unwrap().refresh();
    }

    /// Does something that takes a mail server's time. The others get at the
    /// store meanwhile. One person has one of these done at a time.
    pub async fn errand<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Store) -> Result<R, Failure> + Send + 'static,
    ) -> Result<R, Failure> {
        let _turn = self.errand.lock().await;
        let dir = self.dir.clone();
        let done = away(move || work(&mut Store::open(dir)?)).await;
        self.changed();
        done
    }

    /// Stops the engine, whose thread ends when that is done.
    pub fn stop(&self) -> Option<JoinHandle<()>> {
        self.engine.lock().unwrap().stop()
    }
}
