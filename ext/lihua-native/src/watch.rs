use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use lihua_core::{Result, Store};

/// Notices when anyone writes to the store: sync, the command line, an agent.
/// SQLite keeps a counter for this, and reading it costs next to nothing.
pub struct Watch(Arc<AtomicBool>);

impl Watch {
    pub fn start(dir: &Path, changed: impl Fn() + Send + 'static) -> Result<Watch> {
        let store = Store::open(dir)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            let mut seen = store.version().unwrap_or_default();
            while !stopped.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(250));
                if let Ok(version) = store.version()
                    && version != seen
                {
                    seen = version;
                    changed();
                }
            }
        });
        Ok(Watch(stop))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
