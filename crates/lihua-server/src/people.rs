//! Who lives on this server, and what lets them in.

use std::{path::Path, time::Duration};

use lihua_core::{Error, Result, ids, now};
use lihua_sync::protocol::Token;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use sha2::{Digest, Sha256};

const SCHEMA: i64 = 1;
const TABLES: &str = "
CREATE TABLE people (
  -- it is also the name of the folder with their mail
  id TEXT PRIMARY KEY,
  since INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- The mailbox somebody signs in with: whoever has its password is them.
CREATE TABLE identities (
  person TEXT PRIMARY KEY REFERENCES people ON DELETE CASCADE,
  host TEXT NOT NULL,
  user TEXT NOT NULL,
  UNIQUE (host, user)
) STRICT, WITHOUT ROWID;

-- What lets a device or an agent in. Of the token itself there is only a hash.
CREATE TABLE tokens (
  hash BLOB PRIMARY KEY,
  id TEXT NOT NULL UNIQUE,
  person TEXT NOT NULL REFERENCES people ON DELETE CASCADE,
  agent INTEGER NOT NULL,
  name TEXT NOT NULL,
  since INTEGER NOT NULL,
  used INTEGER
) STRICT, WITHOUT ROWID;

-- Codes that are good for one time: for another device of somebody, or,
-- without a person, for somebody new.
CREATE TABLE codes (
  hash BLOB PRIMARY KEY,
  person TEXT REFERENCES people ON DELETE CASCADE,
  until INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
";

const HOUR: i64 = 3_600_000;

pub struct People {
    db: Connection,
}

/// Who a token belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct Bearer {
    /// The id of the token.
    pub token: String,
    pub person: String,
    pub agent: bool,
    pub name: String,
}

/// What a code is good for.
#[derive(Debug, PartialEq)]
pub enum Pass {
    /// Another device of this person.
    Device(String),
    Invitation,
}

impl People {
    pub fn open(dir: &Path) -> Result<People> {
        let mut db = Connection::open(dir.join("server.db"))?;
        db.busy_timeout(Duration::from_secs(10))?;
        db.pragma_update(None, "journal_mode", "wal")?;
        db.pragma_update(None, "foreign_keys", true)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match tx.pragma_query_value(None, "user_version", |row| row.get(0))? {
            0 => {
                tx.execute_batch(TABLES)?;
                tx.pragma_update(None, "user_version", SCHEMA)?;
            }
            SCHEMA => {}
            other => {
                let why = format!("server.db was made by another version of Lihua (schema {other}, not {SCHEMA})");
                return Err(Error::Refused(why));
            }
        }
        tx.commit()?;
        Ok(People { db })
    }

    fn write<T>(&mut self, work: impl FnOnce(&Transaction) -> rusqlite::Result<T>) -> Result<T> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = work(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn all(&self) -> Result<Vec<String>> {
        let mut people = self.db.prepare("SELECT id FROM people ORDER BY since")?;
        Ok(people.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn move_in(&mut self, person: &str) -> Result<()> {
        self.db.execute("INSERT INTO people VALUES (?1, ?2)", params![person, now()])?;
        Ok(())
    }

    pub fn move_out(&mut self, person: &str) -> Result<()> {
        self.db.execute("DELETE FROM people WHERE id = ?", [person])?;
        Ok(())
    }

    /// Who signs in with a mailbox: a user name at a host.
    pub fn with_identity(&self, host: &str, user: &str) -> Result<Option<String>> {
        let sql = "SELECT person FROM identities WHERE host = lower(?) AND user = lower(?)";
        Ok(self.db.query_row(sql, [host, user], |r| r.get(0)).optional()?)
    }

    /// Has a person sign in with this mailbox from now on, or with none. One
    /// that is somebody else's stays theirs.
    pub fn identify(&mut self, person: &str, mailbox: Option<(&str, &str)>) -> Result<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM identities WHERE person = ?", [person])?;
            if let Some((host, user)) = mailbox {
                let sql = "INSERT INTO identities VALUES (?1, lower(?2), lower(?3)) ON CONFLICT DO NOTHING";
                tx.execute(sql, [person, host, user])?;
            }
            Ok(())
        })
    }

    /// Makes a token for a device or an agent. It is told now and never again.
    pub fn let_in(&mut self, person: &str, agent: bool, name: &str) -> Result<String> {
        let token = format!("{}_{}", if agent { "lha" } else { "lhd" }, random(40));
        self.db.execute(
            "INSERT INTO tokens VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)",
            params![hash(&token), ids::fresh("tok"), person, agent, name.trim(), now()],
        )?;
        Ok(token)
    }

    pub fn who(&mut self, token: &str) -> Result<Option<Bearer>> {
        let hash = hash(token);
        let read = |r: &Row| {
            let (token, person) = (r.get("id")?, r.get("person")?);
            let bearer = Bearer { token, person, agent: r.get("agent")?, name: r.get("name")? };
            Ok((bearer, r.get::<_, Option<i64>>("used")?))
        };
        let known = self.db.prepare_cached("SELECT * FROM tokens WHERE hash = ?")?.query_row([&hash], read);
        let Some((bearer, used)) = known.optional()? else { return Ok(None) };
        // Once an hour is enough to tell a device in use from one that was lost.
        if used.is_none_or(|used| now() - used > HOUR) {
            self.db.execute("UPDATE tokens SET used = ?2 WHERE hash = ?1", params![hash, now()])?;
        }
        Ok(Some(bearer))
    }

    /// Somebody's tokens, as the one with the id `asking` is to see them.
    pub fn tokens(&self, person: &str, asking: &str) -> Result<Vec<Token>> {
        let mut tokens = self.db.prepare("SELECT * FROM tokens WHERE person = ? ORDER BY agent, since")?;
        let read = |r: &Row| {
            let id: String = r.get("id")?;
            let (this, name, agent) = (id == asking, r.get("name")?, r.get("agent")?);
            Ok(Token { id, name, agent, since: r.get("since")?, used: r.get("used")?, this })
        };
        Ok(tokens.query_map([person], read)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn revoke(&mut self, person: &str, token: &str) -> Result<()> {
        match self.db.execute("DELETE FROM tokens WHERE person = ? AND id = ?", [person, token])? {
            0 => Err(Error::NotFound(token.to_owned())),
            _ => Ok(()),
        }
    }

    /// Takes away every token that an agent has.
    pub fn revoke_agent(&mut self, person: &str, name: &str) -> Result<()> {
        self.db.execute("DELETE FROM tokens WHERE person = ? AND agent AND name = ?", [person, name])?;
        Ok(())
    }

    /// Makes a code that is good for so many milliseconds, and says until when
    /// that is.
    pub fn new_code(&mut self, pass: &Pass, lasts: i64) -> Result<(String, i64)> {
        let (code, until) = (random(10), now() + lasts);
        let person = match pass {
            Pass::Device(person) => Some(person),
            Pass::Invitation => None,
        };
        self.write(|tx| {
            tx.execute("DELETE FROM codes WHERE until < ?", [now()])?;
            tx.execute("INSERT INTO codes VALUES (?1, ?2, ?3)", params![hash(&code), person, until])
        })?;
        Ok((format!("{}-{}", &code[..5], &code[5..]), until))
    }

    pub fn pass(&self, code: &str) -> Result<Option<Pass>> {
        let sql = "SELECT person FROM codes WHERE hash = ? AND until >= ?";
        let person = self.db.query_row(sql, params![hash(&typed(code)), now()], |r| r.get::<_, Option<_>>(0));
        Ok(person.optional()?.map(|person| person.map_or(Pass::Invitation, Pass::Device)))
    }

    pub fn use_up(&mut self, code: &str) -> Result<()> {
        self.db.execute("DELETE FROM codes WHERE hash = ?", [hash(&typed(code))])?;
        Ok(())
    }
}

/// So many characters that nobody guesses: there are five random bits in each.
fn random(length: usize) -> String {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).expect("every system has random numbers");
    ids::spelled(&bytes)
}

/// What is kept of a secret: enough to know it again, and no use to a thief.
/// Nobody can try out what is this random, so it takes no slow hash.
fn hash(secret: &str) -> Vec<u8> {
    Sha256::digest(secret).to_vec()
}

/// A code as it was made, however somebody has typed it.
fn typed(code: &str) -> String {
    let code = code.to_lowercase().replace('o', "0").replace(['i', 'l'], "1");
    code.chars().filter(char::is_ascii_alphanumeric).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_lets_in_until_it_is_taken_away() {
        let dir = tempfile::tempdir().unwrap();
        let mut people = People::open(dir.path()).unwrap();
        people.move_in("per_hua").unwrap();
        let phone = people.let_in("per_hua", false, "Phone").unwrap();
        let codex = people.let_in("per_hua", true, "codex").unwrap();
        assert!(phone.starts_with("lhd_") && codex.starts_with("lha_") && codex.len() == 44, "{codex}");
        let bearer = people.who(&phone).unwrap().unwrap();
        assert_eq!((&*bearer.person, bearer.agent, &*bearer.name), ("per_hua", false, "Phone"));
        let tokens = people.tokens("per_hua", &bearer.token).unwrap();
        assert_eq!(
            tokens.iter().map(|it| (&*it.name, it.this)).collect::<Vec<_>>(),
            [("Phone", true), ("codex", false)]
        );

        assert!(people.revoke("per_mei", &bearer.token).is_err(), "it is somebody else's");
        people.revoke("per_hua", &bearer.token).unwrap();
        assert_eq!(people.who(&phone).unwrap(), None);
        people.revoke_agent("per_hua", "codex").unwrap();
        assert_eq!(people.who(&codex).unwrap(), None);

        let phone = people.let_in("per_hua", false, "Phone").unwrap();
        people.move_out("per_hua").unwrap();
        assert_eq!((people.who(&phone).unwrap(), people.all().unwrap()), (None, vec![]));
    }

    #[test]
    fn a_mailbox_lets_one_person_in() {
        let dir = tempfile::tempdir().unwrap();
        let mut people = People::open(dir.path()).unwrap();
        for person in ["per_hua", "per_mei"] {
            people.move_in(person).unwrap();
        }
        let (host, hua) = ("imap.lihua.example", "hua@lihua.example");
        people.identify("per_hua", Some((host, "Hua@lihua.example"))).unwrap();
        people.identify("per_mei", Some((host, hua))).unwrap();
        assert_eq!(people.with_identity("IMAP.lihua.example", hua).unwrap().as_deref(), Some("per_hua"));
        assert_eq!(people.with_identity("imap.thief.example", hua).unwrap(), None);
        people.identify("per_hua", None).unwrap();
        assert_eq!(people.with_identity(host, hua).unwrap(), None);
    }

    #[test]
    fn a_code_is_good_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut people = People::open(dir.path()).unwrap();
        people.move_in("per_hua").unwrap();
        let mine = || Pass::Device("per_hua".into());
        let (code, _) = people.new_code(&mine(), HOUR).unwrap();
        let misread = format!(" {} ", code.to_uppercase().replace('0', "O").replace('1', "l").replace('-', " "));
        assert_eq!(people.pass(&misread).unwrap(), Some(mine()));
        people.use_up(&misread).unwrap();
        assert_eq!(people.pass(&code).unwrap(), None);
        let (late, _) = people.new_code(&Pass::Invitation, -1).unwrap();
        assert_eq!(people.pass(&late).unwrap(), None);
        let (code, _) = people.new_code(&Pass::Invitation, HOUR).unwrap();
        assert_eq!(people.pass(&code).unwrap(), Some(Pass::Invitation));
        assert_eq!(people.pass("").unwrap(), None);
    }
}
