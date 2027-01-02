use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::JoinHandle,
};

use lihua_core::{Event, Result, Store};
use lihua_sync::{Engine, Machine};
use tokio::sync::{mpsc::UnboundedSender, watch};
use tracing::info_span;

use crate::{desk::Desk, failure::Failure};

/// The mail of one person, and the engine that keeps it in step.
pub struct Home {
    /// The person's id.
    pub id: String,
    pub dir: PathBuf,
    pub store: Desk<Store>,
    /// None until all of the mail is here: before that, the computer it comes
    /// from looks after it.
    engine: Mutex<Option<Engine>>,
    /// Says that something was written.
    written: watch::Sender<()>,
    /// For whoever talks to a mail server for this person.
    errands: Desk<()>,
}

impl Home {
    pub fn open(id: &str, dir: PathBuf) -> Result<Arc<Home>> {
        let mut store = Store::open(&dir)?;
        store.keep_feed()?;
        let (id, store, written) = (id.to_owned(), Desk::new(store), watch::Sender::new(()));
        Ok(Arc::new(Home { id, dir, store, engine: Default::default(), written, errands: Desk::new(()) }))
    }

    /// Has an engine keep the mail in step from now on, if there is none yet.
    /// `calls` gets what there is to tell, with the person's id.
    pub fn look_after(&self, machine: &Machine, calls: &UnboundedSender<(String, Event)>) -> Result<()> {
        let mut engine = self.engine.lock().unwrap();
        if engine.is_none() {
            let (written, calls, id) = (self.written.clone(), calls.clone(), self.id.clone());
            // The engine takes it along, so that its messages say whose they are.
            let _span = info_span!("home", id = self.id).entered();
            *engine = Some(Engine::start(&self.dir, machine.clone(), move |event| match event {
                Event::Changed => written.send_replace(()),
                Event::Arrived { .. } | Event::Due { .. } | Event::NotSent { .. } => {
                    _ = calls.send((id.clone(), event))
                }
                _ => {}
            })?);
        }
        Ok(())
    }

    pub fn is_looked_after(&self) -> bool {
        self.engine.lock().unwrap().is_some()
    }

    /// Hears of everything that is written from now on.
    pub fn listen(&self) -> watch::Receiver<()> {
        self.written.subscribe()
    }

    /// Something was written, which the devices and the engine want to know.
    pub fn changed(&self) {
        self.written.send_replace(());
        self.engine.lock().unwrap().as_ref().inspect(|engine| engine.poke());
    }

    /// Looks for new mail now, and tries again what has failed.
    pub fn refresh(&self) {
        self.engine.lock().unwrap().as_ref().inspect(|engine| engine.refresh());
    }

    /// Does something that takes a mail server's time. The others get at the
    /// store meanwhile. One person has one of these done at a time.
    pub async fn errand<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Store) -> Result<R, Failure> + Send + 'static,
    ) -> Result<R, Failure> {
        let dir = self.dir.clone();
        let done = self.errands.with(move |()| Ok(work(&mut Store::open(dir)?))).await;
        self.changed();
        done?
    }

    /// Lets nobody at the mail any more, once those who are at it are done.
    pub async fn close(&self) {
        self.store.close().await;
        self.errands.close().await;
    }

    /// Stops the engine, whose thread ends when that is done.
    pub fn stop(&self) -> Option<JoinHandle<()>> {
        self.engine.lock().unwrap().as_mut()?.stop()
    }
}
