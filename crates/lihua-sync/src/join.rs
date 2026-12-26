//! How a computer comes to follow a server, whom else it can let in there, and
//! how it stops.

use std::{fs::File, path::Path, rc::Rc};

use lihua_core::{Error as Refusal, ProblemKind, Store, store::Link};
use reqwest::Method;

use crate::{
    Error, Machine, Result, Shared, block_on,
    follow::Follower,
    own,
    protocol::{About, Code, Enter, Entered, Join, NewAgent, Token, Tokens},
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

/// What this machine is called, for the user to know it by.
pub fn device() -> String {
    whoami::devicename().unwrap_or_default()
}

/// What the user of this machine is called, to go under their letters.
pub fn user() -> String {
    whoami::realname().unwrap_or_default()
}

fn guest(server: &str) -> Result<Remote> {
    Remote::new(&Link { server: server.to_owned(), token: String::new() })
}

fn follow(dir: &Path, server: &str, come_in: impl AsyncFnOnce(&Remote) -> Result<Entered>) -> Result<()> {
    let mut store = Store::open(dir)?;
    // A code is good for one time only.
    store.may_follow()?;
    // Whoever works with the store as one of its own does not hear that it is a
    // copy now.
    let _lock = if store.followed()?.is_none() { Some(alone(dir)?) } else { None };
    let server = guest(server)?;
    let Entered { token } = block_on(come_in(&server))?;
    Ok(store.follow(&Link { server: server.address(), token })?)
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
/// none of the devices.
pub fn let_agent_in(dir: &Path, name: &str) -> Result<String> {
    let agent = NewAgent { name: name.to_owned() };
    ask(dir, async |server| Ok(server.post::<Entered>("v1/tokens", &agent).await?.token))
}

/// Takes the token with this id away from a device or an agent.
pub fn revoke(dir: &Path, id: &str) -> Result<()> {
    ask(dir, async |server| server.tell(Method::DELETE, &format!("v1/tokens/{id}")).await)
}

/// Has the server delete everything it has of somebody. Their devices keep
/// their copies until they [`leave`].
pub fn move_out(dir: &Path) -> Result<()> {
    ask(dir, async |server| server.tell(Method::DELETE, "v1/person").await)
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
