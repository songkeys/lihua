//! The folders that the user makes, renames and deletes. All of that shows here
//! at once, and the server hears of it when it can.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{Store, all, json, one, server, to_json};
use crate::{Error, Problem, Result, Role, now};

/// What the user did to a folder, as long as the server does not know it.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderChange {
    pub mailbox_id: i64,
    /// What the server calls it. `None` until it has made it.
    pub name: Option<String>,
    /// What the user calls it. `None` once they have deleted it.
    pub folder: Option<String>,
    /// How often the server was told in vain.
    pub tries: u32,
}

/// What the user hears of a change that was refused, on each of their devices.
#[derive(Deserialize, Serialize)]
pub(super) struct Refused {
    at: i64,
    pub folder: String,
    pub error: Problem,
}

/// The names of an account's folders.
pub(super) fn of(db: &Connection, account_id: &str) -> Result<Vec<String>> {
    one(db, "SELECT folders FROM accounts WHERE id = ?", [account_id], |r| json(r, "folders"))?
        .ok_or_else(|| Error::NotFound(account_id.to_owned()))
}

/// What a folder is called that somebody has named in their own way.
fn called<'a>(folders: &'a [String], name: &str) -> Option<&'a String> {
    let same = |folder: &&String| folder.to_lowercase() == name.to_lowercase();
    folders.iter().find(|folder| *folder == name).or_else(|| folders.iter().find(same))
}

pub(super) fn find(db: &Connection, account_id: &str, name: &str) -> Result<String> {
    let found = called(&of(db, account_id)?, name).cloned();
    found.ok_or_else(|| Error::Refused(format!("its account has no folder {name:?}")))
}

/// A name without what no server takes. One with a `/` is in another folder.
fn clean(name: &str) -> Result<String> {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let parts: Vec<_> = name.split('/').map(str::trim).filter(|part| !part.is_empty()).collect();
    if parts.is_empty() { Err(Error::Refused("a folder needs a name".into())) } else { Ok(parts.join("/")) }
}

/// Makes a folder, unless there is one of that name. Says what it is called.
pub(super) fn make(db: &Connection, account_id: &str, name: &str) -> Result<String> {
    let name = clean(name)?;
    let mut folders = of(db, account_id)?;
    if let Some(there) = called(&folders, &name) {
        return Ok(there.clone());
    }
    folders.push(name.clone());
    set(db, account_id, folders)?;
    // The sample has no server to tell, and that of a device hears of it from there.
    if !db.table_exists(None, "link")? {
        db.execute(
            "INSERT INTO mailboxes (account_id, role, folder, tries)
             SELECT id, ?2, ?3, 0 FROM accounts WHERE id = ?1 AND server IS NOT NULL",
            params![account_id, Role::Other, name],
        )?;
    }
    Ok(name)
}

/// Calls a folder something else, and says what. Those that are in it go along.
pub(super) fn rename(db: &Connection, account_id: &str, folder: &str, name: &str) -> Result<String> {
    let (folder, name) = (find(db, account_id, folder)?, clean(name)?);
    if name.starts_with(&format!("{folder}/")) {
        return Err(Error::Refused("a folder cannot be in itself".into()));
    }
    let renamed = |other: &String| {
        let rest = other.strip_prefix(&*folder).filter(|rest| rest.is_empty() || rest.starts_with('/'))?;
        Some((other.clone(), Some(format!("{name}{rest}"))))
    };
    let (moving, others): (Vec<_>, Vec<_>) = of(db, account_id)?.into_iter().partition(|f| renamed(f).is_some());
    let changes: BTreeMap<_, _> = moving.iter().filter_map(renamed).collect();
    if let Some(taken) = changes.values().flatten().find_map(|name| called(&others, name)) {
        return Err(Error::Refused(format!("there is a folder {taken:?} already")));
    }
    call(db, account_id, &changes)?;
    Ok(name)
}

/// Deletes a folder. What was in it stays, and those that are in it do too.
pub(super) fn remove(db: &Connection, account_id: &str, folder: &str) -> Result<()> {
    call(db, account_id, &[(find(db, account_id, folder)?, None)].into())?;
    let gone = "SELECT id FROM mailboxes WHERE account_id = ? AND folder IS NULL AND tries IS NOT NULL";
    for id in all(db, gone, [account_id], |r| r.get(0))? {
        server::want_nothing_in(db, id)?;
    }
    // Of one that it never had, the server need not hear.
    db.execute("DELETE FROM mailboxes WHERE account_id = ? AND name IS NULL AND folder IS NULL", [account_id])?;
    Ok(())
}

fn set(db: &Connection, account_id: &str, mut folders: Vec<String>) -> Result<()> {
    folders.sort();
    db.execute("UPDATE accounts SET folders = ?2 WHERE id = ?1", params![account_id, to_json(&folders)?])?;
    Ok(())
}

/// Has folders go by other names from now on, or by none.
fn call(db: &Connection, account_id: &str, changes: &BTreeMap<String, Option<String>>) -> Result<()> {
    let now = |folder: String| changes.get(&folder).cloned().unwrap_or(Some(folder));
    set(db, account_id, of(db, account_id)?.into_iter().filter_map(now).collect())?;
    let changes = to_json(changes)?;
    db.execute(
        "UPDATE mailboxes SET folder = c.value, tries = 0 FROM json_each(?2) c WHERE account_id = ?1 AND folder = c.key",
        [account_id, &changes],
    )?;
    let filed = "SELECT id FROM threads WHERE account_id = ?1 AND folders <> '[]'";
    for (table, id) in [("messages", "thread_id"), ("threads", "id")] {
        let sql = format!(
            "UPDATE {table} SET folders = (SELECT json_group_array(name ORDER BY name) FROM
               (SELECT CASE WHEN c.key IS NULL THEN f.value ELSE c.value END AS name
                FROM json_each({table}.folders) f LEFT JOIN json_each(?2) c ON c.key = f.value) WHERE name IS NOT NULL)
             WHERE {id} IN ({filed})
               AND EXISTS (SELECT 1 FROM json_each({table}.folders) f JOIN json_each(?2) c ON c.key = f.value)"
        );
        db.execute(&sql, [account_id, &changes])?;
    }
    // Undo looks for them by name as well.
    for state in ["before", "after"] {
        let sql = format!(
            "UPDATE activity SET {state} = json_set({state}, '$.folders', json((
               SELECT json_group_array(json_array(ifnull(c.value, f.value ->> 0), f.value ->> 1))
               FROM json_each({state}, '$.folders') f LEFT JOIN json_each(?2) c ON c.key = f.value ->> 0)))
             WHERE thread_id IN (SELECT id FROM threads WHERE account_id = ?1)
               AND EXISTS (SELECT 1 FROM json_each({state}, '$.folders') f JOIN json_each(?2) c ON c.key = f.value ->> 0)"
        );
        db.execute(&sql, [account_id, &changes])?;
    }
    Ok(())
}

impl Store {
    /// What the server does not know yet of what the user did to an account's
    /// folders. One that is to be in another comes after that, and one that is to
    /// go comes before the one it is in.
    pub fn folder_changes(&self, account_id: &str) -> Result<Vec<FolderChange>> {
        let sql = "SELECT id, name, folder, tries FROM mailboxes WHERE account_id = ? AND tries IS NOT NULL
            ORDER BY folder, name DESC";
        all(&self.db, sql, [account_id], |r| {
            Ok(FolderChange { mailbox_id: r.get(0)?, name: r.get(1)?, folder: r.get(2)?, tries: r.get(3)? })
        })
    }

    /// The server says that it has made a folder or given it another name: this
    /// is what it calls it now. That is over when it shows so.
    pub fn folder_told(&mut self, account_id: &str, change: &FolderChange, name: &str) -> Result<()> {
        // One that the user has deleted meanwhile is there to be deleted.
        let sql = "INSERT INTO mailboxes (id, account_id, name, role, tries) VALUES (?1, ?2, ?3, ?4, 0)
            ON CONFLICT (id) DO UPDATE SET name = ?3";
        self.db.execute(sql, params![change.mailbox_id, account_id, name, Role::Other])?;
        Ok(())
    }

    /// The server has heard of a change, and does not show it yet.
    pub fn folder_tried(&mut self, change: &FolderChange) -> Result<()> {
        let sql = "UPDATE mailboxes SET tries = tries + 1 WHERE id = ?";
        self.db.execute(sql, [change.mailbox_id])?;
        Ok(())
    }

    /// The server does not make a change, so it is taken back here: a folder that
    /// it did not make is gone, and any other is what the server says it is, as
    /// soon as it does. That goes for those that are in it too.
    pub fn folder_refused(&mut self, change: &FolderChange) -> Result<()> {
        self.write(|tx| {
            if change.name.is_none() {
                return server::forget_mailbox(tx, change.mailbox_id);
            }
            tx.execute(
                "UPDATE mailboxes SET tries = NULL WHERE account_id = (SELECT account_id FROM mailboxes WHERE id = ?1)
                   AND name IS NOT NULL AND (id = ?1 OR substr(folder, 1, length(?2) + 1) = ?2 || '/')",
                params![change.mailbox_id, change.folder],
            )?;
            Ok(())
        })
    }

    /// Lets the devices of a server know why a folder is again as it was.
    pub fn note_refused(&mut self, account_id: &str, folder: &str, error: &Problem) -> Result<()> {
        let refused = Refused { at: now(), folder: folder.to_owned(), error: error.clone() };
        self.db.execute("UPDATE accounts SET refused = ?2 WHERE id = ?1", [account_id, &to_json(&refused)?])?;
        Ok(())
    }
}
