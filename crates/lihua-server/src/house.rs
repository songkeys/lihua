use std::{
    collections::HashMap,
    fs, iter,
    net::IpAddr,
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::Duration,
};

use axum::http::{HeaderMap, header::AUTHORIZATION};
use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};
use lihua_core::{Event, Result, Server, Store, ids, now};
use lihua_sync::{
    Key, Machine, SignIn, check, keep_account,
    protocol::{Code, Enter, Entered, Who},
    providers,
};
use tokio::{
    sync::{Mutex, MutexGuard, Semaphore, mpsc, watch},
    time::sleep,
};
use tracing::{error, warn};

use crate::{
    Options,
    desk::{Desk, away},
    failure::Failure,
    home::Home,
    people::{Bearer, Invitation, Pass, People, Whose, mailbox},
    ringer::Ringer,
};

/// How long somebody has for typing a code on their other device.
const PAIRING: i64 = 10 * 60_000;
const INVITATION: i64 = 7 * DAY;
/// After how long nobody waits any more for mail that was on its way here from
/// somebody's computer. It is still there.
const LOST: i64 = 30 * DAY;
const DAY: i64 = 24 * 3_600_000;

/// Everybody who lives on this server.
pub struct House {
    dir: PathBuf,
    /// For how many people there is room without an invitation.
    room: usize,
    pub machine: Machine,
    pub people: Desk<People>,
    homes: RwLock<HashMap<String, Arc<Home>>>,
    /// Held by whoever settles who comes in with which mailbox: two devices of
    /// somebody new are one person.
    pub door: Mutex<()>,
    /// How often each mailbox was tried. Mail services lock out a server that
    /// brings them many wrong passwords.
    tries: DefaultKeyedRateLimiter<[String; 2]>,
    /// How often somebody has come to the door from each address. With a list of
    /// other people's mailboxes and passwords they would try each only once.
    visits: DefaultKeyedRateLimiter<IpAddr>,
    /// How often this one has called iPhones for each other server.
    knocks: DefaultKeyedRateLimiter<IpAddr>,
    /// So many try a mailbox at the same time.
    checks: Semaphore,
    pub ringer: Ringer,
    /// For what there is to tell, with the ids of those whose phones are to be called,
    calls: mpsc::UnboundedSender<(String, Event)>,
    /// and for whoever does that.
    called: Mutex<mpsc::UnboundedReceiver<(String, Event)>>,
    /// Says that the server is about to stop.
    pub closing: watch::Sender<bool>,
}

impl House {
    pub fn open(options: &Options) -> Result<Arc<House>> {
        let Options { dir, key, room, anywhere, keep_days, iphones } = options;
        make_dir(dir)?;
        let key = Arc::new(Key::at(&key.clone().unwrap_or_else(|| dir.join("key")))?);
        let machine = Machine::Serving { key, anywhere: *anywhere, keep_days: *keep_days };
        let mut people = People::open(dir)?;
        let ringer = Ringer::new(&people.ringer(Ringer::make)?, *anywhere, iphones)?;
        let (calls, called) = mpsc::unbounded_channel();
        for id in people.lost(now() - LOST)? {
            people.move_out(&id)?;
            fs::remove_dir_all(dir.join("people").join(&id))?;
        }
        let (everybody, mut homes) = (people.all()?, HashMap::new());
        for folder in fs::read_dir(dir.join("people")).into_iter().flatten().flatten() {
            if !everybody.iter().any(|(id, _)| **id == *folder.file_name()) {
                warn!("nobody lives in {}", folder.path().display());
            }
        }
        for (id, settled) in everybody {
            let home = Home::open(&id, dir.join("people").join(&id));
            let looked_after =
                |home: Arc<Home>| if settled { home.look_after(&machine, &calls).map(|()| home) } else { Ok(home) };
            match home.and_then(looked_after) {
                Ok(home) => _ = homes.insert(id, home),
                // The others have nothing to do with it.
                Err(error) => error!(id, "this person's mail does not open: {error}"),
            }
        }
        // So often at once, and then once in so many seconds.
        let quota = |times, seconds| {
            let slowly = Quota::with_period(Duration::from_secs(seconds)).expect("some time");
            slowly.allow_burst(NonZeroU32::new(times).expect("some times"))
        };
        Ok(Arc::new(House {
            dir: dir.clone(),
            room: *room,
            machine,
            people: Desk::new(people),
            homes: RwLock::new(homes),
            door: Mutex::default(),
            tries: RateLimiter::keyed(quota(10, 30)),
            visits: RateLimiter::keyed(quota(50, 60)),
            knocks: RateLimiter::keyed(quota(200, 2)),
            checks: Semaphore::new(16),
            ringer,
            calls,
            called: Mutex::new(called),
            closing: watch::Sender::new(false),
        }))
    }

    /// Whether somebody new needs no invitation.
    pub fn is_open(&self) -> bool {
        self.homes.read().unwrap().len() < self.room
    }

    pub fn is_empty(&self) -> bool {
        self.homes.read().unwrap().is_empty()
    }

    /// Who a request comes from, by the token it brings.
    pub async fn who(&self, headers: &HeaderMap) -> Result<(Bearer, Arc<Home>), Failure> {
        let brought = headers.get(AUTHORIZATION).and_then(|value| value.to_str().ok()?.split_once(' '));
        let token = brought.filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer")).map(|(_, token)| token.trim());
        let token = token.ok_or(Failure::NoToken)?.to_owned();
        let bearer = self.people.with(move |people| people.who(&token)).await?.ok_or(Failure::NoToken)?;
        let home = self.home(&bearer.person)?;
        Ok((bearer, home))
    }

    fn home(&self, person: &str) -> Result<Arc<Home>, Failure> {
        let home = self.homes.read().unwrap().get(person).cloned();
        home.ok_or_else(|| Failure::Ours(format!("the mail of {person} is not open")))
    }

    /// Lets in whoever has the password of a mailbox: the person who signs in
    /// with it, or somebody new. Gives a token for their device.
    pub async fn sign_in(&self, enter: Enter) -> Result<Entered, Failure> {
        let Enter { email, name, password, server, code, device, moving, who } = enter;
        if moving.is_some_and(|schema| schema != Store::SCHEMA) {
            return Err(Failure::OtherVersion);
        }
        let email = email.trim().to_lowercase();
        // One mailbox is one person, whatever their devices know about it. What Microsoft
        // has given them is for nobody else.
        let server = match server {
            Some(server @ Server::Microsoft { .. }) => Some(server),
            server => providers::for_email(&email).and_then(|it| it.hosts).map(Server::Hosts).or(server),
        };
        let server = server.ok_or_else(|| Failure::Refused(format!("say which servers {email} is at")))?;
        self.may_try(&server)?;
        // Without a word to the mail server: nobody tries passwords through
        // here who has no business here.
        self.whose(&server, code.as_deref()).await?;
        let account = self.check(SignIn { id: None, email, name, password, server }).await?;

        let door = self.door.lock().await;
        let mut invitation = Invitation::of(code.as_deref());
        match self.whose(&account.server, code.as_deref()).await? {
            Whose::Theirs { person, account: known } => {
                let (home, id) = (self.home(&person)?, person.clone());
                match self.people.with(move |people| people.invitation(&id)).await? {
                    None if moving.is_some() => return Err(Failure::LivesHere),
                    None => {
                        // Only the password may be new. By what address and servers this device came
                        // is no reason to change those that all of them use.
                        let id = known.clone();
                        let theirs = home.store.with(move |store| store.account(&id)).await?;
                        let server = theirs.server.unwrap_or(account.server);
                        self.keep(&home, SignIn { id: Some(known), server, ..account }, &door).await?;
                        return self.people.with(move |people| people.let_in(&person, &device)).await;
                    }
                    // It may still be on its way from a computer, and only they can say whether it is not.
                    Some(_) if moving.is_none() && who != Who::New => return Err(Failure::Stranger),
                    // Their mail never got here. They begin anew.
                    Some(theirs) => invitation = theirs,
                }
                self.move_out(&home).await?;
            }
            Whose::Shut if who != Who::New => return Err(Failure::Shut),
            Whose::Nobodys if who == Who::Known => return Err(Failure::Stranger),
            Whose::Shut | Whose::Nobodys => {}
        }
        let id = ids::fresh("per");
        let dir = self.dir.join("people").join(&id);
        let home = away(move || Ok(Home::open(&id, dir)?)).await?;
        self.homes.write().unwrap().insert(home.id.clone(), home.clone());
        let token = async {
            let token = self.move_in(&home, account, invitation, device, &door).await?;
            if moving.is_none() {
                self.settle(&home, &door).await?;
            }
            Ok(token)
        };
        match token.await {
            Ok(token) => Ok(token),
            Err(failure) => {
                self.move_out(&home).await?;
                Err(failure)
            }
        }
    }

    /// Whose a mailbox is that somebody comes with. Where new people need an
    /// invitation, whoever has none hears just that, unless it signs somebody in.
    async fn whose(&self, server: &Server, code: Option<&str>) -> Result<Whose, Failure> {
        let (server, given) = (server.clone(), code.map(str::to_owned));
        let look = move |people: &mut People| {
            let invited = given.map_or(Ok(None), |code| people.pass(&code))? == Some(Pass::Invitation);
            Ok((people.whose(&server)?, invited))
        };
        match self.people.with(look).await? {
            (whose @ Whose::Theirs { .. }, _) => Ok(whose),
            (whose, invited) if invited || self.is_open() => Ok(whose),
            _ => Err(if code.is_some() { Failure::WrongCode } else { Failure::Uninvited }),
        }
    }

    /// Lets somebody new into a home that was made for them.
    async fn move_in(
        &self,
        home: &Home,
        account: SignIn,
        invitation: Invitation,
        device: String,
        door: &MutexGuard<'_, ()>,
    ) -> Result<Entered, Failure> {
        self.keep(home, account, door).await?;
        let accounts = home.store.with(|store| store.accounts()).await?;
        let person = home.id.clone();
        self.people
            .with(move |people| {
                people.move_in(&person, &invitation)?;
                people.identify(&person, &accounts)?;
                people.let_in(&person, &device)
            })
            .await
    }

    /// Looks after somebody's mail from now on, since all of it is here.
    pub async fn settle(&self, home: &Arc<Home>, door: &MutexGuard<'_, ()>) -> Result<(), Failure> {
        let person = home.id.clone();
        self.people.with(move |people| people.settle(&person)).await?;
        // The accounts of a computer brought their own ids.
        self.identify(home, door).await?;
        let (home, machine, calls) = (home.clone(), self.machine.clone(), self.calls.clone());
        away(move || Ok(home.look_after(&machine, &calls)?)).await
    }

    /// Calls the phones of whoever there is something to tell, and never ends.
    pub async fn call_phones(self: &Arc<Self>) {
        let mut called = self.called.lock().await;
        while let Some(first) = called.recv().await {
            // One call will do for what comes together.
            sleep(Duration::from_secs(1)).await;
            let mut all = HashMap::<_, Vec<_>>::new();
            for (person, event) in iter::once(first).chain(iter::from_fn(|| called.try_recv().ok())) {
                all.entry(person).or_default().push(event);
            }
            for (person, events) in all {
                if let Err(failure) = self.call(person, events).await {
                    error!("somebody's phones are not called: {failure:?}");
                }
            }
        }
    }

    /// Calls somebody's phones for what still waits there.
    async fn call(self: &Arc<Self>, person: String, events: Vec<Event>) -> Result<(), Failure> {
        let home = self.home(&person)?;
        let bells = self.people.with(move |people| people.bells(&person)).await?;
        if bells.is_empty() {
            return Ok(());
        }
        let waiting = home.store.with(move |store| store.waiting(&events)).await?;
        for bell in bells.into_iter().filter(|_| !waiting.is_empty()) {
            let (house, waiting) = (self.clone(), waiting.clone());
            tokio::spawn(async move {
                if !house.ringer.ring(&bell, &waiting).await {
                    let _ = house.people.with(move |people| people.take_down(&bell)).await;
                }
            });
        }
        Ok(())
    }

    /// Tries the password of an account at its servers. Gives the account as it is to
    /// be kept.
    pub async fn check(&self, account: SignIn) -> Result<SignIn, Failure> {
        let machine = self.machine.clone();
        let _turn = self.checks.acquire().await;
        away(move || check(account, &machine).map_err(Failure::Mail)).await
    }

    /// Keeps an account whose password was tried, with that password: the one that
    /// is meant, or that has the address already, or a new one. Gives its id.
    pub async fn keep(&self, home: &Home, mut account: SignIn, _door: &MutexGuard<'_, ()>) -> Result<String, Failure> {
        if account.id.is_none() {
            let email = account.email.trim().to_lowercase();
            let accounts = home.store.with(|store| store.accounts()).await?;
            account.id = accounts.into_iter().find(|known| known.email == email).map(|known| known.id);
        }
        let (person, id, server) = (home.id.clone(), account.id.clone(), account.server.clone());
        if self.people.with(move |people| people.shuts_out(&person, id.as_deref(), &server)).await? {
            let why = "somebody else signs in with this mailbox, so first you need one of your own that signs you in";
            return Err(Failure::Refused(why.into()));
        }
        let machine = self.machine.clone();
        let id = home.store.with(move |store| Ok(keep_account(store, &machine, &account)?)).await?;
        home.changed();
        home.refresh();
        Ok(id)
    }

    /// Whether somebody may come to the door from there now.
    pub fn may_come(&self, from: IpAddr) -> Result<(), Failure> {
        self.visits.retain_recent();
        self.visits.check_key(&from).map_err(|_| Failure::Slower)
    }

    /// Whether the server there may have an iPhone called now.
    pub fn may_knock(&self, from: IpAddr) -> Result<(), Failure> {
        self.knocks.retain_recent();
        self.knocks.check_key(&from).map_err(|_| Failure::Slower)
    }

    /// Whether a password may be tried at a server now.
    pub fn may_try(&self, server: &Server) -> Result<(), Failure> {
        self.tries.retain_recent();
        self.tries.check_key(&mailbox(server)).map_err(|_| Failure::Slower)
    }

    /// After somebody's accounts have changed: settles which of those that are
    /// left sign them in, here and in their store. Whoever gets an address after
    /// them does not get their mail. Gives the number of the last change.
    pub async fn identify(&self, home: &Home, _door: &MutexGuard<'_, ()>) -> Result<i64, Failure> {
        let accounts = home.store.with(|store| store.accounts()).await?;
        let person = home.id.clone();
        let doors = self.people.with(move |people| people.identify(&person, &accounts)).await?;
        let note = move |store: &mut Store| {
            store.sign_in_with(&doors)?;
            store.last_change()
        };
        let at = home.store.with(note).await?;
        home.changed();
        Ok(at)
    }

    /// Makes a code for another device of somebody.
    pub async fn code(&self, person: &str) -> Result<Code, Failure> {
        let pass = Pass::Device(person.to_owned());
        let (code, until) = self.people.with(move |people| people.new_code(&pass, PAIRING)).await?;
        Ok(Code { code, until })
    }

    /// Lets a device in with such a code, and gives a token for it.
    pub async fn pair(&self, code: String, device: String) -> Result<Entered, Failure> {
        let token = self.people.with(move |people| match people.pass(&code)? {
            Some(Pass::Device(person)) => {
                people.use_up(&code)?;
                people.let_in(&person, &device).map(Some)
            }
            Some(Pass::Invitation) | None => Ok(None),
        });
        token.await?.ok_or(Failure::WrongCode)
    }

    /// Deletes somebody's mail here and everything else about them. Should the server
    /// stop before that, they are still there and can ask for it again.
    pub async fn move_out(&self, home: &Home) -> Result<(), Failure> {
        self.homes.write().unwrap().remove(&home.id);
        let (person, dir, engine) = (home.id.clone(), home.dir.clone(), home.stop());
        home.close().await;
        away(move || Ok(engine.map(|engine| engine.join()))).await?;
        // In one go, so that nobody is left who has no mail.
        let delete = move |people: &mut People| {
            let deleted = fs::remove_dir_all(dir);
            people.move_out(&person)?;
            Ok(deleted?)
        };
        self.people.with(delete).await
    }

    /// Stops every engine, all at the same time.
    pub async fn stop(&self) {
        let engines: Vec<_> = self.homes.read().unwrap().values().filter_map(|home| home.stop()).collect();
        let _ = away(move || Ok(engines.into_iter().for_each(|engine| _ = engine.join()))).await;
    }
}

pub fn invite(dir: &Path) -> Result<Code> {
    make_dir(dir)?;
    let (code, until) = People::open(dir)?.new_code(&Pass::Invitation, INVITATION)?;
    Ok(Code { code, until })
}

/// Makes the folder of a server, for the user it runs as and nobody else.
fn make_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}
