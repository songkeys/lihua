//! The accounts' passwords, in the system's keychain.

use keyring_core::{Entry, get_default_store};
#[cfg(target_os = "linux")]
use secret_service::{EncryptionType, blocking::SecretService};

use crate::net::{Error, Result};

const SERVICE: &str = "Lihua";

fn entry(account_id: &str) -> Result<Entry> {
    // The first use sets up the system's keychain, unless passwords have another place already.
    if get_default_store().is_none() {
        #[cfg(target_os = "linux")]
        first_keyring().map_err(|e| Error::Keychain(e.to_string()))?;
        if let Err(e) = keyring::Entry::store_status() {
            return Err(Error::Keychain(e.to_string()));
        }
    }
    Entry::new(SERVICE, account_id).map_err(|e| Error::Keychain(e.to_string()))
}

/// Makes the user's keyring if there is none. Most have one since they first
/// logged in with a password. For the others it is up to the first app that
/// needs one, and the system has them choose a password for it.
#[cfg(target_os = "linux")]
fn first_keyring() -> Result<(), secret_service::Error> {
    let keyrings = SecretService::connect(EncryptionType::Plain)?;
    match keyrings.get_default_collection() {
        Err(secret_service::Error::NoResult) => keyrings.create_collection("Default keyring", "default").map(drop),
        found => found.map(drop),
    }
}

pub fn get(account_id: &str) -> Result<Option<String>> {
    match entry(account_id)?.get_password() {
        Ok(password) => Ok(Some(password)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(Error::Keychain(e.to_string())),
    }
}

pub fn set(account_id: &str, password: &str) -> Result<()> {
    entry(account_id)?.set_password(password).map_err(|e| Error::Keychain(e.to_string()))
}

pub fn delete(account_id: &str) -> Result<()> {
    match entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(e) => Err(Error::Keychain(e.to_string())),
    }
}
