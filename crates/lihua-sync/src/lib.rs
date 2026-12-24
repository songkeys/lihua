//! Keeps the store and the mail servers in step, and sends what is due.
//!
//! One process does this for a store at a time: the app while it runs, or the
//! command line for as long as its command takes.
//!
//! Every function here blocks until it is done, so an app calls them away
//! from its main thread. [`Engine`] has a thread of its own.

mod account;
mod download;
mod imap;
mod mailboxes;
mod net;
mod outbox;
pub mod providers;
pub mod secrets;
mod smtp;
mod unsubscribe;

use std::{
    cell::{RefCell, RefMut},
    collections::HashMap,
    fs::{self, File, TryLockError},
    future::Future,
    mem,
    path::{Path, PathBuf},
    pin::pin,
    rc::Rc,
    thread,
    time::{Duration, Instant, SystemTime},
};

use lihua_core::{Draft, DraftState, Held, Problem, Server, Store};
use tokio::{
    runtime::{Builder, LocalOptions},
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::{JoinHandle, spawn_local},
    time::{sleep, timeout},
};

use account::Signal;
pub use net::{Error, Result};
pub use unsubscribe::{Unsubscribed, unsubscribe};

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
    /// A draft did not go out, or nobody can say whether it did. Nothing is
    /// said of one that only waits for a connection.
    NotSent {
        draft_id: String,
        error: Problem,
    },
}

enum Call {
    Poke,
    Refresh,
    Stop,
}

/// Runs on a thread of its own until it is dropped.
pub struct Engine {
    calls: UnboundedSender<Call>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Engine {
    pub fn start(
        dir: impl Into<PathBuf>,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> lihua_core::Result<Engine> {
        let store = Store::open(dir)?;
        let (calls, received) = unbounded_channel();
        let thread = thread::Builder::new().name("lihua-sync".into()).spawn(move || {
            if let Err(error) = block_on(run(Shared::new(store, on_event), received)) {
                eprintln!("lihua-sync: {error}");
            }
        })?;
        Ok(Engine { calls, thread: Some(thread) })
    }

    /// Call it after changing the store: it may have given the engine work.
    pub fn poke(&self) {
        let _ = self.calls.send(Call::Poke);
    }

    /// Looks for new mail now, and tries again what has failed.
    pub fn refresh(&self) {
        let _ = self.calls.send(Call::Refresh);
    }

    /// Sends what the user could still take back, and stops. The thread ends
    /// when that is done.
    pub fn stop(&mut self) -> Option<thread::JoinHandle<()>> {
        let _ = self.calls.send(Call::Stop);
        self.thread.take()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if let Some(thread) = self.stop() {
            let _ = thread.join();
        }
    }
}

/// Logs in to both servers to see whether these settings work.
pub fn check(server: &Server, password: &str) -> Result<(), Problem> {
    let on = |side, error| Problem { text: format!("{side} mail: {error}"), ..Problem::from(&error) };
    block_on(async {
        imap::Imap::connect(server, password).await.map_err(|e| on("incoming", e))?.logout().await;
        smtp::Smtp::connect(server, password).await.map_err(|e| on("outgoing", e))?.quit().await;
        Ok(())
    })
}

/// Does what the engine does, once: sends what is due, tells the servers what
/// was changed here and fetches new mail. False when another process looks
/// after this store, and will do it.
///
/// An account that fails does not keep the others from their turn. The error
/// is the first there was, and each account has its own noted.
pub fn flush(dir: impl Into<PathBuf>) -> Result<bool> {
    let store = Store::open(dir)?;
    let Some(_lock) = own(store.dir())? else { return Ok(false) };
    let shared = Shared::new(store, |_| {});
    block_on(async {
        outbox::recover(&shared)?;
        shared.store().wake(lihua_core::now())?;
        let accounts = shared.store().accounts()?;
        let visits = accounts.into_iter().map(|account| {
            let shared = shared.clone();
            spawn_local(async move {
                shared.store().retry_drafts(&account.id)?;
                let sent = outbox::send_due(&shared, &account).await;
                let Some(server) = &account.server else { return sent.map(drop) };
                if matches!(sent, Ok(true)) {
                    sleep(outbox::FILING).await;
                }
                let visit = account::visit(&shared, &account, server).await;
                if let Err(error) = &visit {
                    shared.store().synced(&account.id, Some(&Problem::from(error)))?;
                }
                sent.and(visit)
            })
        });
        let mut result = Ok(true);
        for visit in visits.collect::<Vec<_>>() {
            if let Ok(Err(error)) = visit.await {
                result = result.and(Err(error));
            }
        }
        result
    })
}

/// Fetches a message again of which not everything is here.
pub fn download(dir: impl Into<PathBuf>, message_id: &str) -> Result<()> {
    let mut store = Store::open(dir)?;
    let message = store.message(message_id)?;
    if message.held == Held::Whole { Ok(()) } else { block_on(download::download(&mut store, message)) }
}

/// Runs `work` to its end on this thread.
fn block_on<T>(work: impl Future<Output = T>) -> T {
    let runtime = Builder::new_current_thread().enable_all().build_local(LocalOptions::default());
    let runtime = runtime.expect("an event loop needs a few free files");
    let result = runtime.block_on(work);
    // Without waiting for a host name still being looked up, or a keychain
    // that still asks the user.
    runtime.shutdown_background();
    result
}

/// Takes a store for this process for as long as the file is open. `None`
/// when another one has it.
fn own(dir: &Path) -> lihua_core::Result<Option<File>> {
    let file = File::options().create(true).truncate(false).write(true).open(dir.join("sync.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// What all tasks of an engine work with.
struct Shared {
    store: RefCell<Store>,
    on_event: Box<dyn Fn(Event)>,
}

impl Shared {
    fn new(store: Store, on_event: impl Fn(Event) + 'static) -> Rc<Shared> {
        Rc::new(Shared { store: RefCell::new(store), on_event: Box::new(on_event) })
    }

    /// The store, for one call: a task that waits must not hold it.
    fn store(&self) -> RefMut<'_, Store> {
        self.store.borrow_mut()
    }

    fn tell(&self, event: Event) {
        (self.on_event)(event);
    }
}

async fn run(shared: Rc<Shared>, mut calls: UnboundedReceiver<Call>) -> lihua_core::Result<()> {
    const TICK: Duration = Duration::from_secs(1);
    let dir = shared.store().dir().to_owned();
    let _lock = loop {
        if let Some(lock) = own(&dir)? {
            break lock;
        }
        if let Ok(Some(Call::Stop) | None) = timeout(TICK, calls.recv()).await {
            return Ok(());
        }
    };
    outbox::recover(&shared)?;

    let mut work = Work::new(shared);
    loop {
        if let Err(error) = work.tick() {
            eprintln!("lihua-sync: {error}");
        }
        match timeout(TICK, calls.recv()).await {
            Ok(Some(Call::Refresh)) => work.refresh(),
            Ok(Some(Call::Poke)) | Err(_) => {}
            Ok(Some(Call::Stop) | None) => break,
        }
    }
    work.stop().await;
    Ok(())
}

/// The engine's work: a task that keeps each account in step, and one for
/// each account that is sending.
struct Work {
    shared: Rc<Shared>,
    accounts: HashMap<String, Worker>,
    sending: HashMap<String, JoinHandle<()>>,
    /// The store as it was at the last tick.
    version: Option<i64>,
    ticked: (SystemTime, Instant),
    /// When the files that nothing needs any more were deleted.
    cleared: Option<Instant>,
}

struct Worker {
    server: Server,
    signal: Rc<Signal>,
    task: JoinHandle<()>,
}

impl Work {
    fn new(shared: Rc<Shared>) -> Work {
        let (accounts, sending) = (HashMap::new(), HashMap::new());
        let ticked = (SystemTime::now(), Instant::now());
        Work { shared, accounts, sending, version: None, ticked, cleared: None }
    }

    fn tick(&mut self) -> lihua_core::Result<()> {
        // Only the clock on the wall runs on while the machine sleeps. The
        // connections did not survive that, and to wait for their answers
        // would take minutes.
        let (wall, running) = mem::replace(&mut self.ticked, (SystemTime::now(), Instant::now()));
        if wall.elapsed().unwrap_or_default().saturating_sub(running.elapsed()) > Duration::from_secs(30) {
            self.accounts.drain().for_each(|(_, worker)| worker.task.abort());
            self.version = None;
        }
        let now = lihua_core::now();
        if !self.shared.store().wake(now)?.is_empty() {
            self.shared.tell(Event::Changed);
        }
        let version = self.shared.store().version()?;
        if self.version != Some(version) {
            self.follow_accounts()?;
            self.accounts.values().for_each(|worker| worker.signal.changed());
            self.version = Some(version);
        }
        if self.cleared.is_none_or(|at| at.elapsed() > Duration::from_secs(3600)) {
            self.cleared = Some(Instant::now());
            self.shared.store().clear_files()?;
        }
        self.send_due(now)
    }

    /// Starts and stops keeping accounts in step, as they come, change and go.
    fn follow_accounts(&mut self) -> lihua_core::Result<()> {
        let accounts = self.shared.store().accounts()?;
        let dir = self.shared.store().dir().to_owned();
        self.accounts.retain(|id, worker| {
            let account = accounts.iter().find(|account| account.id == *id);
            if account.is_none() {
                let _ = fs::remove_dir_all(outbox::folder(&dir, id));
            }
            let stays = account.is_some_and(|account| account.server.as_ref() == Some(&worker.server));
            if !stays {
                worker.task.abort();
            }
            stays && !worker.task.is_finished()
        });
        for account in accounts {
            let Some(server) = account.server.clone().filter(|_| !self.accounts.contains_key(&account.id)) else {
                continue;
            };
            let (id, signal) = (account.id.clone(), Rc::new(Signal::default()));
            let task = spawn_local(account::keep(self.shared.clone(), account, server.clone(), signal.clone()));
            self.accounts.insert(id, Worker { server, signal, task });
        }
        Ok(())
    }

    fn send_due(&mut self, now: i64) -> lihua_core::Result<()> {
        let due = self.shared.store().due_drafts(now)?;
        for draft in due {
            if self.sending.get(&draft.account_id).is_some_and(|task| !task.is_finished()) {
                continue;
            }
            let account = self.shared.store().account(&draft.account_id)?;
            let shared = self.shared.clone();
            let signal = self.accounts.get(&account.id).map(|worker| worker.signal.clone());
            let task = spawn_local(async move {
                match outbox::send_due(&shared, &account).await {
                    Ok(true) => {
                        spawn_local(async move {
                            sleep(outbox::FILING).await;
                            signal.inspect(|signal| signal.refresh());
                        });
                    }
                    Ok(false) => {}
                    Err(error) => eprintln!("lihua-sync: {error}"),
                }
            });
            self.sending.insert(draft.account_id, task);
        }
        Ok(())
    }

    fn refresh(&self) {
        self.accounts.values().for_each(|worker| worker.signal.refresh());
    }

    /// Nobody takes a letter back any more, so what waits for that goes now.
    /// Without a connection it stays in the queue. One that is half way gets
    /// more time: cut short, nobody could say whether it arrived.
    async fn stop(mut self) {
        let hurried = self.shared.store().hurry_drafts();
        if let Err(error) = hurried.and_then(|()| self.send_due(lihua_core::now())) {
            eprintln!("lihua-sync: {error}");
        }
        let mut sending = pin!(async {
            for task in self.sending.into_values() {
                let _ = task.await;
            }
        });
        let half_way = |draft: &Draft| draft.state == DraftState::Sending;
        if timeout(Duration::from_secs(10), &mut sending).await.is_err()
            && self.shared.store().drafts().is_ok_and(|drafts| drafts.iter().any(half_way))
        {
            let _ = timeout(Duration::from_secs(50), sending).await;
        }
    }
}
