use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use lihua_core::{Result, Store};

/// Notices when anyone writes to the store: sync, the command line, an agent.
/// SQLite keeps a counter for this, and reading it costs next to nothing.
pub struct Watch {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    pub fn start(dir: &Path, changed: impl Fn() + Send + 'static) -> Result<Watch> {
        let store = Store::open(dir)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = thread::spawn(move || {
            let mut seen = store.version().unwrap_or_default();
            while !stopped.load(Ordering::Relaxed) {
                thread::park_timeout(Duration::from_millis(250));
                if let Ok(version) = store.version()
                    && version != seen
                {
                    seen = version;
                    changed();
                }
            }
        });
        Ok(Watch { stop, thread: Some(thread) })
    }
}

impl Drop for Watch {
    /// It has let go of the store's files when this is done: Windows deletes
    /// none that are open.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}
