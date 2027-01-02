//! The store of a device: a copy of what its server has. What the user does
//! here shows at once. It runs on the copy as it will on the server, and is
//! laid on top again whenever the server tells something new, until the server
//! has told of it too.

use std::collections::BTreeSet;

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::Value;

use super::{
    Actor, By, Command, Store, all, attempt,
    command::carry_out,
    feed::{Answer, Changed, Order, Page},
    files::stays_inside,
    folders::Refused,
    index, json_or_none,
    mirror::{self, KINDS, Kind, Row},
    one, to_json, words,
};
use crate::{Error, Event, Problem, Result, now};

const TABLES: &str = "
CREATE TABLE link (
  server TEXT NOT NULL,
  token TEXT NOT NULL,
  -- whose mail it is there
  person TEXT NOT NULL,
  -- how far its feed was read, and once that was to the end, the last change
  -- there was then
  cursor TEXT,
  at INTEGER,
  -- whether a command is running ahead of the server
  ahead INTEGER NOT NULL DEFAULT 0,
  -- when the server was last heard, and why it is not now
  heard_at INTEGER,
  trouble TEXT
) STRICT;

-- What was ordered here and does not show in the feed yet.
CREATE TABLE queue (
  n INTEGER PRIMARY KEY,
  id TEXT NOT NULL UNIQUE,
  at INTEGER NOT NULL,
  -- the agent that gave it, if it was not the user
  agent TEXT,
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
";

/// The most of a queue that goes into one request, in bytes.
const REQUEST: u32 = 4 << 20;

/// The server that a store is a copy of, what lets a device in there, and whose
/// mail that leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub server: String,
    pub token: String,
    pub person: String,
}

/// How far a copy can be relied on.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Following {
    pub server: String,
    /// When the server was last heard. As long as nothing is wrong it may have
    /// been heard since.
    pub heard_at: Option<i64>,
    /// Why it is not heard now.
    pub trouble: Option<Problem>,
    /// How many things the user has done here that it has not heard of yet.
    pub waiting: u32,
}

impl Store {
    /// Whether this store can become the copy of what a server has: it must not
    /// have mail of its own.
    pub fn may_follow(&self) -> Result<()> {
        if self.follows || self.accounts()?.is_empty() {
            return Ok(());
        }
        Err(Error::Refused("this computer keeps mail of its own; remove the accounts here first".into()))
    }

    /// Makes this store the copy of what a server has of somebody. One that is a
    /// copy of that already goes on with what lets it in from now on.
    pub fn follow(&mut self, link: &Link) -> Result<()> {
        self.may_follow()?;
        if self.follows {
            let Link { server, token, .. } = link;
            self.db.execute("UPDATE link SET server = ?1, token = ?2, trouble = NULL", [server, token])?;
            return Ok(());
        }
        self.write(|tx| begin(tx, link))?;
        self.follows = true;
        self.expect_foreign_keys()
    }

    /// The server this is a copy of, if it is one.
    pub fn followed(&self) -> Result<Option<Link>> {
        if !self.follows {
            return Ok(None);
        }
        one(&self.db, "SELECT server, token, person FROM link", [], |r| {
            Ok(Link { server: r.get(0)?, token: r.get(1)?, person: r.get(2)? })
        })
    }

    /// Notes when the server was last heard, if it was since the last time, and
    /// why it is not now.
    pub fn heard(&mut self, at: Option<i64>, trouble: Option<&Problem>) -> Result<()> {
        let sql = "UPDATE link SET heard_at = ifnull(?1, heard_at), trouble = ?2";
        self.db.execute(sql, params![at, trouble.map(to_json).transpose()?])?;
        Ok(())
    }

    /// How this copy stands to its server, if it is one.
    pub fn following(&self) -> Result<Option<Following>> {
        if !self.follows {
            return Ok(None);
        }
        let sql = "SELECT *, (SELECT count(*) FROM queue WHERE done_at IS NULL AND agent IS NULL) AS waiting FROM link";
        one(&self.db, sql, [], |r| {
            let (server, heard_at) = (r.get("server")?, r.get("heard_at")?);
            Ok(Following { server, heard_at, trouble: json_or_none(r, "trouble")?, waiting: r.get("waiting")? })
        })
    }

    /// What to ask the server with. `None` as long as it has told nothing.
    pub fn cursor(&self) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT cursor FROM link", [], |r| r.get(0))?)
    }

    /// Whether this copy has every change there was up to the number `at`. One that
    /// is no copy waits for none.
    pub fn has_reached(&self, at: i64) -> Result<bool> {
        if !self.follows {
            return Ok(true);
        }
        Ok(self.db.query_row("SELECT ifnull(at >= ?, 0) FROM link", [at], |r| r.get(0))?)
    }

    /// The feed is another one now. What is here stays until the new one has
    /// told all it has, and what does not show in it yet is ordered again.
    pub fn start_over(&mut self) -> Result<()> {
        self.write(|tx| {
            take_back(tx)?;
            tx.execute("UPDATE link SET cursor = NULL, at = NULL", [])?;
            tx.execute("UPDATE queue SET done_at = NULL", [])?;
            doubt(tx)?;
            lay(tx)
        })
    }

    /// Takes what the server told when it was asked what is new since `after`,
    /// and lays what the user has done meanwhile on top again. Gives what the
    /// user should hear about.
    pub fn take(&mut self, after: Option<&str>, page: &Page) -> Result<Vec<Event>> {
        let known = "SELECT 1 FROM link WHERE cursor = ?1 AND at = ?2";
        if one(&self.db, known, params![page.next, page.at], |_| Ok(()))?.is_some() {
            return Ok(vec![]);
        }
        self.write(|tx| {
            // The app and a command may ask at the same time. Whoever is later
            // brings what is here already, or was.
            if tx.query_row("SELECT cursor FROM link", [], |r| r.get::<_, Option<String>>(0))?.as_deref() != after {
                return Ok(vec![]);
            }
            take_back(tx)?;
            let mut news = vec![];
            let mut to_index = BTreeSet::new();
            for changed in &page.changes {
                // A newer server may tell of what this version does not know.
                let Some(kind) = mirror::kind(&changed.kind) else { continue };
                if kind.name == "attachment"
                    && let Some(now) = &changed.now
                    && !stays_inside(|field| now.get(field)?.as_str())
                {
                    continue;
                }
                let was = mirror::find(tx, kind, &changed.id)?;
                if !page.first {
                    news.extend(what_is_new(was.as_ref(), changed));
                }
                match (kind.name, &changed.now) {
                    ("message", Some(_)) if was.is_none() => _ = to_index.insert(changed.id.clone()),
                    ("message", Some(_)) => words::look_again(tx, &changed.id)?,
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
                row.map_or(Ok(()), |row| index::index(tx, row))?;
            }
            tx.execute("UPDATE link SET heard_at = ?", [now()])?;
            // What a server had done after the day it was put back to is ordered
            // again.
            if let Some(kept) = page.kept {
                tx.execute("UPDATE queue SET done_at = NULL WHERE done_at > ?", [kept])?;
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
            let mut place = tx.prepare("SELECT 1 FROM threads WHERE id = ? AND place NOT IN ('inbox', 'screener')")?;
            let mut gone = |event: &Event| match event {
                Event::Arrived { thread_id, .. } | Event::Due { thread_id } => place.exists([thread_id]),
                _ => Ok(false),
            };
            let news =
                news.into_iter().filter_map(|event| gone(&event).map(|gone| (!gone).then_some(event)).transpose());
            Ok(news.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// What the server has not answered yet, oldest first and as much of it as
    /// goes into one request.
    pub fn queued(&self) -> Result<Vec<Order>> {
        let now = now();
        let sql =
            "SELECT * FROM (SELECT *, sum(octet_length(command)) OVER (ORDER BY n) - octet_length(command) AS before
            FROM queue WHERE done_at IS NULL) WHERE before < ? ORDER BY n";
        all(&self.db, sql, [REQUEST], |r| {
            let (id, at, agent) = (r.get("id")?, r.get::<_, i64>("at")?, r.get("agent")?);
            Ok(Order { id, agent, age: now - at, command: super::json(r, "command")? })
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

/// Makes a store what a copy is.
pub(super) fn begin(db: &Connection, Link { server, token, person }: &Link) -> Result<()> {
    db.execute_batch(TABLES)?;
    db.execute("INSERT INTO link (server, token, person) VALUES (?1, ?2, ?3)", [server, token, person])?;
    KINDS.iter().try_for_each(|kind| Ok(db.execute_batch(&triggers(kind))?))
}

/// Lets nothing stay that the server does not tell again.
pub(super) fn doubt(db: &Connection) -> Result<()> {
    for Kind { name, table, key, .. } in &KINDS {
        let sql = format!("INSERT INTO stale SELECT ?1, {key} FROM {table} WHERE true ON CONFLICT DO NOTHING");
        db.execute(&sql, [name])?;
    }
    Ok(())
}

/// Does what the user orders on this copy, and keeps the order for the server.
pub(super) fn preview(db: &Connection, by: &By, command: &Command) -> Result<Value> {
    // What an agent may do is for the server to say. What it reads here the
    // server hears later.
    let of_the_user = by.actor == Actor::User && !matches!(command, Command::RemoveAccount { .. });
    if !of_the_user && !matches!(command, Command::Read { .. }) {
        return Err(Error::Refused("only the server can do this".into()));
    }
    let answer = ahead(db, || carry_out(db, by, command))?;
    db.execute(
        "INSERT INTO queue (id, at, agent, command) VALUES (?1, ?2, ?3, ?4)",
        params![by.id, by.at, by.actor.agent(), to_json(command)?],
    )?;
    Ok(answer)
}

/// Runs what the user ordered on top of what the server told last.
fn lay(db: &Connection) -> Result<()> {
    let queued = all(db, "SELECT id, at, agent, command FROM queue ORDER BY n", [], |r| {
        let actor = r.get::<_, Option<String>>(2)?.map_or(Actor::User, Actor::Agent);
        Ok((By { id: r.get(0)?, actor, at: r.get(1)? }, r.get::<_, String>(3)?))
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
        "message" if was.is_none() && get(now, "news") == 2 && get(now, "unread") == 1 => {
            Some(Event::Arrived { thread_id: thread_id()?, message_id: id.clone() })
        }
        "account" if was.is_some_and(|was| get(was, "refused") != get(now, "refused")) => {
            let Refused { folder, error, .. } = serde_json::from_value(get(now, "refused").clone()).ok()?;
            Some(Event::FolderRefused { folder, error })
        }
        // Only the server's clock sets this.
        "thread" if was.is_some_and(|was| get(was, "woken_at") != get(now, "woken_at")) => {
            get(now, "woken_at").is_i64().then(|| Event::Due { thread_id: id.clone() })
        }
        "draft" => {
            if was.is_some_and(|was| get(was, "state") == get(now, "state")) {
                return None;
            }
            match get(now, "state").as_str()? {
                "sent" => Some(Event::Sent { draft_id: id.clone(), thread_id: thread_id()? }),
                "failed" | "unsure" => {
                    let error = serde_json::from_value(get(now, "error").clone()).ok()?;
                    Some(Event::NotSent { draft_id: id.clone(), error })
                }
                _ => None,
            }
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
