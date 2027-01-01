//! The server's side: it numbers what changes in the store, so that a device
//! can ask what is new since it last did, and carries out what devices hand
//! over.

use jiff::tz::TimeZone;
use rusqlite::{Connection, ErrorCode, ToSql, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    Actor, By, Command, Store, agents, all, attempt,
    command::carry_out,
    mirror::{self, KINDS, Kind, Row},
    one, to_json,
};
use crate::{Error, Result, ids, now};

/// What this feed was called each time the server ran before, and the last
/// number it gave then. Once the store was put back to an earlier day, that is
/// less than devices were told under this name.
const EPOCHS: &str = "
CREATE TABLE IF NOT EXISTS epochs (epoch TEXT PRIMARY KEY, last INTEGER NOT NULL) STRICT, WITHOUT ROWID;
";

const TABLES: &str = "
-- What this feed is called while the server runs. And where the user is, as
-- their devices say.
CREATE TABLE feed (epoch TEXT NOT NULL, zone TEXT) STRICT;

-- The last change of each row. Its number is higher than any before.
CREATE TABLE changes (
  seq INTEGER PRIMARY KEY,
  kind TEXT NOT NULL,
  id TEXT NOT NULL,
  UNIQUE (kind, id)
) STRICT;

-- What commands were answered, for a device that did not hear it.
CREATE TABLE carried (
  id TEXT PRIMARY KEY,
  at INTEGER NOT NULL,
  answer TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX threads_by_time ON threads (sort_at, id);
CREATE INDEX messages_to_forget ON messages (date) WHERE NOT lacking;
";

/// A part of what a server has to tell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub changes: Vec<Changed>,
    /// Whether it is part of the first look, at what there is already.
    pub first: bool,
    /// What to ask with for the next page, and whether there is one yet.
    pub next: String,
    pub more: bool,
    /// The number of the last change there was.
    pub at: i64,
    /// If the server has started anew since it said what it was asked with, the
    /// last number from before that it still knows.
    pub kept: Option<i64>,
}

/// A row as it is now, or none when it is gone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Changed {
    pub kind: String,
    pub id: String,
    pub now: Option<Row>,
}

/// A command on its way from a device to its server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub id: String,
    /// The agent that gave it, if it was not the user.
    pub agent: Option<String>,
    /// How many milliseconds ago it was given: a device's clock may be wrong.
    pub age: i64,
    /// A [`Command`], if this version knows it.
    pub command: Value,
}

/// What became of an order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    Done(Value),
    Refused(String),
    /// The server lacks these files of a draft. It has not looked at the orders
    /// after this one.
    Needs(Vec<String>),
}

/// How far a device is: it knows every change up to `seq`, and some of those up
/// to `at`, because its first look tells each row as it is by then. Until that is
/// over, `first` is where it goes on.
struct Cursor {
    epoch: String,
    seq: i64,
    at: i64,
    first: Option<(Part, String)>,
}

/// The parts of the first look, in the order the app has use for them.
#[derive(Clone, Copy)]
enum Part {
    Setup,
    /// Conversations that wait for the user, each with its messages.
    Open,
    Others,
    /// Those that changed since the look began. They may have moved to where it
    /// had been already.
    Moved,
    People,
    Log,
}

const PARTS: [Part; 6] = [Part::Setup, Part::Open, Part::Others, Part::Moved, Part::People, Part::Log];

impl std::fmt::Display for Cursor {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.epoch, self.seq, self.at)?;
        self.first.as_ref().map_or(Ok(()), |(part, after)| write!(f, ".{}.{after}", *part as usize))
    }
}

impl Cursor {
    fn read(text: &str) -> Option<Cursor> {
        let mut parts = text.splitn(5, '.');
        let epoch = parts.next()?.to_owned();
        let (seq, at) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let first = match parts.next() {
            Some(part) => Some((*PARTS.get(part.parse::<usize>().ok()?)?, parts.next()?.to_owned())),
            None => None,
        };
        Some(Cursor { epoch, seq, at, first })
    }
}

impl Store {
    /// Has the store number its changes from now on, for devices to follow.
    /// Whenever the server starts, the feed gets a new name.
    pub fn keep_feed(&mut self) -> Result<()> {
        self.write(|tx| {
            let epoch = ids::fresh("feed");
            tx.execute_batch(EPOCHS)?;
            if tx.table_exists(None, "changes")? {
                let last = last_change(tx)?;
                tx.execute("INSERT INTO epochs (epoch, last) SELECT epoch, ? FROM feed", [last])?;
                tx.execute("UPDATE feed SET epoch = ?", [epoch])?;
                return Ok(());
            }
            tx.execute_batch(TABLES)?;
            tx.execute("INSERT INTO feed (epoch) VALUES (?)", [epoch])?;
            KINDS.iter().try_for_each(|kind| tx.execute_batch(&triggers(kind)))?;
            // What a mail server refuses shows on the account, and so does what is left there of old mail.
            let its = |row: &str| {
                number("account", &format!("(SELECT account_id FROM messages WHERE id = {row}.message_id)"))
            };
            tx.execute_batch(&format!(
                "CREATE TRIGGER trouble_changed AFTER UPDATE ON wants WHEN old.tries > 1 OR new.tries > 1 BEGIN {} END;
                 CREATE TRIGGER trouble_gone AFTER DELETE ON wants WHEN old.tries > 1 BEGIN {} END;
                 CREATE TRIGGER room_made AFTER UPDATE OF emptied ON mailboxes WHEN old.emptied IS NOT new.emptied
                   BEGIN {} END;",
                its("new"),
                its("old"),
                number("account", "new.account_id"),
            ))?;
            Ok(())
        })
    }

    /// The time zone of the user, which times are read and written in. A server
    /// goes by what their devices say, and all others by this machine.
    pub fn zone(&self) -> Result<TimeZone> {
        let told: Option<String> = if self.db.table_exists(None, "feed")? {
            self.db.query_row("SELECT zone FROM feed", [], |r| r.get(0))?
        } else {
            None
        };
        Ok(told.and_then(|name| TimeZone::get(&name).ok()).unwrap_or_else(TimeZone::system))
    }

    /// Notes the name of the time zone the user is in now.
    pub fn set_zone(&mut self, name: &str) -> Result<()> {
        self.db.execute("UPDATE feed SET zone = ?1 WHERE zone IS NOT ?1", [name])?;
        Ok(())
    }

    /// The number of the last change.
    pub fn last_change(&self) -> Result<i64> {
        last_change(&self.db)
    }

    /// What there is to tell a device that knows everything up to `after`,
    /// about `size` rows of it. `None` when this store does not know that it has
    /// ever said `after`: then the device starts over.
    pub fn page(&self, after: Option<&str>, size: usize) -> Result<Option<Page>> {
        // So that it all is from one moment.
        let db = self.db.unchecked_transaction()?;
        let at = last_change(&db)?;
        let epoch: String = db.query_row("SELECT epoch FROM feed", [], |r| r.get(0))?;
        let mut kept = None;
        let mut cursor = match after.map(Cursor::read) {
            None => Cursor { epoch, seq: at, at, first: Some((Part::Setup, String::new())) },
            Some(Some(cursor)) if cursor.epoch == epoch => Cursor { at, ..cursor },
            Some(Some(cursor)) => {
                kept = last_under(&db, &cursor.epoch)?.filter(|last| *last >= cursor.at);
                if kept.is_none() {
                    return Ok(None);
                }
                Cursor { epoch, at, ..cursor }
            }
            Some(None) => return Ok(None),
        };
        let mut changes = vec![];
        let first = cursor.first.is_some();
        if first {
            while changes.len() < size
                && let Some((part, after)) = cursor.first.take()
            {
                cursor.first = match look(&db, cursor.seq, part, &after, size, &mut changes)? {
                    Some(after) => Some((part, after)),
                    None => PARTS.get(part as usize + 1).map(|next| (*next, String::new())),
                };
            }
        } else {
            let sql = "SELECT seq, kind, id FROM changes WHERE seq > ? ORDER BY seq LIMIT ?";
            let rows: Vec<(i64, String, String)> =
                all(&db, sql, params![cursor.seq, size], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            for (seq, kind, id) in rows {
                let now = mirror::kind(&kind).map(|kind| mirror::find(&db, kind, &id)).transpose()?.flatten();
                changes.push(Changed { kind, id, now });
                cursor.seq = seq;
            }
        }
        Ok(Some(Page { changes, first, next: cursor.to_string(), more: first || cursor.seq < at, at, kept }))
    }

    /// What there is to tell of the files of these messages, for a device that
    /// asks what they say.
    pub fn tell_files(&self, message_ids: &[&String]) -> Result<Vec<Changed>> {
        let mut files = vec![];
        let which = "message_id IN (SELECT value FROM json_each(?))";
        tell(&self.db, "attachment", which, &[&to_json(&message_ids)?], &mut files)?;
        Ok(files)
    }

    /// Carries out what a device hands over, one after the other but at one
    /// moment: a letter that was sent and taken back does not leave in between.
    /// Somebody else signs in with the accounts that are `taken`. Gives the
    /// answers, and the number of the last change after that.
    pub fn carry(&mut self, orders: &[Order], taken: &[String]) -> Result<(Vec<Answer>, i64)> {
        let mut lacking = None;
        for (n, order) in orders.iter().enumerate() {
            let files = self.lacks(order)?;
            if !files.is_empty() {
                lacking = Some((n, files));
                break;
            }
        }
        let ready = lacking.as_ref().map_or(orders, |(n, _)| &orders[..*n]);
        let (mut answers, at) = self.write(|tx| {
            let answers = ready.iter().map(|order| carry_one(tx, order, taken)).collect::<Result<Vec<_>>>()?;
            Ok((answers, last_change(tx)?))
        })?;
        if ready.iter().any(|order| order.command["do"] == "removeAccount") {
            let _ = self.clear_files();
        }
        answers.extend(lacking.map(|(_, files)| Answer::Needs(files)));
        Ok((answers, at))
    }

    /// The files an order attaches to a draft that are not here yet.
    fn lacks(&self, order: &Order) -> Result<Vec<String>> {
        let files = order.command["write"]["files"].as_array().into_iter().flatten();
        let attached = files.filter_map(|file| file["id"].as_str()).filter(|id| id.starts_with("fil_"));
        let lacking: Vec<_> = attached.filter(|id| self.file(id).is_err()).map(str::to_owned).collect();
        // Those of a letter that was sent are gone again.
        Ok(if lacking.is_empty() || answer_to(&self.db, &order.id)?.is_some() { vec![] } else { lacking })
    }
}

/// The last number that the store knows to have given under an earlier name.
fn last_under(db: &Connection, epoch: &str) -> Result<Option<i64>> {
    one(db, "SELECT last FROM epochs WHERE epoch = ?", [epoch], |r| r.get(0))
}

fn last_change(db: &Connection) -> Result<i64> {
    Ok(db.prepare_cached("SELECT ifnull(max(seq), 0) FROM changes")?.query_row([], |r| r.get(0))?)
}

/// Triggers that number the changes of a kind. In what they do, a conflict is
/// settled the way the statement they are fired by wants it, unless they say
/// otherwise. So they do, and no OR IGNORE or OR REPLACE may write to these
/// tables, for that would win.
fn triggers(kind: &Kind) -> String {
    let Kind { name, table, key, .. } = kind;
    let differs: Vec<_> = kind.columns().map(|(column, _)| format!("old.{column} IS NOT new.{column}")).collect();
    let (new, old) = (number(name, &format!("new.{key}")), number(name, &format!("old.{key}")));
    format!(
        "CREATE TRIGGER {name}_made AFTER INSERT ON {table} BEGIN {new} END;
         CREATE TRIGGER {name}_changed AFTER UPDATE ON {table} WHEN {} BEGIN {new} END;
         CREATE TRIGGER {name}_gone AFTER DELETE ON {table} BEGIN {old} END;",
        differs.join(" OR ")
    )
}

/// SQL that gives a row the next number.
fn number(kind: &str, id: &str) -> String {
    format!(
        "INSERT INTO changes (seq, kind, id)
           SELECT (SELECT ifnull(max(seq), 0) + 1 FROM changes), '{kind}', id FROM (SELECT {id} AS id) WHERE id IS NOT NULL
         ON CONFLICT (kind, id) DO UPDATE SET seq = excluded.seq;"
    )
}

/// Adds the next rows of a part of the first look, which began at the change
/// `since`. Gives what it goes on after, unless that was all of the part.
fn look(
    db: &Connection,
    since: i64,
    part: Part,
    after: &str,
    size: usize,
    changes: &mut Vec<Changed>,
) -> Result<Option<String>> {
    let (ids, asked) = match part {
        Part::Setup => {
            for name in ["setting", "signature", "account", "agent"] {
                tell(db, name, "true", &[], changes)?;
            }
            tell(db, "draft", "state <> 'sent'", &[], changes)?;
            return Ok(None);
        }
        Part::Open | Part::Others | Part::Moved => {
            // Each comes with its messages.
            let few = (size / 5).max(1);
            let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?));
            let these: Vec<(String, String)> = if matches!(part, Part::Moved) {
                let sql = "SELECT id, CAST(seq AS TEXT) FROM changes WHERE kind = 'thread' AND seq > ?1
                    ORDER BY seq LIMIT ?2";
                all(db, sql, params![after.parse().unwrap_or(since), few], row)?
            } else {
                let sql = format!(
                    "SELECT id, sort_at || '.' || id FROM threads
                     WHERE place {} ('inbox', 'later', 'screener') AND (sort_at, id) < (?1, ?2)
                     ORDER BY sort_at DESC, id DESC LIMIT ?3",
                    if matches!(part, Part::Open) { "IN" } else { "NOT IN" }
                );
                let (sort_at, id) = after.split_once('.').unwrap_or_default();
                all(db, &sql, params![sort_at.parse().unwrap_or(i64::MAX), id, few], row)?
            };
            let ids = to_json(&these.iter().map(|(id, _)| id).collect::<Vec<_>>())?;
            let of = "IN (SELECT value FROM json_each(?))";
            tell(db, "thread", &format!("id {of}"), &[&ids], changes)?;
            let messages = tell(db, "message", &format!("thread_id {of} ORDER BY row"), &[&ids], changes)?;
            tell(db, "attachment", &format!("message_id {of}"), &[&to_json(&messages)?], changes)?;
            return Ok(these.into_iter().nth(few - 1).map(|(_, after)| after));
        }
        Part::People => {
            (tell(db, "person", "address > ?1 ORDER BY address LIMIT ?2", &[&after, &size], changes)?, size)
        }
        Part::Log => {
            let before = "row < ifnull((SELECT row FROM activity WHERE id = ?1), 1 << 62) ORDER BY row DESC LIMIT ?2";
            (tell(db, "activity", before, &[&after, &size], changes)?, size)
        }
    };
    Ok(ids.last().filter(|_| ids.len() == asked).cloned())
}

/// Adds the rows of a kind that fit, and gives their ids.
fn tell(
    db: &Connection,
    name: &str,
    which: &str,
    params: &[&dyn ToSql],
    changes: &mut Vec<Changed>,
) -> Result<Vec<String>> {
    let kind = mirror::kind(name).expect("a mirrored kind");
    let sql = format!("SELECT {}, {} FROM {} WHERE {which}", kind.key, kind.json(""), kind.source());
    let rows: Vec<(String, String)> = all(db, &sql, params, |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mut ids = vec![];
    for (id, row) in rows {
        changes.push(Changed { kind: name.to_owned(), id: id.clone(), now: Some(serde_json::from_str(&row)?) });
        ids.push(id);
    }
    Ok(ids)
}

/// What a command was answered when it was carried out, if it was.
fn answer_to(db: &Connection, id: &str) -> Result<Option<Value>> {
    let answer: Option<String> = one(db, "SELECT answer FROM carried WHERE id = ?", [id], |r| r.get(0))?;
    Ok(answer.map(|answer| serde_json::from_str(&answer)).transpose()?)
}

/// Carries out an order, unless that was done before.
fn carry_one(db: &Connection, order: &Order, taken: &[String]) -> Result<Answer> {
    if let Some(answer) = answer_to(db, &order.id)? {
        return Ok(Answer::Done(answer));
    }
    if !order.id.starts_with("cmd_") || !ids::is_id(&order.id) {
        return Ok(Answer::Refused(format!("{:?} is not the id of a command", order.id)));
    }
    let Ok(command) = serde_json::from_value::<Command>(order.command.clone()) else {
        return Ok(Answer::Refused("this server cannot do that; it may be an older version".into()));
    };
    // The mailbox that somebody signs in with says who they are.
    let refused = match &command {
        Command::UpdateAccount { change, .. } if change.contains_key("server") => {
            Some("sign in to the account again to change its servers")
        }
        Command::UpdateAccount { id, change } if change.get("signsIn") == Some(&Value::Bool(true)) => {
            taken.contains(id).then_some("somebody else signs in with this mailbox")
        }
        Command::RemoveAccount { id } => {
            // Whoever has the password of the next one sees everything, so the user says which it is.
            let alone = "SELECT signs_in AND 1 = (SELECT sum(signs_in) FROM accounts)
                AND 1 < (SELECT count(*) FROM accounts) FROM accounts WHERE id = ?";
            let alone = one(db, alone, [id], |r| r.get(0))?.unwrap_or(false);
            alone.then_some("the user signs in with this mailbox, so allow another one first")
        }
        _ => None,
    };
    if let Some(why) = refused {
        return Ok(Answer::Refused(why.into()));
    }
    let actor = order.agent.clone().map_or(Actor::User, Actor::Agent);
    if let Some(name) = actor.agent() {
        agents::meet(db, name)?;
    }
    let by = By { id: order.id.clone(), actor, at: now() - order.age.max(0) };
    match attempt(db, || carry_out(db, &by, &command)) {
        Ok(answer) => {
            db.execute("INSERT INTO carried VALUES (?1, ?2, ?3)", params![by.id, now(), to_json(&answer)?])?;
            Ok(Answer::Done(answer))
        }
        Err(error) if is_ours(&error) => Err(error),
        Err(error) => Ok(Answer::Refused(error.to_string())),
    }
}

/// Whether something is wrong with this machine rather than with the order,
/// so that it may work the next time.
fn is_ours(error: &Error) -> bool {
    match error {
        Error::Database(error) => error.sqlite_error_code().is_some_and(|code| code != ErrorCode::ConstraintViolation),
        Error::Io(_) => true,
        _ => false,
    }
}
