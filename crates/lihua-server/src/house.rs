use std::{
    collections::HashMap,
    fs,
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::Duration,
};

use axum::http::{HeaderMap, header::AUTHORIZATION};
use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};
use lihua_core::{Result, Server, Store, ids, now};
use lihua_sync::{
    Key, Machine, SignIn, check, keep_account,
    protocol::{Code, Enter, Who},
    providers,
};
use tokio::sync::{Mutex, Semaphore, watch};
use tracing::{error, warn};

use crate::{
    Options,
    desk::{Desk, away},
    failure::Failure,
    home::Home,
    people::{Bearer, Invitation, Pass, People, Whose},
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
    /// Whether new people need no invitation.
    pub open: bool,
    pub machine: Machine,
    pub people: Desk<People>,
    homes: RwLock<HashMap<String, Arc<Home>>>,
    /// Held while somebody comes in with a mailbox: two devices of somebody
    /// new are one person.
    door: Mutex<()>,
    /// How often each mailbox was tried. Mail services lock out a server that
    /// brings them many wrong passwords.
    tries: DefaultKeyedRateLimiter<(String, String)>,
    /// So many try a mailbox at the same time.
    checks: Semaphore,
    /// Says that the server is about to stop.
    pub closing: watch::Sender<bool>,
}

impl House {
    pub fn open(options: &Options) -> Result<Arc<House>> {
        let Options { dir, key, open, anywhere, keep_days } = options;
        make_dir(dir)?;
        let key = Arc::new(Key::at(&key.clone().unwrap_or_else(|| dir.join("key")))?);
        let machine = Machine::Serving { key, anywhere: *anywhere, keep_days: *keep_days };
        let mut people = People::open(dir)?;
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
                |home: Arc<Home>| if settled { home.look_after(&machine).map(|()| home) } else { Ok(home) };
            match home.and_then(looked_after) {
                Ok(home) => _ = homes.insert(id, home),
                // The others have nothing to do with it.
                Err(error) => error!(id, "this person's mail does not open: {error}"),
            }
        }
        let quota = Quota::with_period(Duration::from_secs(30)).expect("some time");
        Ok(Arc::new(House {
            dir: dir.clone(),
            open: *open,
            machine,
            people: Desk::new(people),
            homes: RwLock::new(homes),
            door: Mutex::default(),
            tries: RateLimiter::keyed(quota.allow_burst(NonZeroU32::new(10).expect("some tries"))),
            checks: Semaphore::new(16),
            closing: watch::Sender::new(false),
        }))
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
    pub async fn sign_in(&self, enter: Enter) -> Result<String, Failure> {
        let Enter { email, name, password, server, code, device, moving, who } = enter;
        if moving.is_some_and(|schema| schema != Store::SCHEMA) {
            return Err(Failure::OtherVersion);
        }
        let email = email.trim().to_lowercase();
        // One mailbox is one person, whatever their devices know about it.
        let server = providers::for_email(&email).and_then(|provider| provider.server).or(server);
        let server = server.ok_or_else(|| Failure::Refused(format!("say which servers {email} is at")))?;
        self.may_try(&server)?;
        let at = (server.imap.host.clone(), server.username.clone());
        let (given, mailbox) = (code.clone(), at.clone());
        let (whose, invited) = self
            .people
            .with(move |people| {
                let invited = given.map_or(Ok(None), |code| people.pass(&code))? == Some(Pass::Invitation);
                Ok((people.whose(&mailbox.0, &mailbox.1)?, invited))
            })
            .await?;
        // Without a word to the mail server: nobody tries passwords through
        // here who has no business here.
        let is_new = whose == Whose::Nobodys || whose == Whose::Shut && who == Who::New;
        if is_new && !self.open && !invited {
            return Err(if code.is_some() { Failure::WrongCode } else { Failure::Uninvited });
        }
        let account = SignIn { id: None, email, name, password, server };
        let machine = self.machine.clone();
        let account = {
            let _turn = self.checks.acquire().await;
            away(move || check(&account.server, &account.password, &machine).map(|()| account).map_err(Failure::Mail))
                .await?
        };

        let _door = self.door.lock().await;
        let mut invitation = Invitation::of(code.as_deref());
        match self.people.with(move |people| people.whose(&at.0, &at.1)).await? {
            Whose::Theirs(person) => {
                let (home, id) = (self.home(&person)?, person.clone());
                match self.people.with(move |people| people.invitation(&id)).await? {
                    None if moving.is_some() => return Err(Failure::LivesHere),
                    None => {
                        self.keep(&home, account).await?;
                        return self.people.with(move |people| people.let_in(&person, false, &device)).await;
                    }
                    // Their mail never got here. They begin anew.
                    Some(theirs) => invitation = theirs,
                }
                self.move_out(&home).await?;
            }
            Whose::Shut if moving.is_some() => return Err(Failure::LivesHere),
            Whose::Shut if who != Who::New => return Err(Failure::Shut),
            Whose::Nobodys if who == Who::Known => return Err(Failure::Stranger),
            Whose::Shut | Whose::Nobodys => {}
        }
        let id = ids::fresh("per");
        let dir = self.dir.join("people").join(&id);
        let home = away(move || Ok(Home::open(&id, dir)?)).await?;
        self.homes.write().unwrap().insert(home.id.clone(), home.clone());
        let token = async {
            let token = self.move_in(&home, account, invitation, device).await?;
            if moving.is_none() {
                self.settle(&home).await?;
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

    /// Lets somebody new into a home that was made for them.
    async fn move_in(
        &self,
        home: &Home,
        account: SignIn,
        invitation: Invitation,
        device: String,
    ) -> Result<String, Failure> {
        self.keep(home, account).await?;
        let accounts = home.store.with(|store| store.accounts()).await?;
        let person = home.id.clone();
        self.people
            .with(move |people| {
                people.move_in(&person, &invitation)?;
                people.identify(&person, &accounts)?;
                people.let_in(&person, false, &device)
            })
            .await
    }

    /// Looks after somebody's mail from now on, since all of it is here.
    pub async fn settle(&self, home: &Arc<Home>) -> Result<(), Failure> {
        let person = home.id.clone();
        self.people.with(move |people| people.settle(&person)).await?;
        // The accounts of a computer brought their own ids.
        self.identify(home).await?;
        let (home, machine) = (home.clone(), self.machine.clone());
        away(move || Ok(home.look_after(&machine)?)).await
    }

    /// Keeps an account whose password was tried, with that password.
    async fn keep(&self, home: &Home, mut account: SignIn) -> Result<(), Failure> {
        let machine = self.machine.clone();
        let kept = home.store.with(move |store| {
            let same = store.accounts()?.into_iter().find(|known| known.email == account.email);
            account.id = same.map(|same| same.id);
            Ok(keep_account(store, &machine, &account)?)
        });
        kept.await?;
        home.changed();
        home.refresh();
        Ok(())
    }

    /// Whether a password may be tried at a server now.
    pub fn may_try(&self, server: &Server) -> Result<(), Failure> {
        self.tries.retain_recent();
        let mailbox = (server.imap.host.to_lowercase(), server.username.to_lowercase());
        self.tries.check_key(&mailbox).map_err(|_| Failure::Slower)
    }

    /// After somebody's accounts have changed: only those that are left sign them
    /// in. Whoever gets an address after them does not get their mail.
    pub async fn identify(&self, home: &Home) -> Result<(), Failure> {
        let accounts = home.store.with(|store| store.accounts()).await?;
        let person = home.id.clone();
        self.people.with(move |people| people.identify(&person, &accounts)).await
    }

    /// Makes a code for another device of somebody.
    pub async fn code(&self, person: &str) -> Result<Code, Failure> {
        let pass = Pass::Device(person.to_owned());
        let (code, until) = self.people.with(move |people| people.new_code(&pass, PAIRING)).await?;
        Ok(Code { code, until })
    }

    /// Lets a device in with such a code, and gives a token for it.
    pub async fn pair(&self, code: String, device: String) -> Result<String, Failure> {
        let token = self.people.with(move |people| match people.pass(&code)? {
            Some(Pass::Device(person)) => {
                people.use_up(&code)?;
                people.let_in(&person, false, &device).map(Some)
            }
            Some(Pass::Invitation) | None => Ok(None),
        });
        token.await?.ok_or(Failure::WrongCode)
    }

    /// Deletes somebody's mail here and everything else about them.
    pub async fn move_out(&self, home: &Home) -> Result<(), Failure> {
        let person = home.id.clone();
        self.people.with(move |people| people.move_out(&person)).await?;
        self.homes.write().unwrap().remove(&home.id);
        let (engine, dir) = (home.stop(), home.dir.clone());
        home.store.close().await;
        away(move || {
            engine.map(|engine| engine.join());
            Ok(fs::remove_dir_all(dir)?)
        })
        .await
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
