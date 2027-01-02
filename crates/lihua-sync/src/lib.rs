//! Keeps the store and the mail servers in step, and sends what is due. Where a
//! Lihua server does that, it keeps the store in step with the server instead.
//!
//! One process does this for a store at a time: the app while it runs, or the
//! command line for as long as its command takes.
//!
//! Every function here blocks until it is done, so an app calls them away
//! from its main thread. [`Engine`] has a thread of its own.

mod account;
mod accounts;
mod dns;
mod download;
mod faces;
mod follow;
mod imap;
mod join;
mod keychain;
mod machine;
mod mailboxes;
mod microsoft;
mod names;
mod net;
mod outbox;
mod pictures;
mod portrait;
pub mod protocol;
pub mod providers;
mod remote;
mod search;
mod service;
mod sign_in;
mod smtp;
mod stamps;
mod unsubscribe;

use std::{
    cell::{RefCell, RefMut},
    collections::BTreeSet,
    fs::{File, TryLockError},
    future::Future,
    io, mem,
    path::{Path, PathBuf},
    rc::Rc,
    thread,
    time::{Duration, Instant, SystemTime},
};

use lihua_core::{
    Event, Held, Problem, Results, Store, now,
    store::{Actor, Answer, By, Command, Order, Search},
};
use serde::de::DeserializeOwned;
use serde_json::json;
use tokio::{
    runtime::{Builder, LocalOptions},
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::spawn_local,
    time::{sleep, timeout},
};
use tracing::{Span, error};

use accounts::Accounts;
pub use faces::{Face, choose_face, face, find_face};
use follow::{Follower, Following, PATIENCE, WAIT};
pub use join::{about, enter, hang, join, leave, let_agent_in, move_in, move_out, new_code, revoke, ringer, tokens};
pub use machine::{Key, Machine};
pub use microsoft::MicrosoftPage;
pub use names::{device, user};
pub use net::{Error, Result, http, http2, outside};
pub use pictures::fetch_picture;
pub use portrait::portrait;
pub use search::Asked;
pub use sign_in::{SignIn, check, keep_account, remove_account, sign_in};
pub use stamps::{Stamp, stamp};
pub use unsubscribe::{Unsubscribed, unsubscribe};

/// How a page begins that Lihua shows in a browser. What it says comes after this.
pub const HEAD: &str = include_str!("head.html");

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
        machine: Machine,
        on_event: impl Fn(Event) + Send + 'static,
    ) -> lihua_core::Result<Engine> {
        let store = Store::open(dir)?;
        let (calls, received) = unbounded_channel();
        // On a server the messages of many engines come together.
        let span = Span::current();
        let thread = thread::Builder::new().name("lihua-sync".into()).spawn(move || {
            let _span = span.enter();
            if let Err(error) = block_on(run(Shared::new(store, machine, on_event), received)) {
                error!("the engine has stopped: {error}");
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

    /// Stops the engine. The thread ends when that is done. On the user's own
    /// computer it sends first what they could still take back.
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

/// Does what the engine does, once: sends what is due, tells the servers what
/// was changed here and fetches new mail. False when another process looks
/// after this store, and will do it. Old mail comes for so long, once all else is
/// done.
///
/// An account that fails does not keep the others from their turn. The error
/// is the first there was, and each account has its own noted.
pub fn flush(dir: impl Into<PathBuf>, machine: &Machine, patience: Duration) -> Result<bool> {
    let store = Store::open(dir)?;
    let Some(_lock) = own(store.dir())? else { return Ok(false) };
    let shared = Shared::new(store, machine.clone(), |_| {});
    block_on(async {
        if let Some(follower) = Follower::of(&shared)? {
            follower.visit(Duration::MAX).await?;
            let start = Instant::now();
            // At the end comes what the server has by then.
            while follower.fetch_words(if start.elapsed() < patience { WAIT } else { 0 }).await? {}
            return Ok(true);
        }
        let visits = visit_accounts(&shared, patience).await?;
        for Visit { account_id, came, .. } in &visits {
            if let Err(error) = came {
                shared.store().synced(account_id, Some(&Problem::from(error)))?;
            }
        }
        visits.into_iter().flat_map(|visit| [visit.left, visit.came]).collect::<Result<()>>()?;
        Ok(true)
    })
}

/// The same for a phone, which lets an app look for new mail only now and then,
/// and has it stop within `limit`. It tells what happens as an engine does. What
/// it had no time for waits, and so does old mail. Nobody hears that there was no
/// connection: that is most likely over once somebody opens the app.
pub fn visit(
    dir: impl Into<PathBuf>,
    machine: &Machine,
    limit: Duration,
    on_event: impl Fn(Event) + 'static,
) -> Result<bool> {
    let store = Store::open(dir)?;
    let Some(_lock) = own(store.dir())? else { return Ok(false) };
    let shared = Shared::new(store, machine.clone(), on_event);
    let visit = async {
        if let Some(follower) = Follower::of(&shared)? {
            follower.catch_up().await?;
            while follower.fetch_words(0).await? {}
            return Ok(());
        }
        let visits = visit_accounts(&shared, Duration::ZERO).await?;
        visits.into_iter().flat_map(|visit| [visit.left, visit.came]).collect()
    };
    block_on(async { timeout(limit, visit).await.unwrap_or(Ok(())) })?;
    Ok(true)
}

/// How it went with an account: whether what was due has left, and what is new
/// has come.
struct Visit {
    account_id: String,
    left: Result<()>,
    came: Result<()>,
}

/// One round with all accounts of a store that has mail of its own.
async fn visit_accounts(shared: &Rc<Shared>, patience: Duration) -> Result<Vec<Visit>> {
    outbox::recover(shared)?;
    let due = shared.store().wake(now())?;
    due.into_iter().for_each(|thread_id| shared.tell(Event::Due { thread_id }));
    let accounts = shared.store().accounts()?;
    let visits = accounts.into_iter().map(|account| {
        let shared = shared.clone();
        spawn_local(async move {
            let sent = async {
                shared.store().retry_drafts(&account.id)?;
                outbox::send_due(&shared, &account).await
            };
            let sent = sent.await;
            let came = match &account.server {
                Some(server) => {
                    if matches!(sent, Ok(true)) {
                        sleep(outbox::FILING).await;
                    }
                    account::visit(&shared, &account, server, patience).await
                }
                None => Ok(()),
            };
            Visit { account_id: account.id, left: sent.map(drop), came }
        })
    });
    let mut all = vec![];
    for visit in visits.collect::<Vec<_>>() {
        all.extend(visit.await);
    }
    Ok(all)
}

/// Brings a copy up to date that no engine keeps in step, as far as that takes a
/// moment. A command does this first. When the server is out of reach it works
/// with what is here, and [`Store::following`] says how old that is.
pub fn catch_up(dir: &Path) -> Result<()> {
    let store = Store::open(dir)?;
    let Some(following) = store.following()? else { return Ok(()) };
    // Scripts run one command after the other.
    let heard_just_now = following.heard_at.is_some_and(|at| (0..2_000).contains(&(now() - at)));
    let is_fresh = heard_just_now && following.trouble.is_none() && store.queued()?.is_empty();
    if is_fresh || is_kept(dir)? {
        return Ok(());
    }
    let caught_up = follow::with_server(&store, async |follower| {
        follower.visit(PATIENCE).await?;
        // What there is no time for now is fetched when somebody reads it.
        let _ = timeout(PATIENCE, follower.fetch_words(0)).await;
        Ok(())
    });
    match caught_up {
        Err(Error::Store(error)) => Err(error.into()),
        _ => Ok(()),
    }
}

/// Has a command carried out for `actor`, by the server if this is a copy of
/// what that has. What the user does on a copy shows there at once, and
/// reaches the server when it can.
pub fn order<T: DeserializeOwned>(store: &mut Store, actor: &Actor, command: Command) -> Result<T> {
    if store.followed()?.is_none() {
        return Ok(store.order(actor, command)?);
    }
    let by = By::now(actor);
    // What an agent may do is for the server to say, and mail that is gone from
    // there does not come back.
    if *actor != Actor::User || matches!(command, Command::RemoveAccount { .. }) {
        let order = Order { id: by.id, agent: actor.agent().map(str::to_owned), age: 0, command: json!(command) };
        let answer = follow::with_server(store, async |follower| {
            let answers = follower.carry(&protocol::Orders::from_here(vec![order])).await?;
            follower.reach(answers.at).await;
            Ok(answers.answers.into_iter().next())
        });
        return match answer?.flatten() {
            Some(Answer::Done(answer)) => Ok(serde_json::from_value(answer).map_err(lihua_core::Error::from)?),
            Some(Answer::Refused(why)) => Err(lihua_core::Error::Refused(why).into()),
            _ => Err(lihua_core::Error::Refused("the server did not say what became of it".into()).into()),
        };
    }
    let answer = store.order_as(&by, command)?;
    if !is_kept(store.dir())? {
        let refused = Rc::new(RefCell::new(None));
        let (id, told) = (by.id, refused.clone());
        let shared = Shared::new(Store::open(store.dir())?, Machine::Own, move |event| match event {
            Event::Refused { id: refused, why } if refused == id => _ = told.replace(Some(why)),
            _ => {}
        });
        // Without the server it waits here.
        let _ = block_on(async {
            match Follower::of(&shared)? {
                Some(follower) => follower.visit(PATIENCE).await,
                None => Ok(()),
            }
        });
        if let Some(why) = refused.take() {
            return Err(lihua_core::Error::Refused(why).into());
        }
    }
    Ok(answer)
}

/// Searches the mail that is here. A server does not have what old letters say,
/// so the mail services look through those. Gives also what came of asking them.
pub fn search(
    store: &Store,
    machine: &Machine,
    actor: &Actor,
    search: Search,
) -> lihua_core::Result<(Results, Vec<Asked>)> {
    let questions = match machine {
        Machine::Own => vec![],
        Machine::Serving { .. } => store.questions(actor, search)?,
    };
    if questions.is_empty() {
        return Ok((store.search(actor, search)?, vec![]));
    }
    let shared = Shared::new(Store::open(store.dir())?, machine.clone(), |_| {});
    let (named, asked) = block_on(search::ask(&shared, questions));
    Ok((store.search(actor, Search { named: &named, ..search })?, asked))
}

/// Fetches those of these messages of which not everything is here.
pub fn download(dir: impl Into<PathBuf>, machine: &Machine, ids: &[String]) -> Result<()> {
    let store = Store::open(dir)?;
    let messages = ids.iter().map(|id| store.message(id)).collect::<lihua_core::Result<Vec<_>>>()?;
    let messages: Vec<_> = messages.into_iter().filter(|message| message.held != Held::Whole).collect();
    if messages.is_empty() {
        return Ok(());
    }
    let shared = Shared::new(store, machine.clone(), |_| {});
    block_on(async {
        let Some(follower) = Follower::of(&shared)? else { return download::download(&shared, messages).await };
        follower.fetch_letters(&messages.into_iter().map(|message| message.id).collect::<Vec<_>>()).await
    })
}

/// Fetches those of these files that are not on this machine yet. Each can be
/// shown as soon as it is here.
pub fn fetch_files(dir: impl Into<PathBuf>, machine: &Machine, ids: &[String]) -> Result<()> {
    let store = Store::open(dir)?;
    let missing: Vec<_> = ids.iter().filter(|id| store.file(id).is_err()).collect();
    if missing.is_empty() {
        return Ok(());
    }
    let shared = Shared::new(store, machine.clone(), |_| {});
    block_on(async {
        if let Some(follower) = Follower::of(&shared)? {
            for id in missing {
                follower.fetch_file(id).await?;
            }
            return Ok(());
        }
        // They come with their letters.
        let mut letters = BTreeSet::new();
        for id in missing {
            letters.insert(shared.store().attachment(id)?.message_id);
        }
        let letters = letters.iter().map(|id| shared.store().message(id)).collect::<lihua_core::Result<_>>()?;
        download::download(&shared, letters).await
    })
}

/// Where the file with this id is on this machine, after fetching it if it was
/// not here.
pub fn file(dir: impl Into<PathBuf>, machine: &Machine, id: &str) -> Result<PathBuf> {
    let store = Store::open(dir)?;
    fetch_files(store.dir(), machine, &[id.to_owned()])?;
    Ok(store.file(id)?)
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
    let file = lock(dir)?;
    Ok(got(file.try_lock())?.then_some(file))
}

/// Whether some process keeps a store in step.
fn is_kept(dir: &Path) -> lihua_core::Result<bool> {
    Ok(!got(lock(dir)?.try_lock_shared())?)
}

fn lock(dir: &Path) -> io::Result<File> {
    File::options().create(true).truncate(false).write(true).open(dir.join("sync.lock"))
}

fn got(lock: Result<(), TryLockError>) -> io::Result<bool> {
    match lock {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// What all tasks of an engine work with.
struct Shared {
    store: RefCell<Store>,
    machine: Machine,
    on_event: Box<dyn Fn(Event)>,
}

impl Shared {
    fn new(store: Store, machine: Machine, on_event: impl Fn(Event) + 'static) -> Rc<Shared> {
        Rc::new(Shared { store: RefCell::new(store), machine, on_event: Box::new(on_event) })
    }

    /// The store, for one call: a task that waits must not hold it.
    fn store(&self) -> RefMut<'_, Store> {
        self.store.borrow_mut()
    }

    fn tell(&self, event: Event) {
        (self.on_event)(event);
    }
}

/// How long the engine rests between two looks at the store.
const TICK: Duration = Duration::from_secs(1);

async fn run(shared: Rc<Shared>, mut calls: UnboundedReceiver<Call>) -> lihua_core::Result<()> {
    let dir = shared.store().dir().to_owned();
    let _lock = loop {
        if let Some(lock) = own(&dir)? {
            break lock;
        }
        if let Ok(Some(Call::Stop) | None) = timeout(TICK, calls.recv()).await {
            return Ok(());
        }
    };
    if shared.store().followed()?.is_some() {
        keep(&shared, Following::new(shared.clone())?, calls).await;
    } else {
        outbox::recover(&shared)?;
        keep(&shared, Accounts::new(shared.clone()), calls).await;
    }
    Ok(())
}

/// Has the work done until somebody stops the engine.
async fn keep(shared: &Shared, mut work: impl Work, mut calls: UnboundedReceiver<Call>) {
    let mut pulse = Pulse::new();
    loop {
        if let Err(error) = pulse.beat(shared).and_then(|beat| work.tick(beat)) {
            error!("{error}");
        }
        match timeout(TICK, calls.recv()).await {
            Ok(Some(Call::Refresh)) => work.refresh(),
            Ok(Some(Call::Poke)) | Err(_) => {}
            Ok(Some(Call::Stop) | None) => break,
        }
    }
    work.stop().await;
}

/// What an engine is there for.
trait Work {
    /// Comes every second, and when the app has changed something.
    fn tick(&mut self, beat: Beat) -> lihua_core::Result<()>;
    fn refresh(&mut self);
    /// Finishes what should not wait until the engine runs again.
    async fn stop(self);
}

/// What has happened since the last tick.
#[derive(Clone, Copy)]
struct Beat {
    /// The machine has slept. The connections did not survive that, and to wait
    /// for their answers would take minutes.
    slept: bool,
    /// Somebody else has written to the store. So they may have before the
    /// first tick.
    written: bool,
}

/// Notices what happens around an engine, and does what every store needs.
struct Pulse {
    /// The store as others left it before the last tick.
    version: Option<i64>,
    /// The same with what was done here, when the app was last told.
    told: Option<(i64, u64)>,
    ticked: (SystemTime, Instant),
    /// When what nobody needs any more was deleted.
    tidied: Option<Instant>,
}

impl Pulse {
    fn new() -> Pulse {
        Pulse { version: None, told: None, ticked: (SystemTime::now(), Instant::now()), tidied: None }
    }

    fn beat(&mut self, shared: &Shared) -> lihua_core::Result<Beat> {
        // Only the clock on the wall runs on while the machine sleeps.
        let (wall, running) = mem::replace(&mut self.ticked, (SystemTime::now(), Instant::now()));
        let slept = wall.elapsed().unwrap_or_default().saturating_sub(running.elapsed()) > Duration::from_secs(30);
        let due = shared.store().wake(now())?;
        let version = shared.store().version()?;
        let changes = (version, shared.store().total_changes());
        if self.told.replace(changes) != Some(changes) {
            shared.tell(Event::Changed);
        }
        due.into_iter().for_each(|thread_id| shared.tell(Event::Due { thread_id }));
        if self.tidied.is_none_or(|at| at.elapsed() > Duration::from_secs(3600)) {
            self.tidied = Some(Instant::now());
            shared.store().tidy(shared.machine.keeps_since())?;
        }
        Ok(Beat { slept, written: self.version.replace(version) != Some(version) })
    }
}
