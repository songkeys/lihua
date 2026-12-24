//! The store of a device: a copy of what its server has. What the user does
//! here shows at once. It runs on the copy as it will on the server, and is
//! laid on top again whenever the server tells something new, until the server
//! has told of it too.

use std::collections::BTreeSet;

use rusqlite::{Connection, params};
use serde_json::Value;

use super::{
    Actor, By, Command, Store, all, attempt,
    command::carry_out,
    feed::{Answer, Changed, Order, Page},
    files::stays_inside,
    mirror::{self, KINDS, Kind, Row},
    one, search, to_json,
};
use crate::{Error, Event, Result, now};

const TABLES: &str = "
CREATE TABLE link (
  server TEXT NOT NULL,
  token TEXT NOT NULL,
  -- how far its feed was read, and once that was to the end, the last change
  -- there was then
  cursor TEXT,
  at INTEGER,
  -- whether a command is running ahead of the server
  ahead INTEGER NOT NULL DEFAULT 0
) STRICT;

-- What was ordered here and does not show in the feed yet.
CREATE TABLE queue (
  n INTEGER PRIMARY KEY,
  id TEXT NOT NULL UNIQUE,
  at INTEGER NOT NULL,
  command TEXT NOT NULL,
  -- the last change on the server once it had done this
  done_at INTEGER
) STRICT;

-- The rows that the queue has changed, as the server last told them. One
-- without a base is not there for the server.
CREATE TABLE bases (
  kind TEXT NOT NULL,
  id TEXT NOT NULL,
  base TEXT,
  PRIMARY KEY (kind, id)
) STRICT, WITHOUT ROWID;

-- The rows from before the server started over that it has not told again.
CREATE TABLE stale (
  kind TEXT NOT NULL,
  id TEXT NOT NULL,
  PRIMARY KEY (kind, id)
) STRICT, WITHOUT ROWID;

-- Words are asked for in this order.
CREATE INDEX messages_by_date ON messages (date);
";

/// The server that a store is a copy of, and what lets a device in there.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub server: String,
    pub token: String,
}

impl Store {
    /// Makes this empty store the copy of what a server has.
    pub fn follow(&mut self, Link { server, token }: &Link) -> Result<()> {
        self.write(|tx| {
            tx.execute_batch(TABLES)?;
            tx.execute("INSERT INTO link (server, token) VALUES (?1, ?2)", [server, token])?;
            KINDS.iter().try_for_each(|kind| Ok(tx.execute_batch(&triggers(kind))?))
        })?;
        self.follows = true;
        self.expect_foreign_keys()
    }

    /// The server this is a copy of, if it is one.
    pub fn followed(&self) -> Result<Option<Link>> {
        if !self.follows {
            return Ok(None);
        }
        one(&self.db, "SELECT server, token FROM link", [], |r| Ok(Link { server: r.get(0)?, token: r.get(1)? }))
    }

    /// What to ask the server with. `None` as long as it has told nothing.
    pub fn cursor(&self) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT cursor FROM link", [], |r| r.get(0))?)
    }

    /// Whether this copy has every change there was up to the number `at`.
    pub fn has_reached(&self, at: i64) -> Result<bool> {
        Ok(self.db.query_row("SELECT ifnull(at >= ?, 0) FROM link", [at], |r| r.get(0))?)
    }

    /// The feed is another one now. What is here stays until the new one has
    /// told all it has, and what does not show in it yet is ordered again.
    pub fn start_over(&mut self) -> Result<()> {
        self.write(|tx| {
            take_back(tx)?;
            tx.execute("UPDATE link SET cursor = NULL, at = NULL", [])?;
            tx.execute("UPDATE queue SET done_at = NULL", [])?;
            for Kind { name, table, key, .. } in &KINDS {
                let sql = format!("INSERT INTO stale SELECT ?1, {key} FROM {table} WHERE true ON CONFLICT DO NOTHING");
                tx.execute(&sql, [name])?;
            }
            lay(tx)
        })
    }

    /// Takes what the server tells, and lays what the user has done meanwhile
    /// on top again. Gives what the user should hear about.
    pub fn take(&mut self, page: &Page) -> Result<Vec<Event>> {
        let known = "SELECT 1 FROM link WHERE cursor = ?1 AND at = ?2";
        if one(&self.db, known, params![page.next, page.at], |_| Ok(()))?.is_some() {
            return Ok(vec![]);
        }
        self.write(|tx| {
            take_back(tx)?;
            let mut news = vec![];
            let mut to_index = BTreeSet::new();
            for changed in &page.changes {
                // A newer server may tell of what this version does not know.
                let Some(kind) = mirror::kind(&changed.kind) else { continue };
                if kind.name == "attachment" && !changed.now.as_ref().is_none_or(stays_inside) {
                    continue;
                }
                let was = mirror::find(tx, kind, &changed.id)?;
                if !page.first {
                    news.extend(what_is_new(was.as_ref(), changed));
                }
                match (kind.name, &changed.now) {
                    ("message", Some(_)) if was.is_none() => _ = to_index.insert(changed.id.clone()),
                    ("message", None) => forget_words(tx, &changed.id)?,
                    ("attachment", Some(now)) => {
                        to_index.extend(now.get("message_id").and_then(Value::as_str).map(str::to_owned));
                    }
                    _ => {}
                }
                mirror::put(tx, kind, &changed.id, changed.now.as_ref())?;
                tx.prepare_cached("DELETE FROM stale WHERE kind = ?1 AND id = ?2")?
                    .execute([kind.name, &changed.id])?;
            }
            for message in to_index {
                let row = one(tx, "SELECT row FROM messages WHERE id = ?", [message], |r| r.get(0))?;
                row.map_or(Ok(()), |row| search::index(tx, row))?;
            }
            if page.more {
                tx.execute("UPDATE link SET cursor = ?", [&page.next])?;
            } else {
                tx.execute("UPDATE link SET cursor = ?1, at = ?2", params![page.next, page.at])?;
                for (kind, id) in all(tx, "SELECT kind, id FROM stale", [], |r| Ok((r.get(0)?, r.get(1)?)))? {
                    let (kind, id): (String, String) = (kind, id);
                    if kind == "message" {
                        forget_words(tx, &id)?;
                    }
                    mirror::kind(&kind).map_or(Ok(()), |kind| mirror::put(tx, kind, &id, None))?;
                }
                tx.execute("DELETE FROM stale", [])?;
                settle(tx)?;
            }
            lay(tx)?;
            // A letter may have been dealt with elsewhere already.
            let mut place = tx.prepare("SELECT 1 FROM threads WHERE id = ? AND place <> 'inbox'")?;
            let mut gone = |event: &Event| match event {
                Event::Arrived { thread_id, .. } => place.exists([thread_id]),
                _ => Ok(false),
            };
            let news =
                news.into_iter().filter_map(|event| gone(&event).map(|gone| (!gone).then_some(event)).transpose());
            Ok(news.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// What the server has not answered yet, oldest first.
    pub fn queued(&self) -> Result<Vec<Order>> {
        let now = now();
        all(&self.db, "SELECT * FROM queue WHERE done_at IS NULL ORDER BY n", [], |r| {
            let (id, at, command) = (r.get("id")?, r.get::<_, i64>("at")?, super::json(r, "command")?);
            Ok(Order { id, agent: None, age: now - at, command })
        })
    }

    /// Notes what the server answered to these orders, and the number of its
    /// last change then. What was refused is taken back here too.
    pub fn answered(&mut self, orders: &[Order], answers: &[Answer], at: i64) -> Result<()> {
        self.write(|tx| {
            for (Order { id, .. }, answer) in orders.iter().zip(answers) {
                match answer {
                    Answer::Done(_) => tx.execute("UPDATE queue SET done_at = ?2 WHERE id = ?1", params![id, at])?,
                    Answer::Refused(_) => tx.execute("DELETE FROM queue WHERE id = ?", [id])?,
                    Answer::Needs(_) => 0,
                };
            }
            take_back(tx)?;
            settle(tx)?;
            lay(tx)
        })
    }
}

/// Does what the user orders on this copy, and keeps the order for the server.
pub(super) fn preview(db: &Connection, by: &By, command: &Command) -> Result<Value> {
    // What an agent may do is for the server to say.
    if by.actor != Actor::User || matches!(command, Command::RemoveAccount { .. }) {
        return Err(Error::Refused("only the server can do this".into()));
    }
    let answer = ahead(db, || carry_out(db, by, command))?;
    db.execute("INSERT INTO queue (id, at, command) VALUES (?1, ?2, ?3)", params![by.id, by.at, to_json(command)?])?;
    Ok(answer)
}

/// Runs what the user ordered on top of what the server told last.
fn lay(db: &Connection) -> Result<()> {
    let queued = all(db, "SELECT id, at, command FROM queue ORDER BY n", [], |r| {
        Ok((By { id: r.get(0)?, actor: Actor::User, at: r.get(1)? }, r.get::<_, String>(2)?))
    })?;
    if queued.is_empty() {
        return Ok(());
    }
    ahead(db, || {
        for (by, command) in &queued {
            // What has become impossible meanwhile changes nothing. The server
            // will say so as well.
            let command = serde_json::from_str(command)?;
            let _ = attempt(db, || carry_out(db, by, &command));
        }
        Ok(())
    })
}

/// Puts everything back to how the server told it.
fn take_back(db: &Connection) -> Result<()> {
    let bases: Vec<(String, String, Option<String>)> =
        all(db, "DELETE FROM bases RETURNING kind, id, base", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    for (kind, id, base) in bases {
        let base: Option<Row> = base.map(|base| serde_json::from_str(&base)).transpose()?;
        mirror::kind(&kind).map_or(Ok(()), |kind| mirror::put(db, kind, &id, base.as_ref()))?;
    }
    Ok(())
}

/// Lets go of the orders that show in what the server told.
fn settle(db: &Connection) -> Result<()> {
    db.execute("DELETE FROM queue WHERE done_at <= (SELECT at FROM link)", [])?;
    Ok(())
}

/// Does `work` ahead of the server: the rows it changes are kept as they were.
fn ahead<T>(db: &Connection, work: impl FnOnce() -> Result<T>) -> Result<T> {
    db.execute("UPDATE link SET ahead = 1", [])?;
    let result = work()?;
    db.execute("UPDATE link SET ahead = 0", [])?;
    Ok(result)
}

/// Triggers that keep a row of a kind as it was before a command changed it
/// for the first time.
fn triggers(kind: &Kind) -> String {
    let Kind { name, table, key, .. } = kind;
    let keep =
        |id: &str, base: &str| format!("INSERT INTO bases VALUES ('{name}', {id}, {base}) ON CONFLICT DO NOTHING;");
    let (none, old) = (keep(&format!("new.{key}"), "NULL"), keep(&format!("old.{key}"), &kind.json("old.")));
    let when = "WHEN (SELECT ahead FROM link)";
    format!(
        "CREATE TRIGGER {name}_made AFTER INSERT ON {table} {when} BEGIN {none} END;
         CREATE TRIGGER {name}_changed AFTER UPDATE ON {table} {when} BEGIN {old} END;
         CREATE TRIGGER {name}_gone AFTER DELETE ON {table} {when} BEGIN {old} END;"
    )
}

/// What the user should hear about a row that has changed.
fn what_is_new(was: Option<&Row>, Changed { kind, id, now }: &Changed) -> Option<Event> {
    fn get<'a>(row: &'a Row, field: &str) -> &'a Value {
        row.get(field).unwrap_or(&Value::Null)
    }
    let now = now.as_ref()?;
    let thread_id = || get(now, "thread_id").as_str().map(str::to_owned);
    match &**kind {
        "message" if was.is_none() && get(now, "announce") == 1 && get(now, "unread") == 1 => {
            Some(Event::Arrived { thread_id: thread_id()?, message_id: id.clone() })
        }
        "draft" => {
            // One that starts a conversation is in it a moment after it is sent.
            let filed = |row: &Row| get(row, "state") == "sent" && get(row, "thread_id").is_string();
            let stuck = |row: &Row| matches!(get(row, "state").as_str(), Some("failed" | "unsure"));
            if filed(now) && !was.is_some_and(filed) {
                return Some(Event::Sent { draft_id: id.clone(), thread_id: thread_id()? });
            }
            if !stuck(now) || was.is_some_and(|was| get(was, "state") == get(now, "state")) {
                return None;
            }
            let error = serde_json::from_value(get(now, "error").clone()).ok()?;
            Some(Event::NotSent { draft_id: id.clone(), error })
        }
        _ => None,
    }
}

/// Deletes what is kept for a message beside its row.
fn forget_words(db: &Connection, message_id: &str) -> Result<()> {
    for (table, row) in [("search", "rowid"), ("bodies", "row")] {
        let sql = format!("DELETE FROM {table} WHERE {row} = (SELECT row FROM messages WHERE id = ?)");
        db.prepare_cached(&sql)?.execute([message_id])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
