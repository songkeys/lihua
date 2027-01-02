//! How a computer comes to follow a server, whom else it can let in there, and
//! how it stops.

use std::{fs::File, path::Path, rc::Rc, time::Duration};

use lihua_core::{Account, Error as Refusal, Event, Level, Problem, ProblemKind, Store, store::Link};
use reqwest::Method;
use tracing::warn;

use crate::{
    Error, Machine, Result, Shared, SignIn, block_on, flush,
    follow::{Follower, with_server},
    keychain,
    names::device,
    outbox, own,
    protocol::{About, Added, AgentToken, Bell, Code, Enter, Entered, Join, NewAgent, Ringer, Token, Tokens, Who},
    remote::Remote,
};

/// The address of a server as it is kept, and what the server says of itself.
pub fn about(server: &str) -> Result<(String, About)> {
    let server = guest(server)?;
    Ok((server.address(), block_on(server.get("v1"))?))
}

/// Makes the store in `dir` the copy of what somebody has on a server, whom the
/// server knows by their mailbox or takes in with it.
pub fn enter(dir: &Path, server: &str, with: &Enter) -> Result<()> {
    follow(dir, server, async |server| server.errand("v1/sign-in", with).await)
}

/// The same with a code from a device that is in there already.
pub fn join(dir: &Path, server: &str, code: &str) -> Result<()> {
    let with = Join { code: code.to_owned(), device: device() };
    follow(dir, server, async |server| server.post("v1/pair", &with).await)
}

/// Moves the mail of this computer to a server, which looks after it from then
/// on: the store in `dir` becomes the copy of what the server has. When that
/// fails, nothing has changed here or there. `tell` hears how far it is.
pub fn move_in(dir: &Path, server: &str, code: Option<String>, who: Who, tell: impl Fn(Event)) -> Result<()> {
    let store = Store::open(dir)?;
    store.may_move()?;
    flush(dir, &Machine::Own, Duration::ZERO)?;
    let _lock = alone(dir)?;
    let accounts = store.accounts()?.into_iter().map(|account| {
        let password = keychain::get(&account.id)?.ok_or(Error::NoPassword)?;
        let server = account.server.ok_or_else(|| Refusal::Refused(format!("{} has no server", account.email)))?;
        Ok((account.id, SignIn { id: None, email: account.email, name: account.name, password, server }))
    });
    let (ids, accounts): (Vec<_>, Vec<_>) = accounts.collect::<Result<Vec<_>>>()?.into_iter().unzip();
    let server = guest(server)?;
    block_on(async {
        let mut accounts = accounts.into_iter().inspect(|account| {
            tell(Event::Moving { account: Some(account.email.clone()), share: 0.0 });
        });
        let first = accounts.next().ok_or_else(|| Refusal::Refused("there is no mail on this computer yet".into()))?;
        let SignIn { email, name, password, server: at, .. } = first;
        let moving = Some(Store::SCHEMA);
        let enter = Enter { email, name, password, server: Some(at), code, device: device(), moving, who };
        let Entered { token, person } = server.errand("v1/sign-in", &enter).await?;
        let link = Link { server: server.address(), token, person };
        let server = Remote::new(&link)?;
        let moved = hand_over(store, &link, &server, accounts, &tell).await;
        // The server looks after the mail once this computer asks what is new.
        // Should it not hear that nothing came of it, it finds out by itself.
        let _ = match &moved {
            Ok(()) => server.changes(None, 0).await.map(drop),
            Err(_) => server.move_out().await,
        };
        moved
    })?;
    for id in ids {
        if let Err(error) = keychain::delete(&id) {
            warn!("a password stays that this computer has no use for any more: {error}");
        }
    }
    Ok(())
}

async fn hand_over(
    store: Store,
    link: &Link,
    server: &Remote,
    accounts: impl Iterator<Item = SignIn>,
    tell: impl Fn(Event),
) -> Result<()> {
    for account in accounts {
        server.errand::<Added>("v1/accounts", &account).await?;
    }
    let of = |account: Account| outbox::waiting(store.dir(), &account.id);
    let unfiled: Vec<_> = store.accounts()?.into_iter().flat_map(of).collect();
    let mut moving = store.moving()?;
    tell(Event::Moving { account: None, share: 0.0 });
    for (id, path) in unfiled {
        if let Some(draft) = moving.unfile(&id)? {
            server.give(&draft, &path).await?;
        }
    }
    for (id, path) in moving.files()? {
        server.give(&id, &path).await?;
    }
    while let Some(rows) = moving.part()? {
        server.give_rows(&rows).await?;
        tell(Event::Moving { account: None, share: moving.share() });
    }
    moving.arrived(link)?;
    Ok(())
}

fn guest(server: &str) -> Result<Remote> {
    Remote::new(&Link { server: server.to_owned(), token: String::new(), person: String::new() })
}

fn follow(dir: &Path, server: &str, come_in: impl AsyncFnOnce(&Remote) -> Result<Entered>) -> Result<()> {
    let mut store = Store::open(dir)?;
    // A code is good for one time only.
    store.may_follow()?;
    let before = store.followed()?;
    // Whoever works with the store as one of its own does not hear that it is a
    // copy now.
    let _lock = if before.is_none() { Some(alone(dir)?) } else { None };
    let server = guest(server)?;
    block_on(async {
        let Entered { token, person } = come_in(&server).await?;
        let link = Link { server: server.address(), token, person };
        // What was done here must not get to anybody else.
        if before.is_some_and(|before| before.person != link.person) {
            let _ = Remote::new(&link)?.tell(Method::DELETE, "v1/tokens/this").await;
            return Err(not_theirs(server.host()));
        }
        Ok(store.follow(&link)?)
    })
}

fn not_theirs(host: &str) -> Error {
    let text = format!(
        "this leads to other mail on {host} than this computer has a copy of; sign in the way you did before, or unlink this computer first"
    );
    Error::Told(Problem { kind: ProblemKind::Stranger, host: Some(host.to_owned()), said: None, text })
}

/// Takes the store for this process, if it can have it.
fn alone(dir: &Path) -> Result<File> {
    own(dir)?.ok_or_else(|| Refusal::Refused("Lihua is open; close it first".into()).into())
}

/// Makes a code that lets another device of the same person in.
pub fn new_code(dir: &Path) -> Result<Code> {
    ask(dir, async |server| server.post("v1/codes", &()).await)
}

/// The devices and agents that the server lets in.
pub fn tokens(dir: &Path) -> Result<Vec<Token>> {
    ask(dir, async |server| Ok(server.get::<Tokens>("v1/tokens").await?.tokens))
}

/// Gives an agent a token of its own: it works on the server then, and needs
/// none of the devices. It may go as far as `level`.
pub fn let_agent_in(dir: &Path, name: &str, level: Level) -> Result<AgentToken> {
    let agent = NewAgent { name: name.to_owned(), level };
    let made = with_server(&Store::open(dir)?, async |follower| {
        let made: AgentToken = follower.remote.post("v1/tokens", &agent).await?;
        follower.reach(made.at).await;
        Ok(made)
    })?;
    Ok(made.ok_or_else(unlinked)?)
}

/// Takes the token with this id away from a device or an agent.
pub fn revoke(dir: &Path, id: &str) -> Result<()> {
    ask(dir, async |server| server.tell(Method::DELETE, &format!("v1/tokens/{id}")).await)
}

/// Has the server call this phone whenever there is something to tell. If it
/// cannot do that yet, `hang` gets a bell for its key. False if there is none to
/// be had.
pub fn hang(dir: &Path, hang: impl FnOnce(&str) -> Option<Bell>) -> Result<bool> {
    ask(dir, async |server| {
        let Ringer { key, hangs } = server.get("v1/bell").await?;
        if hangs {
            return Ok(true);
        }
        let Some(bell) = hang(&key) else { return Ok(false) };
        server.put("v1/bell", &bell).await.map(|()| true)
    })
}

/// Has the server delete everything it has of somebody. Their devices keep
/// their copies until they [`leave`].
pub fn move_out(dir: &Path) -> Result<()> {
    ask(dir, async |server| server.move_out().await)
}

fn ask<T>(dir: &Path, what: impl AsyncFnOnce(&Remote) -> Result<T>) -> Result<T> {
    let link = Store::open(dir)?.followed()?.ok_or_else(unlinked)?;
    let server = Remote::new(&link)?;
    block_on(what(&server))
}

fn unlinked() -> Refusal {
    Refusal::Refused("this computer is linked to no server".into())
}

/// Makes a computer forget its server and all that it has from there. The
/// server hears first of what was done here, and lets go of this device. With
/// `anyway` it need not: what it has not heard of is lost then. Whoever has
/// the store open only to read lets go of it in `let_go`, before it is deleted.
pub fn leave(dir: &Path, anyway: bool, let_go: impl FnOnce()) -> Result<()> {
    let shared = Shared::new(Store::open(dir)?, Machine::Own, |_| {});
    let follower = Follower::of(&shared)?.ok_or_else(unlinked)?;
    let _lock = alone(dir)?;
    let left = block_on(async {
        follower.hand_over().await?;
        match follower.remote.tell(Method::DELETE, "v1/tokens/this").await {
            // It has let go already.
            Err(Error::Told(problem)) if problem.kind == ProblemKind::SignedOut => Ok(()),
            left => left,
        }
    });
    if !anyway {
        left?;
    }
    drop(follower);
    let_go();
    let shared = Rc::into_inner(shared).expect("nobody else works with it any more");
    Ok(shared.store.into_inner().erase()?)
}
