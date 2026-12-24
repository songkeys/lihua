//! Keeps the store of a device in step with its server: hears what is new
//! there, hands over what the user does here, and fetches what letters say.

use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    fs,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

use backon::{BackoffBuilder, ExponentialBuilder};
use lihua_core::{
    Event, Problem, ProblemKind, Store, now,
    store::{Answer, Link, Order, Page},
};
use reqwest::Method;
use tokio::{
    sync::Notify,
    task::{JoinHandle, spawn_local},
    time::{sleep, timeout},
};
use tracing::error;

use crate::{
    Beat, Machine, Shared, Work, block_on, is_kept,
    net::{Error, Result},
    protocol::{Answers, Letters, Orders, Wanted},
    remote::Remote,
};

/// How long a command waits for the server where it could do without.
pub const PATIENCE: Duration = Duration::from_secs(5);
/// How many seconds the server is to wait for something new.
pub const WAIT: u64 = 25;
/// How many letters of an account to ask for at once.
const LETTERS: usize = 50;
/// Among how many of the newest to look for these. Years of letters come one
/// after the other: there is no use in asking for more than the server can fetch
/// in a while.
const AHEAD: usize = 4 * LETTERS;
/// How long to leave the server time with letters that it does not have itself.
const COMING: Duration = Duration::from_secs(5 * 60);
/// How soon to ask again after it did not work: after a second first, and
/// always longer than that up to half a minute. Many devices that have lost the
/// same server do not all come back at once.
const PACE: ExponentialBuilder =
    ExponentialBuilder::new().with_max_delay(Duration::from_secs(15)).without_max_times().with_jitter();
/// The same when the server lets this device in no more.
const LONG: Duration = Duration::from_secs(30 * 60);

/// A copy, and the server that it is of.
pub struct Follower {
    shared: Rc<Shared>,
    pub remote: Remote,
    /// The letters that the server does not have itself, and when it said so.
    coming: RefCell<HashMap<String, Instant>>,
}

impl Follower {
    fn new(shared: &Rc<Shared>, link: &Link) -> Result<Follower> {
        Ok(Follower { shared: shared.clone(), remote: Remote::new(link)?, coming: RefCell::default() })
    }

    /// `None` when the store is no copy.
    pub fn of(shared: &Rc<Shared>) -> Result<Option<Follower>> {
        let link = shared.store().followed()?;
        link.map(|link| Follower::new(shared, &link)).transpose()
    }

    /// Asks what is new. The server answers once there is something, or after
    /// so many seconds.
    pub async fn hear(&self, wait: u64) -> Result<Page> {
        loop {
            let after = self.shared.store().cursor()?;
            let Some(page) = self.remote.changes(after.as_deref(), wait).await? else {
                self.shared.store().start_over()?;
                continue;
            };
            let news = self.shared.store().take(after.as_deref(), &page)?;
            news.into_iter().for_each(|event| self.shared.tell(event));
            // It may have heard now what they say.
            page.changes.iter().for_each(|changed| _ = self.coming.borrow_mut().remove(&changed.id));
            return Ok(page);
        }
    }

    /// Hands over what the user has done here. What the server refuses is taken
    /// back, and told.
    pub async fn hand_over(&self) -> Result<()> {
        loop {
            let orders = Orders::from_here(self.shared.store().queued()?);
            if orders.orders.is_empty() {
                return Ok(());
            }
            let Answers { answers, at } = self.carry(&orders).await?;
            self.shared.store().answered(&orders.orders, &answers, at)?;
            for (order, answer) in orders.orders.into_iter().zip(answers) {
                if let Answer::Refused(why) = answer {
                    self.shared.tell(Event::Refused { id: order.id, why });
                }
            }
        }
    }

    /// Has the server carry out orders, and gives it the files it lacks for
    /// them. It may not get to the last of them.
    pub async fn carry(&self, orders: &Orders) -> Result<Answers> {
        let mut given = BTreeSet::new();
        loop {
            let answers = match self.remote.post("v1/commands", orders).await {
                // Nobody knows whether they were carried out. Those that were
                // are only answered again.
                Err(Error::Lost(..)) => self.remote.post("v1/commands", orders).await,
                answers => answers,
            };
            let Answers { mut answers, at } = answers?;
            match answers.pop() {
                Some(Answer::Needs(files)) => match self.give(files, &mut given).await? {
                    None => continue,
                    Some(why) => answers.push(Answer::Refused(why)),
                },
                Some(last) => answers.push(last),
                None => return Err(Error::NotLihua(self.remote.host().to_owned())),
            }
            return Ok(Answers { answers, at });
        }
    }

    /// Hands over files that go out with a letter. Says why if one cannot be.
    async fn give(&self, files: Vec<String>, given: &mut BTreeSet<String>) -> Result<Option<String>> {
        for id in files {
            if !given.insert(id.clone()) {
                return Ok(Some(format!("{} does not keep the file {id}", self.remote.host())));
            }
            let read = self.shared.store().file(&id).and_then(|path| Ok((fs::read(&path)?, path)));
            let (content, path) = match read {
                Ok(read) => read,
                Err(error) => return Ok(Some(error.to_string())),
            };
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            match self.remote.give(&id, &name, content).await {
                Err(Error::Told(Problem { kind: ProblemKind::Other, text, .. })) => return Ok(Some(text)),
                answer => answer?,
            }
        }
        Ok(None)
    }

    /// Fetches what some letters say, the newest first of those of which nothing
    /// is here. What the server does not have itself it fetches as well, and is
    /// given so many seconds for it. Says whether any came.
    pub async fn fetch_words(&self, wait: u64) -> Result<bool> {
        let mut wanted = Wanted { ids: vec![], whole: false, wait };
        let accounts = self.shared.store().accounts()?;
        self.coming.borrow_mut().retain(|_, at| at.elapsed() < COMING);
        for account in accounts {
            let lacking = self.shared.store().without_words(&account.id, AHEAD)?;
            let coming = self.coming.borrow();
            wanted.ids.extend(lacking.into_iter().filter(|id| !coming.contains_key(id)).take(LETTERS));
        }
        if wanted.ids.is_empty() {
            return Ok(false);
        }
        let Letters { mut letters, later, coming } = self.remote.errand("v1/letters", &wanted).await?;
        for id in wanted.ids.into_iter().filter(|id| !later.contains(id) && !coming.contains(id)) {
            // There are none to be had if they were not told.
            letters.entry(id).or_default();
        }
        self.shared.store().keep_words(&letters)?;
        self.coming.borrow_mut().extend(coming.into_iter().map(|id| (id, Instant::now())));
        Ok(!letters.is_empty())
    }

    /// Fetches all that these letters say.
    pub async fn fetch_letters(&self, ids: &[String]) -> Result<()> {
        let mut wanted = Wanted { ids: ids.to_vec(), whole: true, wait: 0 };
        while !wanted.ids.is_empty() {
            let Letters { letters, later, .. } = self.remote.errand("v1/letters", &wanted).await?;
            self.shared.store().keep_words(&letters)?;
            wanted.ids = later;
        }
        Ok(())
    }

    /// Whether the server does not have some letters itself that are wanted.
    fn waits(&self) -> bool {
        !self.coming.borrow().is_empty()
    }

    pub async fn fetch_file(&self, id: &str) -> Result<PathBuf> {
        let name = self.shared.store().file_name(id)?;
        let (mut file, path) = self.shared.store().blank_file()?.into_parts();
        self.remote.fetch(id, &mut file).await?;
        drop(file);
        Ok(self.shared.store().keep_file(id, &name, path)?)
    }

    /// Waits a moment for the copy to have every change up to `at`. What the
    /// server has done is done, whether that shows here already or not.
    pub async fn reach(&self, at: i64) {
        let reach = async {
            let kept = is_kept(self.shared.store().dir())?;
            while !self.shared.store().has_reached(at)? {
                if kept { sleep(Duration::from_millis(50)).await } else { drop(self.hear(0).await?) }
            }
            Ok::<_, Error>(())
        };
        let _ = timeout(PATIENCE, reach).await;
    }

    /// Hands over what waits here and hears all that is new, and notes how that
    /// went.
    pub async fn visit(&self, patience: Duration) -> Result<()> {
        let visit = async {
            self.hand_over().await?;
            while self.hear(0).await?.more {}
            Ok(())
        };
        let late = || Err(Error::Lost(self.remote.host().to_owned(), "it takes too long to answer".into()));
        let visited = timeout(patience, visit).await.unwrap_or_else(|_| late());
        let trouble = visited.as_ref().err().map(Problem::from);
        self.shared.store().heard(visited.is_ok().then(now), trouble.as_ref())?;
        visited
    }
}

/// Does something with the server that a store is a copy of. `None` when it is
/// no copy.
pub fn with_server<T>(store: &Store, work: impl AsyncFnOnce(Follower) -> Result<T>) -> Result<Option<T>> {
    if store.followed()?.is_none() {
        return Ok(None);
    }
    let shared = Shared::new(Store::open(store.dir())?, Machine::Own, |_| {});
    block_on(async {
        match Follower::of(&shared)? {
            Some(follower) => work(follower).await.map(Some),
            None => Ok(None),
        }
    })
}

/// What an engine does for a copy: three tasks, none of which waits for the
/// others.
pub struct Following {
    /// What the tasks go by.
    link: Option<Link>,
    follower: Option<Rc<Follower>>,
    tasks: Rc<Tasks>,
    running: Vec<JoinHandle<()>>,
}

const HEAR: usize = 0;
const HAND_OVER: usize = 1;
const FETCH: usize = 2;

struct Tasks {
    shared: Rc<Shared>,
    /// Ring when there is something to do.
    calls: [Notify; 3],
    state: RefCell<State>,
}

struct State {
    /// Why each of them gets nowhere.
    troubles: [Option<Problem>; 3],
    /// The first of these, as the store has it.
    noted: Option<Problem>,
    /// When the server last said what is new.
    heard: Option<i64>,
}

impl Tasks {
    /// Repeats what a task does: at once as long as there is more, and else when
    /// it is called.
    async fn keep(&self, task: usize, step: impl AsyncFn() -> Result<bool>) {
        let mut pauses = None;
        loop {
            let problem = match step().await {
                Ok(more) => {
                    pauses = None;
                    self.note(task, None);
                    if !more {
                        self.calls[task].notified().await;
                    }
                    continue;
                }
                Err(error) => Problem::from(&error),
            };
            let signed_out = problem.kind == ProblemKind::SignedOut;
            // Connections break. It may be over in a moment, and is nothing to
            // tell the user about until then.
            if signed_out || pauses.is_some() {
                self.note(task, Some(problem));
            }
            let pause = pauses.get_or_insert_with(|| PACE.build()).next();
            let pause = pause.filter(|_| !signed_out).unwrap_or(LONG);
            let _ = timeout(pause, self.calls[task].notified()).await;
        }
    }

    /// Notes how it goes for a task.
    fn note(&self, task: usize, trouble: Option<Problem>) {
        let State { troubles, noted, heard } = &mut *self.state.borrow_mut();
        if task == HEAR && trouble.is_none() {
            *heard = Some(now());
        }
        troubles[task] = trouble;
        let first = troubles.iter().flatten().next();
        if first != noted.as_ref() {
            *noted = first.cloned();
            if let Err(error) = self.shared.store().heard(*heard, noted.as_ref()) {
                error!("{error}");
            }
        }
    }

    fn is_in_trouble(&self, task: usize) -> bool {
        self.state.borrow().troubles[task].is_some()
    }
}

impl Following {
    pub fn new(shared: Rc<Shared>) -> lihua_core::Result<Following> {
        // Until something else is known it is as it was.
        let noted = shared.store().following()?.and_then(|following| following.trouble);
        let state = State { troubles: [noted.clone(), None, None], noted, heard: None };
        let tasks = Tasks { shared, calls: Default::default(), state: state.into() };
        Ok(Following { link: None, follower: None, tasks: Rc::new(tasks), running: vec![] })
    }

    /// Starts the tasks, or starts them anew with connections that work.
    fn start(&mut self) -> lihua_core::Result<()> {
        self.running.drain(..).for_each(|task| task.abort());
        self.follower = None;
        let shared = &self.tasks.shared;
        self.link = shared.store().followed()?;
        let Some(link) = &self.link else { return Ok(()) };
        let follower = match Follower::new(shared, link) {
            Ok(follower) => Rc::new(follower),
            Err(error) => {
                self.tasks.note(HEAR, Some(Problem::from(&error)));
                return Ok(());
            }
        };
        let it = || (self.tasks.clone(), follower.clone());
        self.running = vec![
            spawn_local({
                let (tasks, follower) = it();
                async move {
                    let hear = async || {
                        // Whether it is there again is soon known.
                        let page = follower.hear(if tasks.is_in_trouble(HEAR) { 0 } else { WAIT }).await?;
                        if page.changes.iter().any(|changed| changed.kind == "message" && changed.now.is_some()) {
                            tasks.calls[FETCH].notify_one();
                        }
                        Ok(true)
                    };
                    tasks.keep(HEAR, hear).await;
                }
            }),
            spawn_local({
                let (tasks, follower) = it();
                async move { tasks.keep(HAND_OVER, async || follower.hand_over().await.map(|()| false)).await }
            }),
            spawn_local({
                let (tasks, follower) = it();
                async move {
                    let fetch = async || {
                        let more = follower.fetch_words(WAIT).await?;
                        if !more && follower.waits() {
                            let _ = timeout(COMING, tasks.calls[FETCH].notified()).await;
                            return Ok(true);
                        }
                        Ok(more)
                    };
                    tasks.keep(FETCH, fetch).await;
                }
            }),
        ];
        self.follower = Some(follower);
        Ok(())
    }
}

impl Work for Following {
    fn tick(&mut self, beat: Beat) -> lihua_core::Result<()> {
        if beat.slept || beat.written && self.tasks.shared.store().followed()? != self.link {
            return self.start();
        }
        if beat.written {
            self.tasks.calls[HAND_OVER].notify_one();
        }
        Ok(())
    }

    /// Has the server look for new mail. A connection can be dead without
    /// anybody noticing yet, so this takes new ones.
    fn refresh(&mut self) {
        if let Err(error) = self.start() {
            error!("{error}");
        }
        if let Some(follower) = self.follower.clone() {
            spawn_local(async move { follower.remote.tell(Method::POST, "v1/refresh").await });
        }
    }

    /// The server hears first of what the user did last, if it is there. A file
    /// gets more time.
    async fn stop(self) {
        let Tasks { shared, calls, state } = &*self.tasks;
        calls[HAND_OVER].notify_one();
        let start = Instant::now();
        while state.borrow().noted.is_none() {
            let queued = shared.store().queued().unwrap_or_default();
            let has_files = |order: &Order| order.command["write"]["files"][0].is_object();
            let most = if queued.iter().any(has_files) { 60 } else { 10 };
            if queued.is_empty() || start.elapsed() > Duration::from_secs(most) {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
        let State { heard, noted, .. } = &*state.borrow();
        if let Err(error) = shared.store().heard(*heard, noted.as_ref()) {
            error!("{error}");
        }
    }
}
