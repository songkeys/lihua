//! The accounts' passwords, in the system's keychain.

use keyring_core::{Entry, get_default_store};

use crate::net::{Error, Result};

const SERVICE: &str = "Lihua";

fn entry(account_id: &str) -> Result<Entry> {
    // The first use sets up the system's keychain, unless passwords have another place already.
    if get_default_store().is_none()
        && let Err(e) = keyring::Entry::store_status()
    {
        return Err(Error::Keychain(e.to_string()));
    }
    Entry::new(SERVICE, account_id).map_err(|e| Error::Keychain(e.to_string()))
}

pub fn get(account_id: &str) -> Result<Option<String>> {
    match entry(account_id)?.get_password() {
        Ok(password) => Ok(Some(password)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(Error::Keychain(e.to_string())),
    }
}

/// Keeps an account's password. An engine that is waiting because the server
/// refused the old one tries again on [`crate::Engine::refresh`].
pub fn set(account_id: &str, password: &str) -> Result<()> {
    entry(account_id)?.set_password(password).map_err(|e| Error::Keychain(e.to_string()))
}

/// Forgets an account's password, if there is one.
pub fn delete(account_id: &str) -> Result<()> {
    match entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(e) => Err(Error::Keychain(e.to_string())),
    }
}
