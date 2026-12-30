//! The accounts' passwords, in the system's keychain.

use keyring_core::{Entry, get_default_store};
#[cfg(target_os = "linux")]
use secret_service::{EncryptionType, blocking::SecretService};

use crate::net::{Error, Result};

const SERVICE: &str = "Lihua";

fn entry(account_id: &str) -> Result<Entry> {
    // The first use sets up the system's keychain, unless passwords have another place already.
    if get_default_store().is_none() {
        set_up()?;
    }
    // An iPhone would hand it out only while it is unlocked, but mail comes in while it lies on the table as well.
    #[cfg(target_os = "ios")]
    let entry = Entry::new_with_modifiers(SERVICE, account_id, &[("access-policy", "after-first-unlock")].into());
    #[cfg(not(target_os = "ios"))]
    let entry = Entry::new(SERVICE, account_id);
    entry.map_err(|e| Error::Keychain(e.to_string()))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn set_up() -> Result<()> {
    #[cfg(target_os = "linux")]
    first_keyring().map_err(|e| Error::Keychain(e.to_string()))?;
    keyring::Entry::store_status().as_ref().map_err(|e| Error::Keychain(e.to_string())).copied()
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn set_up() -> Result<()> {
    #[cfg(target_os = "android")]
    use android_native_keyring_store::Store;
    #[cfg(target_os = "ios")]
    use apple_native_keyring_store::protected::Store;
    keyring_core::set_default_store(Store::new().map_err(|e| Error::Keychain(e.to_string()))?);
    Ok(())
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
    match entry(account_id)?.get_secret() {
        Ok(password) => Ok(Some(String::from_utf8(password).map_err(|e| Error::Keychain(e.to_string()))?)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(Error::Keychain(e.to_string())),
    }
}

/// As bytes, for Windows has room for no more than 2,560. Text would take two for
/// each letter, and what Microsoft gives instead of a password is long.
pub fn set(account_id: &str, password: &str) -> Result<()> {
    entry(account_id)?.set_secret(password.as_bytes()).map_err(|e| Error::Keychain(e.to_string()))
}

pub fn delete(account_id: &str) -> Result<()> {
    match entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(e) => Err(Error::Keychain(e.to_string())),
    }
}
