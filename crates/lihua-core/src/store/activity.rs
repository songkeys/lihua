use std::{cell::Cell, collections::BTreeSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{By, Command, Store, View, agents, all, folders, from_json, one, people, threads, to_json};
use crate::{Activity, Draft, Error, Level, Message, Place, Result, Verb, ids, now};

/// Who is doing something.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Actor {
    #[default]
    User,
    Agent(String),
}

impl Actor {
    pub fn agent(&self) -> Option<&str> {
        match self {
            Actor::User => None,
            Actor::Agent(name) => Some(name),
        }
    }
}

/// What a command did, item by item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// Undoes it all. `None` when it changed nothing.
    pub batch: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub subject: String,
    /// Why it was left as it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Outcome {
    pub fn failed(&self) -> usize {
        self.items.iter().filter(|i| i.error.is_some()).count()
    }
}

/// What an agent reads, for the user to know of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reading {
    /// The letters in a place.
    List(View),
    /// What a search found.
    Search(String),
    /// A conversation, by its id.
    Open(String),
    /// A file, by its id.
    Fetch(String),
}

/// The verbs for these. An agent that asks for the same again within
/// [`AGAIN`] is not telling the user anything new, and after [`KEPT`] nobody
/// asks any more.
pub(super) const READINGS: &str = "('list', 'search', 'open', 'fetch')";
const AGAIN: i64 = 3_600_000;
const KEPT: i64 = 30 * 24 * 3_600_000;

/// The changes one command makes, logged under its id.
pub(super) struct Batch<'a> {
    by: &'a By,
    reason: Option<&'a str>,
    logged: Cell<u32>,
    pub items: Vec<Item>,
}

/// One row of the log, before it is written.
#[derive(Default)]
struct Entry<'a> {
    thread_id: Option<&'a str>,
    draft_id: Option<&'a str>,
    address: Option<&'a str>,
    subject: &'a str,
    who: &'a str,
    before: Option<String>,
    after: Option<String>,
}

impl<'a> Batch<'a> {
    pub fn new(by: &'a By, reason: Option<&'a str>) -> Batch<'a> {
        let reason = reason.map(str::trim).filter(|r| !r.is_empty());
        Batch { by, reason, logged: Cell::new(0), items: vec![] }
    }

    fn log(&self, db: &Connection, verb: Verb, entry: Entry) -> Result<()> {
        // The same command gives its entries the same ids wherever it runs.
        let n = self.logged.replace(self.logged.get() + 1);
        db.prepare_cached(
            "INSERT INTO activity (id, batch, at, agent, verb, thread_id, draft_id, address, subject, who, reason, before, after)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        )?
        .execute(params![
            ids::derived("act", &[&self.by.id, &n.to_string()]),
            self.by.id,
            self.by.at,
            self.by.actor.agent(),
            verb,
            entry.thread_id,
            entry.draft_id,
            entry.address,
            entry.subject,
            entry.who,
            self.reason,
            entry.before,
            entry.after,
        ])?;
        Ok(())
    }

    pub fn log_thread(
        &self,
        db: &Connection,
        verb: Verb,
        id: &str,
        before: &threads::State,
        after: &threads::State,
    ) -> Result<()> {
        let (subject, who) = conversation(db, id)?;
        let (before, after) = (Some(to_json(before)?), Some(to_json(after)?));
        self.log(
            db,
            verb,
            Entry { thread_id: Some(id), subject: &subject, who: &who, before, after, ..Entry::default() },
        )
    }

    pub fn log_person(
        &self,
        db: &Connection,
        verb: Verb,
        before: &people::Contact,
        after: &people::Contact,
    ) -> Result<()> {
        let who = if before.name.is_empty() { &before.address } else { &before.name };
        self.log(
            db,
            verb,
            Entry {
                address: Some(&before.address),
                subject: &before.address,
                who,
                before: Some(to_json(before)?),
                after: Some(to_json(after)?),
                ..Entry::default()
            },
        )
    }

    /// What happens to a draft is not undone here: a draft has its own way back.
    pub fn log_draft(&self, db: &Connection, verb: Verb, draft: &Draft) -> Result<()> {
        let who = draft.to.iter().map(|p| p.display()).collect::<Vec<_>>().join(", ");
        let address = if let [one] = &draft.to[..] { Some(&*one.address) } else { None };
        self.log(
            db,
            verb,
            Entry {
                draft_id: Some(&draft.id),
                thread_id: draft.thread_id.as_deref(),
                address,
                subject: &draft.subject,
                who: &who,
                ..Entry::default()
            },
        )
    }

    /// Something that happened outside the store and cannot be taken back.
    pub fn log_message(&self, db: &Connection, verb: Verb, message: &Message) -> Result<()> {
        self.log(
            db,
            verb,
            Entry {
                thread_id: Some(&message.thread_id),
                address: Some(&message.from.address),
                subject: &message.subject,
                who: message.from.sender(message.kind),
                ..Entry::default()
            },
        )
    }

    fn log_reading(&self, db: &Connection, reading: &Reading) -> Result<()> {
        let About { verb, thread_id, subject, who, folder } = about(db, reading)?;
        let after = folder.map(|name| to_json(&Folders { folders: [(name, String::new())].into() })).transpose()?;
        let thread_id = thread_id.as_deref();
        self.log(db, verb, Entry { thread_id, subject: &subject, who: &who, after, ..Entry::default() })
    }

    pub fn outcome(self) -> Outcome {
        Outcome { batch: (self.logged.get() > 0).then(|| self.by.id.clone()), items: self.items }
    }
}

/// What a conversation is about, and who is in it.
fn conversation(db: &Connection, id: &str) -> Result<(String, String)> {
    let sql = "SELECT subject, senders, recipients FROM threads WHERE id = ?";
    let row = one(db, sql, [id], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
    let (subject, senders, recipients) = row.ok_or_else(|| Error::NotFound(id.to_owned()))?;
    let names: Vec<String> = [from_json::<Vec<_>>(&senders)?, from_json(&recipients)?].concat();
    Ok((subject, names.into_iter().filter(|name| !name.is_empty()).collect::<Vec<_>>().join(", ")))
}

/// What the log says of something an agent reads.
struct About {
    verb: Verb,
    thread_id: Option<String>,
    subject: String,
    who: String,
    folder: Option<String>,
}

fn about(db: &Connection, reading: &Reading) -> Result<About> {
    let blank = |verb, subject| About { verb, subject, thread_id: None, who: String::new(), folder: None };
    Ok(match reading {
        Reading::List(View::Folder(name)) => About { folder: Some(name.clone()), ..blank(Verb::List, name.clone()) },
        Reading::List(view) => blank(Verb::List, serde_json::to_value(view)?.as_str().unwrap_or_default().to_owned()),
        Reading::Search(text) => blank(Verb::Search, text.trim().to_owned()),
        Reading::Open(thread) => {
            let (subject, who) = conversation(db, thread)?;
            About { thread_id: Some(thread.clone()), who, ..blank(Verb::Open, subject) }
        }
        Reading::Fetch(file) => {
            let sql =
                "SELECT a.name, m.thread_id FROM attachments a JOIN messages m ON m.id = a.message_id WHERE a.id = ?";
            let of: Option<(String, String)> = one(db, sql, [file], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let (name, thread) = of.ok_or_else(|| Error::NotFound(file.clone()))?;
            let (_, who) = conversation(db, &thread)?;
            About { thread_id: Some(thread), who, ..blank(Verb::Fetch, name) }
        }
    })
}

/// Writes down what an agent reads.
pub(super) fn read(db: &Connection, by: &By, readings: &[Reading]) -> Result<()> {
    agents::check(db, &by.actor, Level::Read, None)?;
    let batch = Batch::new(by, None);
    readings.iter().try_for_each(|reading| batch.log_reading(db, reading))
}

/// The part of what is kept of a change, or of a list that was read, that says
/// which folders it is about.
#[derive(Default, Serialize, Deserialize)]
struct Folders {
    folders: BTreeSet<(String, String)>,
}

/// The folder that something went into or lies in, or else came out of.
fn folder(verb: Verb, before: Option<String>, after: Option<String>) -> rusqlite::Result<Option<String>> {
    if !matches!(verb, Verb::File | Verb::Unfile | Verb::List) {
        return Ok(None);
    }
    let names = |state: Option<String>| -> rusqlite::Result<BTreeSet<String>> {
        let Folders { folders } = state.map_or(Ok(Folders::default()), |state| from_json(&state))?;
        Ok(folders.into_iter().map(|(name, _)| name).collect())
    };
    let (before, after) = (names(before)?, names(after)?);
    Ok(after.difference(&before).chain(before.difference(&after)).next().cloned())
}

/// Whether an entry `a` of the log is about accounts that are open to agents,
/// and no other. What cannot be told to belong to any is not for them either.
const OPEN_TO_AGENTS: &str = "(SELECT ifnull(min(agent_level <> 'off'), FALSE) FROM accounts WHERE id IN (
    SELECT account_id FROM threads WHERE id = a.thread_id
    UNION ALL SELECT account_id FROM drafts WHERE id = a.draft_id
    UNION ALL SELECT account_id FROM threads WHERE ifnull(a.thread_id, a.draft_id) IS NULL AND address = a.address))";

/// Whether what an entry `a` of the log says can be taken back at all. The
/// conversation may be gone.
const UNDOABLE: &str = "(before IS NOT NULL AND (a.thread_id IS NULL OR a.thread_id IN (SELECT id FROM threads)))";

impl Store {
    /// What was done, newest first and as `actor` may read it: by everyone, or
    /// only by agents.
    pub fn activity(&self, actor: &Actor, agents_only: bool, limit: u32) -> Result<Vec<Activity>> {
        self.check(actor, Level::Read, None)?;
        self.read_activity(
            &format!("verb NOT IN {READINGS} AND (NOT ?2 OR agent IS NOT NULL) AND (NOT ?3 OR {OPEN_TO_AGENTS})"),
            params![limit, agents_only, actor.agent().is_some()],
        )
    }

    /// What agents did, and what they read for it, newest first.
    pub fn agents_at_work(&self, limit: u32) -> Result<Vec<Activity>> {
        self.read_activity("agent IS NOT NULL", [limit])
    }

    /// What was done to one conversation, newest first.
    pub fn thread_activity(&self, thread_id: &str, limit: u32) -> Result<Vec<Activity>> {
        self.read_activity(&format!("verb NOT IN {READINGS} AND thread_id = ?2"), params![limit, thread_id])
    }

    /// Has the user know what `actor` reads, if that is an agent. What it read
    /// a moment ago, and is as it was then, stands there already.
    pub fn note_readings(&mut self, actor: &Actor, readings: Vec<Reading>) -> Result<()> {
        let Some(agent) = actor.agent() else { return Ok(()) };
        let mut news = vec![];
        for reading in readings {
            let About { verb, thread_id, subject, .. } = about(&self.db, &reading)?;
            let sql = "SELECT 1 FROM activity WHERE agent = ?1 AND verb = ?2 AND thread_id IS ?3 AND subject = ?4
                AND at > max(?5, ifnull((SELECT date FROM threads WHERE id = ?3), 0))";
            let there = params![agent, verb, thread_id, subject, now() - AGAIN];
            if !self.db.prepare_cached(sql)?.exists(there)? {
                news.push(reading);
            }
        }
        if news.is_empty() { Ok(()) } else { self.order(actor, Command::Read { readings: news }) }
    }

    /// Forgets what agents read long ago.
    pub(super) fn forget_readings(&self) -> Result<()> {
        self.db.execute(&format!("DELETE FROM activity WHERE at < ? AND verb IN {READINGS}"), [now() - KEPT])?;
        Ok(())
    }

    fn read_activity(&self, condition: &str, params: impl rusqlite::Params) -> Result<Vec<Activity>> {
        all(
            &self.db,
            &format!(
                "SELECT *, {UNDOABLE} AS undoable FROM activity a WHERE {condition} ORDER BY at DESC, row DESC LIMIT ?1"
            ),
            params,
            |r| {
                let verb = r.get("verb")?;
                Ok(Activity {
                    id: r.get("id")?,
                    batch: r.get("batch")?,
                    at: r.get("at")?,
                    agent: r.get("agent")?,
                    verb,
                    thread_id: r.get("thread_id")?,
                    draft_id: r.get("draft_id")?,
                    address: r.get("address")?,
                    folder: folder(verb, r.get("before")?, r.get("after")?)?,
                    subject: r.get("subject")?,
                    who: r.get("who")?,
                    reason: r.get("reason")?,
                    undoable: r.get("undoable")?,
                    undone: r.get("undone")?,
                })
            },
        )
    }

    /// The last thing `actor` did that can still be undone.
    pub fn last_batch(&self, actor: &Actor) -> Result<Option<String>> {
        one(
            &self.db,
            &format!(
                "SELECT batch FROM activity a WHERE agent IS ? AND {UNDOABLE} AND NOT undone
                 ORDER BY at DESC, row DESC LIMIT 1"
            ),
            [actor.agent()],
            |r| r.get(0),
        )
    }
}

/// Takes back what is logged under an id: one change, or all of a command's.
pub(super) fn undo(db: &Connection, by: &By, id: &str) -> Result<Outcome> {
    agents::check(db, &by.actor, Level::Triage, None)?;
    let column = if id.starts_with("act_") { "id" } else { "batch" };
    let sql =
        format!("SELECT * FROM activity a WHERE {column} = ?1 AND (NOT ?2 OR {OPEN_TO_AGENTS}) ORDER BY row DESC");
    let rows = all(db, &sql, params![id, by.actor.agent().is_some()], |r| {
        Ok(Logged {
            id: r.get("id")?,
            agent: r.get("agent")?,
            thread_id: r.get("thread_id")?,
            subject: r.get("subject")?,
            before: r.get("before")?,
            after: r.get("after")?,
            undone: r.get("undone")?,
        })
    })?;
    if rows.is_empty() {
        return Err(Error::NotFound(id.to_owned()));
    }
    let mut items = vec![];
    for row in rows {
        let error = match take_back(db, &by.actor, &row) {
            Ok(()) => None,
            Err(Error::Refused(why)) => Some(why),
            Err(error) => return Err(error),
        };
        items.push(Item { id: row.thread_id.unwrap_or(row.id), subject: row.subject, error });
    }
    Ok(Outcome { batch: None, items })
}

/// A row of the log, for Undo.
struct Logged {
    id: String,
    agent: Option<String>,
    thread_id: Option<String>,
    subject: String,
    before: Option<String>,
    after: Option<String>,
    undone: bool,
}

/// Takes back one change, or refuses and says why.
fn take_back(db: &Connection, actor: &Actor, row: &Logged) -> Result<()> {
    let refuse = |why: &str| Err(Error::Refused(why.to_owned()));
    if actor.agent().is_some() && row.agent.as_deref() != actor.agent() {
        return refuse("someone else did this");
    }
    if row.undone {
        return refuse("already undone");
    }
    let (Some(before), Some(after)) = (&row.before, &row.after) else {
        return refuse("this cannot be undone");
    };
    if let Some(thread) = &row.thread_id {
        let account: Option<String> = one(db, "SELECT account_id FROM threads WHERE id = ?", [thread], |r| r.get(0))?;
        let Some(account) = account else { return refuse("the conversation is gone") };
        agents::check(db, actor, Level::Triage, Some(&account))?;
        let now = threads::state(db, thread)?;
        let mut back = restore(&from_json(before)?, &from_json(after)?, &now);
        let folders = folders::of(db, &account)?;
        back.folders.retain(|(name, _)| folders.contains(name));
        if back == now {
            return refuse("it has changed since");
        }
        threads::set_state(db, thread, &now, &back)?;
    } else {
        let person: people::Contact = from_json(before)?;
        people::check(db, actor, &person.address)?;
        people::set(db, &person.address, person.standing, person.kind)?;
        threads::refresh_from(db, &person.address)?;
    }
    db.prepare_cached("UPDATE activity SET undone = 1 WHERE id = ?")?.execute([&row.id])?;
    Ok(())
}

/// `now` with everything the change did taken back, as far as it still holds.
fn restore(before: &threads::State, after: &threads::State, now: &threads::State) -> threads::State {
    let mut back = now.clone();
    // Mail that came since stays where the user can see it.
    let news = now.unread.iter().any(|id| !after.unread.contains(id) && !before.unread.contains(id));
    let hides = news && !matches!(before.place, Place::Inbox | Place::Screener);
    if (now.place, now.later_until) == (after.place, after.later_until) && !hides {
        (back.place, back.later_until) = (before.place, before.later_until);
        if back.place != now.place {
            back.inbox = before.inbox.clone();
        }
    }
    if now.pinned == after.pinned {
        back.pinned = before.pinned.clone();
    }
    let (added, taken) = (&after.folders - &before.folders, &before.folders - &after.folders);
    back.folders = &(&now.folders - &added) | &taken;
    if now.muted == after.muted {
        back.muted = before.muted;
    }
    if now.note == after.note {
        back.note = before.note.clone();
    }
    back.unread.retain(|id| before.unread.contains(id) || !after.unread.contains(id));
    let read: Vec<_> =
        before.unread.iter().filter(|id| !after.unread.contains(id) && !now.unread.contains(id)).cloned().collect();
    back.unread.extend(read);
    back
}
