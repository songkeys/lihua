//! How a computer comes to follow a server, and how it stops.

use std::{fs::File, path::Path, rc::Rc};

use lihua_core::{Error as Refusal, ProblemKind, Store, store::Link};
use reqwest::Method;

use crate::{
    Error, Machine, Result, Shared, block_on,
    follow::Follower,
    own,
    protocol::{About, Enter, Entered, Join},
    remote::Remote,
};

/// What the server at this address says of itself.
pub fn about(server: &str) -> Result<About> {
    block_on(async { guest(server)?.get("v1").await })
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

/// Makes a computer forget its server and all that it has from there. The
/// server hears first of what was done here, and lets go of this device. With
/// `anyway` it need not: what it has not heard of is lost then.
pub fn leave(dir: &Path, anyway: bool) -> Result<()> {
    let shared = Shared::new(Store::open(dir)?, Machine::Own, |_| {});
    let Some(follower) = Follower::of(&shared)? else {
        return Err(Refusal::Refused("this computer is linked to no server".into()).into());
    };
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
    let shared = Rc::into_inner(shared).expect("nobody else works with it any more");
    Ok(shared.store.into_inner().erase()?)
}
