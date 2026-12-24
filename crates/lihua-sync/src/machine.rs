//! Where an engine runs, which decides where it keeps passwords and what it
//! may connect to.

use std::{
    fs::{self, File},
    io::{self, Write as _},
    net::IpAddr,
    path::Path,
    sync::{Arc, LazyLock},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Generate, Payload},
};
use ipnet::IpNet;
use lihua_core::{Account, Server, Store, now};
use tokio::task::spawn_blocking;

use crate::{
    Shared, keychain,
    net::{Error, Result},
};

#[derive(Clone)]
pub enum Machine {
    /// The user's own computer. It has a keychain for passwords.
    Own,
    /// A server that works for many people. Their passwords are in their
    /// stores, sealed with a key that is kept somewhere else. It connects to
    /// wherever they say, so the machines beside it are out of its reach unless
    /// it may go `anywhere`. What letters say, and their files, it has for
    /// `keep_days` only. Devices have all of it, and so does the mail server.
    Serving { key: Arc<Key>, anywhere: bool, keep_days: u32 },
}

impl Machine {
    /// Keeps the password of an account, for the servers it has now.
    pub fn keep_password(&self, store: &mut Store, account: &Account, password: &str) -> Result<()> {
        match (self, &account.server) {
            (Machine::Own, _) => keychain::set(&account.id, password),
            (Machine::Serving { key, .. }, Some(server)) => {
                Ok(store.keep_sealed(&account.id, &key.seal(server, password))?)
            }
            (Machine::Serving { .. }, None) => Ok(()),
        }
    }

    /// Forgets the password of an account that is about to be removed.
    pub fn forget_password(&self, account: &Account) -> Result<()> {
        match self {
            // One without a server, as in the sample, has none.
            Machine::Own if account.server.is_some() => keychain::delete(&account.id),
            // On a server it goes with the account.
            _ => Ok(()),
        }
    }

    /// Letters from before then are here without what they say. `None` where all
    /// of it stays.
    pub fn keeps_since(&self) -> Option<i64> {
        match self {
            Machine::Own => None,
            Machine::Serving { keep_days, .. } => Some(now() - i64::from(*keep_days) * 24 * 60 * 60 * 1000),
        }
    }

    pub(crate) fn may_reach(&self, address: IpAddr) -> bool {
        match self {
            Machine::Own => true,
            Machine::Serving { anywhere, .. } => *anywhere || is_public(address),
        }
    }
}

impl Shared {
    /// The keychain is read away from the engine's thread: the system may ask
    /// the user first, and other accounts do not wait for the answer.
    pub async fn password(&self, account: &Account) -> Result<String> {
        let password = match &self.machine {
            Machine::Own => {
                let id = account.id.clone();
                spawn_blocking(move || keychain::get(&id)).await.map_err(|e| Error::Keychain(e.to_string()))??
            }
            Machine::Serving { key, .. } => {
                let sealed = self.store().sealed(&account.id)?;
                account.server.as_ref().zip(sealed).and_then(|(server, sealed)| key.open(server, &sealed))
            }
        };
        password.ok_or(Error::NoPassword)
    }
}

/// What a server seals passwords with. Whoever has the stores without it has
/// no way into a mailbox.
pub struct Key(XChaCha20Poly1305);

impl Key {
    /// Reads the key at `path`, which is made if there is none.
    pub fn at(path: &Path) -> io::Result<Key> {
        let text = match fs::read_to_string(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let made = STANDARD.encode(chacha20poly1305::Key::generate());
                let mut options = File::options();
                #[cfg(unix)]
                std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
                let mut file = options.write(true).create_new(true).open(path)?;
                writeln!(file, "{made}")?;
                file.sync_all()?;
                made
            }
            read => read?,
        };
        let key = STANDARD.decode(text.trim()).ok().and_then(|key| XChaCha20Poly1305::new_from_slice(&key).ok());
        key.map(Key).ok_or_else(|| io::Error::other(format!("{} does not hold a key", path.display())))
    }

    /// A password that nobody can read without the key, and that opens only for
    /// the servers it was given for: whoever changes the account's settings
    /// does not get it sent to another one.
    fn seal(&self, server: &Server, password: &str) -> Vec<u8> {
        let nonce = XNonce::generate();
        let payload = Payload { msg: password.as_bytes(), aad: &given_for(server) };
        let sealed = self.0.encrypt(&nonce, payload).expect("a password is not that long");
        [&nonce[..], &sealed].concat()
    }

    fn open(&self, server: &Server, sealed: &[u8]) -> Option<String> {
        let (nonce, sealed) = sealed.split_at_checked(size_of::<XNonce>())?;
        let payload = Payload { msg: sealed, aad: &given_for(server) };
        String::from_utf8(self.0.decrypt(nonce.try_into().ok()?, payload).ok()?).ok()
    }
}

fn given_for(server: &Server) -> Vec<u8> {
    [&*server.username, &server.imap.host, &server.smtp.host].join("\0").into_bytes()
}

/// Whether an address is on the open internet, by what IANA has set aside for
/// other things (its two special-purpose address registries, December 2026).
/// `IpAddr::is_global` will tell, once it is stable.
fn is_public(address: IpAddr) -> bool {
    static SET_ASIDE: LazyLock<Vec<IpNet>> = LazyLock::new(|| {
        let nets =
            "0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16 172.16.0.0/12 192.0.0.0/24 192.0.2.0/24
            192.88.99.0/24 192.168.0.0/16 198.18.0.0/15 198.51.100.0/24 203.0.113.0/24 224.0.0.0/3
            ::/3 2001::/23 2001:db8::/32 2002::/16 3fff::/20 4000::/2 8000::/1";
        nets.split_whitespace().map(|net| net.parse().expect("a network")).collect()
    });
    let address = address.to_canonical();
    !SET_ASIDE.iter().any(|net| net.contains(&address))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_opens_only_where_it_belongs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("key");
        let key = Key::at(&path).unwrap();
        let mut server = crate::providers::for_email("mei@icloud.com").unwrap().server.unwrap();
        let sealed = key.seal(&server, "梨花 ×4");
        assert_ne!(sealed, key.seal(&server, "梨花 ×4"));
        // It is the same key the next time.
        assert_eq!(Key::at(&path).unwrap().open(&server, &sealed).as_deref(), Some("梨花 ×4"));
        assert_eq!(Key::at(&dir.path().join("another")).unwrap().open(&server, &sealed), None);
        assert_eq!(key.open(&server, &sealed[..20]), None);
        server.smtp.host = "smtp.thief.example".into();
        assert_eq!(key.open(&server, &sealed), None);
        fs::write(&path, "no key").unwrap();
        assert!(Key::at(&path).is_err());
    }

    #[test]
    fn a_server_leaves_the_machines_beside_it_alone() {
        let public = |address: &str| is_public(address.parse().unwrap());
        for address in ["8.8.8.8", "101.33.47.206", "172.15.0.1", "2607:f8b0:4023:1000::6d", "::ffff:8.8.8.8"] {
            assert!(public(address), "{address}");
        }
        for address in [
            "127.0.0.1",
            "10.1.2.3",
            "172.31.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.100.100.100",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fd00::1",
            "ff02::1",
            "2002:7f00:1::",
        ] {
            assert!(!public(address), "{address}");
        }
    }
}
