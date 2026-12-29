//! Accounts come and go: with a password that their servers take, and with
//! nothing left of it afterwards.

use lihua_core::{
    Problem, Server, Store,
    store::{Actor, Command},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, json};

use crate::{
    Error, Machine, Result, block_on, follow::with_server, imap::Imap, microsoft, order, protocol::Added,
    service::Service, smtp::Smtp,
};

/// What it takes to sign in to an account.
#[derive(Deserialize, Serialize)]
pub struct SignIn {
    /// The account to sign in to again, or none for a new one.
    pub id: Option<String>,
    pub email: String,
    pub name: String,
    /// Or what Microsoft gave in its place.
    pub password: String,
    pub server: Server,
}

/// Signs in to see whether these settings work. Gives what is to be kept of them:
/// Microsoft gives a new token each time, and says itself whose it is.
pub fn check(new: SignIn, machine: &Machine) -> Result<SignIn, Problem> {
    let on = |side, error| Problem { text: format!("{side} mail: {error}"), ..Problem::from(&error) };
    block_on(async {
        let Server::Hosts(hosts) = &new.server else {
            return microsoft::check(new).await.map_err(|error| Problem::from(&error));
        };
        Imap::connect(hosts, &new.password, machine).await.map_err(|e| on("incoming", e))?.leave().await;
        Smtp::connect(hosts, &new.password, machine).await.map_err(|e| on("outgoing", e))?.quit().await;
        Ok(new)
    })
}

/// Tries the password, and keeps the account when both servers take it. Gives
/// its id. Of a copy, the server does this.
pub fn sign_in(store: &mut Store, machine: &Machine, new: SignIn) -> Result<String, Problem> {
    let there = with_server(store, async |follower| {
        let Added { id, at } = follower.remote.errand("v1/accounts", &new).await?;
        follower.reach(at).await;
        Ok(id)
    });
    if let Some(id) = there.map_err(|error| Problem::from(&error))? {
        return Ok(id);
    }
    keep_account(store, machine, &check(new, machine)?).map_err(|error| Problem::from(&error))
}

/// Keeps an account whose password was tried. An engine that is waiting
/// because the server refused the old one tries again on
/// [`crate::Engine::refresh`].
pub fn keep_account(store: &mut Store, machine: &Machine, new: &SignIn) -> Result<String> {
    let me = &Actor::User;
    let account = match &new.id {
        Some(id) => {
            // A password is for one mailbox. On Microsoft's page one may be anybody.
            if let (Some(Server::Microsoft { microsoft: known }), Server::Microsoft { microsoft }) =
                (store.account(id)?.server, &new.server)
                && known != *microsoft
            {
                return Err(Error::SomebodyElse(new.email.clone()));
            }
            let change = Map::from_iter([("server".to_owned(), json!(new.server))]);
            store.order::<()>(me, Command::UpdateAccount { id: id.clone(), change })?;
            store.account(id)?
        }
        None => store.add_account(&new.email, &new.name, &new.email, Some(new.server.clone()))?,
    };
    let kept = machine.keep_password(store, &account, &new.password);
    if kept.is_err() && new.id.is_none() {
        store.order::<()>(me, Command::RemoveAccount { id: account.id.clone() })?;
    }
    kept.map(|()| account.id)
}

/// Forgets an account, its password and its mail.
pub fn remove_account(store: &mut Store, machine: &Machine, id: &str) -> Result<()> {
    if store.followed()?.is_none() {
        machine.forget_password(&store.account(id)?)?;
    }
    order(store, &Actor::User, Command::RemoveAccount { id: id.to_owned() })
}
