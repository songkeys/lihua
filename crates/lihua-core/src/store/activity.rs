use std::cell::RefCell;

use rusqlite::{Connection, params};
use serde::Serialize;

use super::{Store, agents, all, from_json, one, people, threads, to_json};
use crate::{Activity, Draft, Error, Level, Message, Place, Result, Verb, ids};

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
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outcome {
    /// Undoes it all. `None` when it changed nothing.
    pub batch: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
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

/// The changes one command makes, logged under one id.
pub(super) struct Batch {
    id: String,
    agent: Option<String>,
    reason: Option<String>,
    at: i64,
    pub items: Vec<Item>,
    logged: RefCell<bool>,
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

impl Batch {
    pub fn new(actor: &Actor, reason: Option<&str>) -> Batch {
        Batch {
            id: ids::fresh("bat"),
            agent: actor.agent().map(str::to_owned),
            reason: reason.map(str::trim).filter(|r| !r.is_empty()).map(str::to_owned),
            at: crate::now(),
            items: vec![],
            logged: RefCell::new(false),
        }
    }

    fn log(&self, db: &Connection, verb: Verb, entry: Entry) -> Result<()> {
        db.prepare_cached(
            "INSERT INTO activity (id, batch, at, agent, verb, thread_id, draft_id, address, subject, who, reason, before, after)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        )?
        .execute(params![
            ids::fresh("act"),
            self.id,
            self.at,
            self.agent,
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
        self.logged.replace(true);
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
        let (subject, senders, recipients): (String, String, String) =
            db.query_row("SELECT subject, senders, recipients FROM threads WHERE id = ?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
        let names = |json: &str| {
            from_json::<Vec<String>>(json).map(|n| n.into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>())
        };
        let who = [names(&senders)?, names(&recipients)?].concat().join(", ");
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
        self.log(
            db,
            verb,
            Entry {
                draft_id: Some(&draft.id),
                thread_id: draft.thread_id.as_deref(),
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
                who: message.from.display(),
                ..Entry::default()
            },
        )
    }

    pub fn outcome(self) -> Outcome {
        Outcome { batch: self.logged.into_inner().then_some(self.id), items: self.items }
    }
}

impl Store {
    /// The log, newest first: everyone's, or only what agents did.
    pub fn activity(&self, agents_only: bool, limit: u32) -> Result<Vec<Activity>> {
        self.read_activity("(NOT ?1 OR agent IS NOT NULL)", params![agents_only, limit])
    }

    /// What was done to one conversation, newest first.
    pub fn thread_activity(&self, thread_id: &str, limit: u32) -> Result<Vec<Activity>> {
        self.read_activity("thread_id = ?1", params![thread_id, limit])
    }

    fn read_activity(&self, condition: &str, params: impl rusqlite::Params) -> Result<Vec<Activity>> {
        all(&self.db, &format!("SELECT * FROM activity WHERE {condition} ORDER BY row DESC LIMIT ?2"), params, |r| {
            Ok(Activity {
                id: r.get("id")?,
                batch: r.get("batch")?,
                at: r.get("at")?,
                agent: r.get("agent")?,
                verb: r.get("verb")?,
                thread_id: r.get("thread_id")?,
                draft_id: r.get("draft_id")?,
                subject: r.get("subject")?,
                who: r.get("who")?,
                reason: r.get("reason")?,
                undoable: r.get::<_, Option<String>>("before")?.is_some(),
                undone: r.get("undone")?,
            })
        })
    }

    /// Takes back one logged change (`act_…`) or everything a command did
    /// (`bat_…`). What has changed again since is left alone and says so.
    pub fn undo(&mut self, actor: &Actor, id: &str) -> Result<Outcome> {
        self.check(actor, Level::Triage, None)?;
        let column = if id.starts_with("bat_") { "batch" } else { "id" };
        self.write(|tx| {
            let rows = all(tx, &format!("SELECT * FROM activity WHERE {column} = ? ORDER BY row DESC"), [id], |r| {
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
                let error = match take_back(tx, actor, &row) {
                    Ok(()) => None,
                    Err(Error::Refused(why)) => Some(why),
                    Err(error) => return Err(error),
                };
                items.push(Item { id: row.thread_id.unwrap_or(row.id), subject: row.subject, error });
            }
            Ok(Outcome { batch: None, items })
        })
    }

    /// The last thing `actor` did that can still be undone.
    pub fn last_batch(&self, actor: &Actor) -> Result<Option<String>> {
        one(
            &self.db,
            "SELECT batch FROM activity WHERE agent IS ? AND before IS NOT NULL AND NOT undone ORDER BY row DESC LIMIT 1",
            [actor.agent()],
            |r| r.get(0),
        )
    }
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
        let back = restore(&from_json(before)?, &from_json(after)?, &now);
        if back == now {
            return refuse("it has changed since");
        }
        threads::set_state(db, thread, &back)?;
    } else {
        let person: people::Contact = from_json(before)?;
        people::check(db, actor, &person.address)?;
        people::set(db, &person.address, person.standing, person.kind)?;
        threads::refresh_from(db, &person.address)?;
    }
    db.execute("UPDATE activity SET undone = 1 WHERE id = ?", [&row.id])?;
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
        back.pinned = before.pinned;
    }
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
