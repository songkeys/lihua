//! The local mail store, one SQLite database shared by the app, the command
//! line and the MCP server. Each opens its own [`Store`]; write transactions
//! are short, and [`Store::version`] tells one of them that another wrote.

mod activity;
mod agents;
mod arrive;
mod command;
mod copies;
mod device;
mod drafts;
mod feed;
mod files;
mod folders;
mod index;
mod mirror;
mod moving;
mod numbers;
mod passage;
mod people;
mod query;
mod search;
mod server;
mod signatures;
mod threads;
mod words;

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

pub use activity::{Actor, Item, Outcome, Reading};
pub use arrive::{Arrived, Letter};
pub use command::{By, Command};
pub use copies::DraftCopy;
pub use device::{Following, Link};
pub use drafts::Write;
pub use feed::{Answer, Changed, Order, Page};
pub use files::{LARGEST_FILE, copy_into};
pub use folders::FolderChange;
pub use moving::{Moving, Rows};
pub use people::{Company, Contact, Correspondent, Standing};
pub use query::Says;
pub use search::{Named, Question, Search};
pub use server::{Flag, Flags, ListEntry, Location, Mailbox, ServerChange, Want};
pub use signatures::Carried;
pub use threads::{Change, Filter, Part, Sweep, ThreadRef, View};
pub use words::Words;

use crate::{Account, Counts, Error, Level, Look, Result, Server, Settings, ids, now};

/// From 0.1.0 on, whoever changes this writes the step from the one before too.
const SCHEMA: i64 = 23;

/// How many colors the app's theme has for accounts.
const COLORS: u32 = 6;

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
    /// Whether this is a device's copy of what a server has.
    follows: bool,
}

static ELSEWHERE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Has this program keep the mail in another folder for as long as it runs, or
/// again where it does by itself.
pub fn keep_in(dir: Option<PathBuf>) {
    *ELSEWHERE.lock().unwrap() = dir;
}

/// Where this machine keeps the mail: `LIHUA_DATA_DIR`, or the platform's
/// place for an app's data.
pub fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = &*ELSEWHERE.lock().unwrap() {
        return Ok(dir.clone());
    }
    if let Some(dir) = std::env::var_os("LIHUA_DATA_DIR").filter(|dir| !dir.is_empty()) {
        // Assistants are told of files by their whole path, and letters find their pictures by it.
        return Ok(std::path::absolute(dir)?);
    }
    platform_dir()
        .map(|dir| dir.join("Lihua"))
        .ok_or_else(|| Error::Refused("this user has no home folder; set LIHUA_DATA_DIR".into()))
}

#[cfg(not(target_os = "android"))]
fn platform_dir() -> Option<PathBuf> {
    Some(directories::BaseDirs::new()?.data_dir().into())
}

/// Nobody has a home folder there. Each app has one, which no other may look into.
#[cfg(target_os = "android")]
fn platform_dir() -> Option<PathBuf> {
    let dir: Option<String> = crate::android::ask(|env, app| {
        let dir = env.call_method(app, "getFilesDir", "()Ljava/io/File;", &[])?.l()?;
        let path = env.call_method(&dir, "getPath", "()Ljava/lang/String;", &[])?.l()?;
        Ok(env.get_string(&path.into())?.into())
    });
    dir.map(PathBuf::from)
}

/// Where the user's own mail is on this machine, or the sample they are
/// looking at. `None` when there is neither yet.
pub fn find() -> Result<Option<(Whose, PathBuf)>> {
    let dir = data_dir()?;
    let made = |dir: &Path| dir.join("lihua.db").exists();
    if made(&dir) {
        let store = Store::open(&dir)?;
        if store.follows || !store.accounts()?.is_empty() {
            return Ok(Some((Whose::Own, dir)));
        }
    }
    let sample = dir.join("sample");
    Ok((made(&sample) && Store::open(&sample).is_ok()).then_some((Whose::Sample, sample)))
}

impl Store {
    /// Opens the store in `dir`, making it if there is none.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Store> {
        let dir = dir.into();
        std::fs::create_dir_all(dir.join("drafts"))?;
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
        // An older Android has no folder for what SQLite puts aside while it sorts.
        #[cfg(target_os = "android")]
        db.pragma_update(None, "temp_store", "memory")?;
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
        let follows = tx.table_exists(None, "link")?;
        tx.commit()?;
        let store = Store { db, dir, follows };
        store.expect_foreign_keys()?;
        Ok(store)
    }

    /// Lets what is written from now on reach the disk in its own time. When the
    /// power goes, the last of it may be missing.
    pub(crate) fn without_haste(&self) -> Result<()> {
        Ok(self.db.pragma_update(None, "synchronous", "normal")?)
    }

    /// Has the rows that point at each other kept in order. On a device that is
    /// up to the server, which tells of them one by one.
    fn expect_foreign_keys(&self) -> Result<()> {
        Ok(self.db.pragma_update(None, "foreign_keys", !self.follows)?)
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

    pub fn accounts(&self) -> Result<Vec<Account>> {
        all(&self.db, "SELECT * FROM accounts_now ORDER BY position", [], account)
    }

    /// An account by its id, label or one of its addresses.
    pub fn account(&self, name: &str) -> Result<Account> {
        let named = "id = ?1 OR email = lower(?1) OR lower(label) = lower(?1)
            OR EXISTS (SELECT 1 FROM json_each(aliases) WHERE value = lower(?1))";
        one(&self.db, &format!("SELECT * FROM accounts_now WHERE {named} ORDER BY position"), [name], account)?
            .ok_or_else(|| Error::NotFound(format!("the account {name}")))
    }

    pub fn add_account(&mut self, email: &str, name: &str, label: &str, server: Option<Server>) -> Result<Account> {
        let email = email.trim().to_lowercase();
        if self.accounts()?.iter().any(|account| account.email == email) {
            return Err(Error::Refused(format!("{email} is already here")));
        }
        let id = ids::derived("acc", &[&email]);
        self.write(|tx| {
            // Another account may have sent in its name. It has a mailbox of its own now.
            tx.execute(
                "UPDATE accounts SET aliases = (SELECT json_group_array(value) FROM json_each(aliases) WHERE value != ?1)
                 WHERE EXISTS (SELECT 1 FROM json_each(aliases) WHERE value = ?1)",
                [&email],
            )?;
            let position: u32 = tx.query_row("SELECT coalesce(max(position) + 1, 0) FROM accounts", [], |r| r.get(0))?;
            let colors: Vec<u32> = all(tx, "SELECT color FROM accounts", [], |r| r.get(0))?;
            let having = |color: &u32| colors.iter().filter(|one| *one == color).count();
            tx.execute(
                "INSERT INTO accounts (id, position, email, name, label, color, server) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    id,
                    position,
                    email,
                    name.trim(),
                    label.trim(),
                    (0..COLORS).min_by_key(having),
                    server.as_ref().map(to_json).transpose()?
                ],
            )?;
            let_one_sign_in(tx)
        })?;
        self.account(&id)
    }

    /// Notes with which accounts the user signs in, as their server has settled
    /// it.
    pub fn sign_in_with(&mut self, accounts: &[String]) -> Result<()> {
        let sql = "UPDATE accounts SET signs_in = id IN (SELECT value FROM json_each(?))";
        self.db.execute(sql, [to_json(&accounts)?])?;
        Ok(())
    }

    /// Keeps an account's password, which the caller has sealed.
    pub fn keep_sealed(&mut self, account_id: &str, password: &[u8]) -> Result<()> {
        self.db.execute("UPDATE accounts SET sealed = ?2 WHERE id = ?1", params![account_id, password])?;
        Ok(())
    }

    pub fn sealed(&self, account_id: &str) -> Result<Option<Vec<u8>>> {
        Ok(one(&self.db, "SELECT sealed FROM accounts WHERE id = ?", [account_id], |r| r.get(0))?.flatten())
    }

    /// The numbers for one account, or for all of them.
    pub fn counts(&self, account_id: Option<&str>) -> Result<Counts> {
        let folders = all(
            &self.db,
            "SELECT f.value, count(*) FROM threads t, json_each(t.folders) f
             WHERE t.unread AND t.folders <> '[]' AND NOT t.gone AND t.account_id = ifnull(?, t.account_id)
             GROUP BY f.value",
            [account_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (at, first) = (now(), threads::PRIORITY);
        let old = Sweep::Old.condition(at);
        let [people, invitations, codes, notices, newsletters] =
            [Part::People, Part::Invitations, Part::Codes, Part::Notices, Part::Newsletters]
                .map(|part| format!("({} AND NOT {first})", part.condition(at)));
        Ok(self.db.query_row(
            &format!(
                "SELECT
                   (SELECT ifnull(max(row), 0) FROM messages) AS row,
                   count(*) FILTER (WHERE place = 'inbox') AS inbox,
                   count(*) FILTER (WHERE place = 'inbox' AND {first}) AS priority,
                   count(*) FILTER (WHERE place = 'inbox' AND {people}) AS people,
                   count(*) FILTER (WHERE place = 'inbox' AND {invitations}) AS invitations,
                   count(*) FILTER (WHERE place = 'inbox' AND {notices}) AS notices,
                   count(*) FILTER (WHERE place = 'inbox' AND {newsletters}) AS newsletters,
                   count(*) FILTER (WHERE place = 'inbox' AND {old} AND NOT {first}) AS old,
                   count(*) FILTER (WHERE place = 'inbox' AND unread
                                      AND ({first} OR {people} OR {invitations} OR {codes})) AS unread,
                   count(*) FILTER (WHERE place = 'later') AS later,
                   (SELECT min(later_until) FROM threads WHERE place = 'later' AND account_id = ifnull(?1, account_id)) AS back,
                   count(*) FILTER (WHERE place = 'screener') AS screener,
                   (SELECT count(*) FROM drafts WHERE state = 'editing' AND account_id = ifnull(?1, account_id)) AS drafts,
                   (SELECT count(*) FROM drafts d WHERE state = 'waiting' AND account_id = ifnull(?1, account_id)
                      AND NOT {}) AS waiting,
                   (SELECT count(*) FROM drafts WHERE state IN ('queued', 'sending', 'failed', 'unsure')
                      AND account_id = ifnull(?1, account_id)) AS outbox
                 FROM threads t WHERE place IN ('inbox', 'later', 'screener') AND account_id = ifnull(?1, account_id)",
                drafts::passed_over!()
            ),
            [account_id],
            |r| {
                Ok(Counts {
                    look: Look { at, row: r.get("row")? },
                    inbox: r.get("inbox")?,
                    priority: r.get("priority")?,
                    people: r.get("people")?,
                    invitations: r.get("invitations")?,
                    notices: r.get("notices")?,
                    newsletters: r.get("newsletters")?,
                    old: r.get("old")?,
                    unread: r.get("unread")?,
                    later: r.get("later")?,
                    back: r.get("back")?,
                    screener: r.get("screener")?,
                    drafts: r.get("drafts")?,
                    waiting: r.get("waiting")?,
                    outbox: r.get("outbox")?,
                    folders: folders.into_iter().collect(),
                })
            },
        )?)
    }
}

fn settings(db: &Connection) -> Result<Settings> {
    let value: Option<String> = one(db, "SELECT value FROM settings WHERE key = 'settings'", [], |r| r.get(0))?;
    Ok(value.map(|v| serde_json::from_str(&v)).transpose()?.unwrap_or_default())
}

fn set_settings(db: &Connection, change: &Map<String, Value>) -> Result<()> {
    db.execute(
        "INSERT INTO settings (key, value) VALUES ('settings', ?1) ON CONFLICT DO UPDATE SET value = ?1",
        [to_json(&command::changed(&settings(db)?, change)?)?],
    )?;
    Ok(())
}

fn update_account(db: &Connection, by: &By, id: &str, change: &Map<String, Value>) -> Result<()> {
    let before = find_account(db, id)?;
    let account = command::changed(&before, change)?;
    let mut aliases: Vec<String> = vec![];
    for alias in &account.aliases {
        let alias = alias.trim().to_lowercase();
        drafts::valid(&alias)?;
        if alias != account.email && !aliases.contains(&alias) {
            aliases.push(alias);
        }
    }
    let others = "SELECT EXISTS (SELECT 1 FROM accounts WHERE signs_in AND id <> ?)";
    if before.signs_in && !account.signs_in && !db.query_row(others, [id], |r| r.get(0))? {
        return Err(Error::Refused("the user has to sign in with one of the accounts".into()));
    }
    db.execute(
        "UPDATE accounts SET name = ?2, label = ?3, color = ?4, signature = ?5, agent_level = ?6, server = ?7, aliases = ?8,
           signs_in = ?9, notify = ?10 WHERE id = ?1",
        params![
            id,
            account.name,
            account.label,
            account.color,
            account.signature,
            account.agent_level,
            account.server.as_ref().map(to_json).transpose()?,
            to_json(&aliases)?,
            account.signs_in,
            account.notify
        ],
    )?;
    // Nothing leaves from an address that was taken off.
    let theirs = "SELECT id FROM drafts WHERE account_id = ? AND from_address NOT IN (SELECT address FROM own)";
    for draft in all(db, theirs, [id], |r| r.get::<_, String>(0))? {
        db.execute(
            "UPDATE drafts SET from_address = ?2, version = ?3 WHERE id = ?1",
            params![draft, account.email, ids::derived("cmd", &[&by.id, &draft])],
        )?;
    }
    Ok(())
}

/// One that is not named came to the others meanwhile, and stays behind them.
fn arrange_accounts(db: &Connection, ids: &[String]) -> Result<()> {
    let mut order: Vec<String> = all(db, "SELECT id FROM accounts ORDER BY position", [], |r| r.get(0))?;
    order.sort_by_key(|id| ids.iter().position(|one| one == id).unwrap_or(ids.len()));
    for (position, id) in (0u32..).zip(&order) {
        db.execute("UPDATE accounts SET position = ?2 WHERE id = ?1 AND position <> ?2", params![id, position])?;
    }
    Ok(())
}

fn remove_account(db: &Connection, id: &str) -> Result<()> {
    db.execute("DELETE FROM search WHERE rowid IN (SELECT row FROM messages WHERE account_id = ?)", [id])?;
    db.execute("DELETE FROM accounts WHERE id = ?", [id])?;
    let_one_sign_in(db)?;
    // Also what the log says of letters that the mail service had cleared before.
    db.execute("DELETE FROM activity WHERE thread_id NOT IN (SELECT id FROM threads)", [])?;
    Ok(())
}

fn find_account(db: &Connection, id: &str) -> Result<Account> {
    one(db, "SELECT * FROM accounts_now WHERE id = ?", [id], account)?.ok_or_else(|| Error::NotFound(id.to_owned()))
}

/// Without an account to sign in with, the user would not get in from anywhere
/// else, so the first one does that then.
fn let_one_sign_in(db: &Connection) -> Result<()> {
    db.execute(
        "UPDATE accounts SET signs_in = 1 WHERE position = (SELECT min(position) FROM accounts)
           AND NOT EXISTS (SELECT 1 FROM accounts WHERE signs_in)",
        [],
    )?;
    Ok(())
}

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
        notify: row.get("notify")?,
        signs_in: row.get("signs_in")?,
        server: json_or_none(row, "server")?,
        synced_at: row.get("synced_at")?,
        error: json_or_none(row, "error")?,
        reaches: row.get("reaches")?,
        older_spam: row.get("older_spam")?,
        older_trash: row.get("older_trash")?,
        folders: json(row, "folders")?,
        labels: row.get("labels")?,
    })
}

/// Does all of `work` or, when it fails, nothing.
fn attempt<T>(db: &Connection, work: impl FnOnce() -> Result<T>) -> Result<T> {
    db.execute_batch("SAVEPOINT attempt")?;
    let result = work();
    db.execute_batch(if result.is_ok() { "RELEASE attempt" } else { "ROLLBACK TO attempt; RELEASE attempt" })?;
    result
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
