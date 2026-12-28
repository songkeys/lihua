//! Who lives on this server, and what lets them in.

use std::{path::Path, time::Duration};

use lihua_core::{Account, Error, Result, ids, now};
use lihua_sync::protocol::Token;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use sha2::{Digest, Sha256};

const SCHEMA: i64 = 3;
const TABLES: &str = "
CREATE TABLE people (
  -- it is also the name of the folder with their mail
  id TEXT PRIMARY KEY,
  since INTEGER NOT NULL,
  -- the hash of the invitation they came with, or nothing where that took none.
  -- Null once all of their mail is here, and the invitation is used up
  coming BLOB
) STRICT, WITHOUT ROWID;

-- Whose mailboxes are here: a user name at a host. Whoever has the password of
-- one that signs somebody in is them, so it does that for one person only.
CREATE TABLE mailboxes (
  person TEXT NOT NULL REFERENCES people ON DELETE CASCADE,
  -- the id of the account
  account TEXT NOT NULL,
  host TEXT NOT NULL,
  user TEXT NOT NULL,
  signs_in INTEGER NOT NULL,
  PRIMARY KEY (person, account)
) STRICT, WITHOUT ROWID;
CREATE INDEX mailboxes_by_name ON mailboxes (host, user);
CREATE UNIQUE INDEX doors ON mailboxes (host, user) WHERE signs_in;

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

/// Whose a mailbox is.
#[derive(Debug, PartialEq)]
pub enum Whose {
    /// This person signs in with it.
    Theirs(String),
    /// Somebody has it here, but it signs nobody in.
    Shut,
    Nobodys,
}

/// What a code is good for.
#[derive(Debug, PartialEq)]
pub enum Pass {
    /// Another device of this person.
    Device(String),
    Invitation,
}

/// What somebody new came with: the hash of the code, or nothing where the
/// server takes everybody.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Invitation(Vec<u8>);

impl Invitation {
    pub fn of(code: Option<&str>) -> Invitation {
        code.map(|code| Invitation(hash(&typed(code)))).unwrap_or_default()
    }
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

    /// Everybody, each with whether all of their mail is here.
    pub fn all(&self) -> Result<Vec<(String, bool)>> {
        let mut people = self.db.prepare("SELECT id, coming IS NULL FROM people ORDER BY since")?;
        Ok(people.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Lets somebody new live here, whose mail is still to come. The invitation
    /// is good for nobody else meanwhile.
    pub fn move_in(&mut self, person: &str, invitation: &Invitation) -> Result<()> {
        self.db.execute("INSERT INTO people VALUES (?1, ?2, ?3)", params![person, now(), invitation.0])?;
        Ok(())
    }

    /// Notes that all of somebody's mail is here.
    pub fn settle(&mut self, person: &str) -> Result<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM codes WHERE hash = (SELECT coming FROM people WHERE id = ?)", [person])?;
            tx.execute("UPDATE people SET coming = NULL WHERE id = ?", [person])
        })?;
        Ok(())
    }

    /// The invitation of somebody whose mail is still to come.
    pub fn invitation(&self, person: &str) -> Result<Option<Invitation>> {
        let sql = "SELECT coming FROM people WHERE id = ?";
        Ok(self.db.query_row(sql, [person], |r| r.get::<_, Option<_>>(0)).optional()?.flatten().map(Invitation))
    }

    /// Those whose mail has not come since before then.
    pub fn lost(&self, before: i64) -> Result<Vec<String>> {
        let mut people = self.db.prepare("SELECT id FROM people WHERE coming IS NOT NULL AND since < ?")?;
        Ok(people.query_map([before], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn move_out(&mut self, person: &str) -> Result<()> {
        self.db.execute("DELETE FROM people WHERE id = ?", [person])?;
        Ok(())
    }

    pub fn whose(&self, host: &str, user: &str) -> Result<Whose> {
        // Of somebody whose mail never gets here there is nothing to sign in to.
        let sql = "SELECT person, signs_in FROM mailboxes JOIN people ON id = person
            WHERE host = lower(?1) AND user = lower(?2) AND (signs_in OR coming IS NULL) ORDER BY signs_in DESC";
        let whose = self.db.query_row(sql, [host, user], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        Ok(whose
            .map_or(Whose::Nobodys, |(person, signs_in)| if signs_in { Whose::Theirs(person) } else { Whose::Shut }))
    }

    /// Notes the mailboxes somebody has now, and which of them sign them in. One
    /// that signs somebody else in goes on doing that.
    pub fn identify(&mut self, person: &str, accounts: &[Account]) -> Result<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM mailboxes WHERE person = ?", [person])?;
            let sql = "INSERT INTO mailboxes SELECT ?1, ?2, lower(?3), lower(?4), ?5 AND NOT EXISTS (
                SELECT 1 FROM mailboxes WHERE host = lower(?3) AND user = lower(?4) AND signs_in)";
            for Account { id, server, signs_in, .. } in accounts {
                if let Some(server) = server {
                    tx.execute(sql, params![person, id, server.imap.host, server.username, signs_in])?;
                }
            }
            Ok(())
        })
    }

    /// The ids of somebody's accounts that sign somebody else in.
    pub fn taken(&self, person: &str) -> Result<Vec<String>> {
        let mut taken = self.db.prepare_cached(
            "SELECT mine.account FROM mailboxes mine JOIN mailboxes other USING (host, user)
             WHERE mine.person = ?1 AND other.signs_in AND other.person <> ?1",
        )?;
        Ok(taken.query_map([person], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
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
        let sql = "SELECT person FROM codes WHERE hash = ? AND until >= ?
            AND NOT EXISTS (SELECT 1 FROM people WHERE coming = hash)";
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
    use std::slice;

    use lihua_core::{Endpoint, Security, Server, Store};

    use super::*;

    #[test]
    fn a_token_lets_in_until_it_is_taken_away() {
        let dir = tempfile::tempdir().unwrap();
        let mut people = People::open(dir.path()).unwrap();
        people.move_in("per_hua", &Invitation::default()).unwrap();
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
        let mut store = Store::open(dir.path().join("mail")).unwrap();
        let mut account = |user: &str, signs_in| {
            let at = |port| Endpoint { host: "imap.lihua.example".into(), port, security: Security::Tls };
            let server = Server { username: user.into(), imap: at(993), smtp: at(465), keeps_sent: true };
            Account { signs_in, ..store.add_account(user, "", "", Some(server)).unwrap() }
        };
        let hua = account("Hua@lihua.example", true);
        // The two of them share this one.
        let desk = account("desk@lihua.example", false);
        let open = Account { signs_in: true, ..desk.clone() };
        let whose = |people: &People, user: &str| people.whose("IMAP.lihua.example", user).unwrap();

        people.move_in("per_hua", &Invitation::default()).unwrap();
        people.identify("per_hua", &[hua.clone(), desk]).unwrap();
        let theirs = |person: &str| Whose::Theirs(person.into());
        assert_eq!(whose(&people, "hua@lihua.example"), theirs("per_hua"));
        assert_eq!(people.whose("imap.thief.example", "hua@lihua.example").unwrap(), Whose::Nobodys);
        assert_eq!(whose(&people, "desk@lihua.example"), Whose::Nobodys, "their mail is still to come");
        people.settle("per_hua").unwrap();
        assert_eq!(whose(&people, "desk@lihua.example"), Whose::Shut);

        people.move_in("per_mei", &Invitation::default()).unwrap();
        people.identify("per_mei", slice::from_ref(&open)).unwrap();
        assert_eq!(people.taken("per_hua").unwrap(), slice::from_ref(&open.id));
        people.identify("per_hua", &[hua, open]).unwrap();
        assert_eq!(whose(&people, "desk@lihua.example"), theirs("per_mei"));
        people.move_out("per_mei").unwrap();
        assert_eq!(whose(&people, "desk@lihua.example"), Whose::Shut);
        assert!(people.taken("per_hua").unwrap().is_empty());
    }

    #[test]
    fn a_code_is_good_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut people = People::open(dir.path()).unwrap();
        people.move_in("per_hua", &Invitation::default()).unwrap();
        let mine = || Pass::Device("per_hua".into());
        let (code, _) = people.new_code(&mine(), HOUR).unwrap();
        let misread = format!(" {} ", code.to_uppercase().replace('0', "O").replace('1', "l").replace('-', " "));
        assert_eq!(people.pass(&misread).unwrap(), Some(mine()));
        people.use_up(&misread).unwrap();
        assert_eq!(people.pass(&code).unwrap(), None);
        let (late, _) = people.new_code(&Pass::Invitation, -1).unwrap();
        assert_eq!(people.pass(&late).unwrap(), None);
        assert_eq!(people.pass("").unwrap(), None);
    }

    #[test]
    fn an_invitation_is_used_up_once_all_is_here() {
        let dir = tempfile::tempdir().unwrap();
        let mut people = People::open(dir.path()).unwrap();
        let (code, _) = people.new_code(&Pass::Invitation, HOUR).unwrap();
        let mut is_good = |change: &dyn Fn(&mut People) -> Result<()>| {
            change(&mut people).unwrap();
            people.pass(&code).unwrap() == Some(Pass::Invitation)
        };
        assert!(is_good(&|_| Ok(())));
        // Nobody else comes with it meanwhile.
        assert!(!is_good(&|people| people.move_in("per_hua", &Invitation::of(Some(&code)))));
        assert!(is_good(&|people| people.move_out("per_hua")));
        assert!(!is_good(&|people| {
            people.move_in("per_hua", &Invitation::of(Some(&code)))?;
            people.settle("per_hua")
        }));
        assert!(!is_good(&|people| people.move_out("per_hua")));

        people.move_in("per_mei", &Invitation::default()).unwrap();
        assert_eq!(people.lost(now() + 1).unwrap(), ["per_mei"]);
        assert_eq!(people.invitation("per_mei").unwrap(), Some(Invitation::default()));
        people.settle("per_mei").unwrap();
        assert_eq!((people.lost(now() + 1).unwrap(), people.invitation("per_mei").unwrap()), (vec![], None));
    }
}
