//! The local mail store, one SQLite database shared by the app, the command
//! line and the MCP server. Each opens its own [`Store`]; write transactions
//! are short, and [`Store::version`] tells one of them that another wrote.

mod activity;
mod agents;
mod arrive;
mod drafts;
mod people;
mod search;
mod server;
mod threads;
mod words;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use serde::{Serialize, de::DeserializeOwned};

pub use activity::{Actor, Item, Outcome};
pub use arrive::Arrived;
pub use drafts::{Sending, Write};
pub use people::{Contact, Standing};
pub use server::{Location, Mailbox, ServerChange, Want};
pub use threads::{Change, Filter, Sweep, ThreadRef, View};

use crate::{Account, Counts, Error, Level, Result, Server, Settings, ids};

const SCHEMA: i64 = 3;

/// Whose mail a store holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Whose {
    Own,
    Sample,
}

pub struct Store {
    pub(crate) db: Connection,
    dir: PathBuf,
}

/// Where this machine keeps the mail: `LIHUA_DATA_DIR`, or the platform's
/// place for an app's data.
pub fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("LIHUA_DATA_DIR").filter(|dir| !dir.is_empty()) {
        return Ok(dir.into());
    }
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("Lihua"))
        .ok_or_else(|| Error::Refused("this user has no home folder; set LIHUA_DATA_DIR".into()))
}

/// Where the user's own mail is on this machine, or the sample they are
/// looking at. `None` when there is neither yet.
pub fn find() -> Result<Option<(Whose, PathBuf)>> {
    let dir = data_dir()?;
    let made = |dir: &Path| dir.join("lihua.db").exists();
    if made(&dir) && !Store::open(&dir)?.accounts()?.is_empty() {
        return Ok(Some((Whose::Own, dir)));
    }
    let sample = dir.join("sample");
    Ok((made(&sample) && Store::open(&sample).is_ok()).then_some((Whose::Sample, sample)))
}

impl Store {
    /// Opens the store in `dir`, making it if there is none.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Store> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            // Mail is for this user only.
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
        }
        let mut db = Connection::open(dir.join("lihua.db"))?;
        db.busy_timeout(std::time::Duration::from_secs(10))?;
        // What is deleted leaves the file too, its words as well as its space.
        db.pragma_update(None, "auto_vacuum", "full")?;
        db.pragma_update(None, "secure_delete", "fast")?;
        db.pragma_update(None, "journal_mode", "wal")?;
        // Once a letter is marked as leaving it stays marked, even when the
        // power goes: otherwise it might leave twice.
        db.pragma_update(None, "synchronous", "full")?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.set_prepared_statement_cache_capacity(128);

        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match tx.pragma_query_value(None, "user_version", |row| row.get(0))? {
            0 => {
                tx.execute_batch(include_str!("schema.sql"))?;
                tx.pragma_update(None, "user_version", SCHEMA)?;
            }
            SCHEMA => {}
            other => {
                return Err(Error::Refused(format!(
                    "{} was made by another version of Lihua (schema {other}, this one reads {SCHEMA})",
                    dir.join("lihua.db").display()
                )));
            }
        }
        tx.commit()?;
        Ok(Store { db, dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Changes whenever another connection has written.
    pub fn version(&self) -> Result<i64> {
        Ok(self.db.pragma_query_value(None, "data_version", |row| row.get(0))?)
    }

    /// Grows with every row this connection writes.
    pub fn total_changes(&self) -> u64 {
        self.db.total_changes()
    }

    fn write<T>(&mut self, work: impl FnOnce(&Transaction) -> Result<T>) -> Result<T> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = work(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn settings(&self) -> Result<Settings> {
        settings(&self.db)
    }

    pub fn set_settings(&mut self, settings: &Settings) -> Result<()> {
        let value = serde_json::to_string(settings)?;
        self.db.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('settings', ?)", [value])?;
        Ok(())
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        all(&self.db, &format!("{ACCOUNTS} ORDER BY position"), [], account)
    }

    /// An account by its id, label or one of its addresses.
    pub fn account(&self, name: &str) -> Result<Account> {
        let named = "id = ?1 OR email = lower(?1) OR lower(label) = lower(?1)
            OR EXISTS (SELECT 1 FROM json_each(aliases) WHERE value = lower(?1))";
        one(&self.db, &format!("{ACCOUNTS} WHERE {named} ORDER BY position"), [name], account)?
            .ok_or_else(|| Error::NotFound(format!("the account {name}")))
    }

    pub fn add_account(&mut self, email: &str, name: &str, label: &str, server: Option<Server>) -> Result<Account> {
        let email = email.trim().to_lowercase();
        if self.account(&email).is_ok() {
            return Err(Error::Refused(format!("{email} is already here")));
        }
        let id = ids::derived("acc", &[&email]);
        self.write(|tx| {
            let position: u32 = tx.query_row("SELECT coalesce(max(position) + 1, 0) FROM accounts", [], |r| r.get(0))?;
            tx.execute(
                "INSERT INTO accounts (id, position, email, name, label, color, server) VALUES (?1, ?2, ?3, ?4, ?5, ?2, ?6)",
                params![id, position, email, name.trim(), label.trim(), server.map(|s| serde_json::to_string(&s)).transpose()?],
            )?;
            Ok(())
        })?;
        self.account(&id)
    }

    pub fn update_account(&mut self, account: &Account) -> Result<()> {
        let mut aliases: Vec<String> = vec![];
        for alias in &account.aliases {
            let alias = alias.trim().to_lowercase();
            drafts::valid(&alias)?;
            if alias != account.email && !aliases.contains(&alias) {
                aliases.push(alias);
            }
        }
        self.write(|tx| {
            tx.execute(
                "UPDATE accounts SET name = ?2, label = ?3, color = ?4, signature = ?5, agent_level = ?6, server = ?7,
                   aliases = ?8 WHERE id = ?1",
                params![
                    account.id,
                    account.name,
                    account.label,
                    account.color,
                    account.signature,
                    account.agent_level,
                    account.server.as_ref().map(serde_json::to_string).transpose()?,
                    to_json(&aliases)?
                ],
            )?;
            // Nothing leaves from an address that was taken off.
            tx.execute(
                "UPDATE drafts SET from_address = (SELECT email FROM accounts WHERE id = ?1)
                 WHERE account_id = ?1 AND from_address NOT IN (SELECT address FROM own)",
                [&account.id],
            )?;
            Ok(())
        })
    }

    /// Forgets an account and its mail on this machine. The mail on the
    /// server stays as it is.
    pub fn remove_account(&mut self, id: &str) -> Result<()> {
        let files: Vec<String> = all(
            &self.db,
            "SELECT id FROM messages WHERE account_id = ?1 UNION ALL SELECT id FROM drafts WHERE account_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        self.write(|tx| {
            tx.execute("DELETE FROM search WHERE rowid IN (SELECT row FROM messages WHERE account_id = ?)", [id])?;
            tx.execute("DELETE FROM activity WHERE thread_id IN (SELECT id FROM threads WHERE account_id = ?)", [id])?;
            tx.execute("DELETE FROM accounts WHERE id = ?", [id])?;
            Ok(())
        })?;
        for owner in files {
            let _ = std::fs::remove_dir_all(self.files_of(&owner));
        }
        Ok(())
    }

    /// Where the files of a message or a draft are kept.
    pub fn files_of(&self, id: &str) -> PathBuf {
        self.dir.join("files").join(id)
    }

    /// The numbers for one account, or for all of them.
    pub fn counts(&self, account_id: Option<&str>) -> Result<Counts> {
        let (machines, old) = (Sweep::Machines.condition(), Sweep::Old.condition());
        Ok(self.db.query_row(
            &format!(
                "SELECT
                   count(*) FILTER (WHERE place = 'inbox') AS inbox,
                   count(*) FILTER (WHERE place = 'inbox' AND {machines}) AS machines,
                   count(*) FILTER (WHERE place = 'inbox' AND {old}) AS old,
                   count(*) FILTER (WHERE place = 'inbox' AND unread AND NOT {machines}) AS unread,
                   count(*) FILTER (WHERE place = 'later') AS later,
                   count(*) FILTER (WHERE place = 'screener') AS screener,
                   (SELECT count(*) FROM drafts WHERE state = 'editing' AND account_id = ifnull(?1, account_id)) AS drafts,
                   (SELECT count(*) FROM drafts WHERE state = 'waiting' AND account_id = ifnull(?1, account_id)) AS waiting,
                   (SELECT count(*) FROM drafts WHERE state IN ('queued', 'sending', 'failed', 'unsure')
                      AND account_id = ifnull(?1, account_id)) AS outbox
                 FROM threads t WHERE account_id = ifnull(?1, account_id)"
            ),
            [account_id],
            |r| {
                Ok(Counts {
                    inbox: r.get("inbox")?,
                    machines: r.get("machines")?,
                    old: r.get("old")?,
                    unread: r.get("unread")?,
                    later: r.get("later")?,
                    screener: r.get("screener")?,
                    drafts: r.get("drafts")?,
                    waiting: r.get("waiting")?,
                    outbox: r.get("outbox")?,
                })
            },
        )?)
    }
}

fn settings(db: &Connection) -> Result<Settings> {
    let value: Option<String> = one(db, "SELECT value FROM settings WHERE key = 'settings'", [], |r| r.get(0))?;
    Ok(value.map(|v| serde_json::from_str(&v)).transpose()?.unwrap_or_default())
}

/// The accounts, each with what is wrong with it: the last sync failed, or the
/// server refuses a change and did so again when it was asked once more.
const ACCOUNTS: &str = "SELECT *, coalesce(error, (SELECT w.error FROM wants w WHERE w.tries > 1
    AND (SELECT account_id FROM messages WHERE id = w.message_id) = accounts.id LIMIT 1)) AS trouble FROM accounts";

fn account(row: &Row) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get("id")?,
        email: row.get("email")?,
        name: row.get("name")?,
        label: row.get("label")?,
        color: row.get("color")?,
        signature: row.get("signature")?,
        aliases: json(row, "aliases")?,
        agent_level: row.get("agent_level")?,
        server: json_or_none(row, "server")?,
        synced_at: row.get("synced_at")?,
        error: json_or_none(row, "trouble")?,
    })
}

fn all<T, P: rusqlite::Params>(
    db: &Connection,
    sql: &str,
    params: P,
    read: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let mut statement = db.prepare_cached(sql)?;
    let rows = statement.query_map(params, read)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn one<T, P: rusqlite::Params>(
    db: &Connection,
    sql: &str,
    params: P,
    read: impl FnOnce(&Row) -> rusqlite::Result<T>,
) -> Result<Option<T>> {
    Ok(db.prepare_cached(sql)?.query_row(params, read).optional()?)
}

fn json<T: DeserializeOwned>(row: &Row, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    from_json(&text)
}

fn json_or_none<T: DeserializeOwned>(row: &Row, column: &str) -> rusqlite::Result<Option<T>> {
    row.get::<_, Option<String>>(column)?.map(|text| from_json(&text)).transpose()
}

fn from_json<T: DeserializeOwned>(text: &str) -> rusqlite::Result<T> {
    serde_json::from_str(text)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
}

fn to_json(value: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_string(value)?)
}

/// What a command needs an agent to be allowed.
fn cap(agent: Level, account: Level) -> Level {
    agent.min(account)
}
