use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

use super::{
    Actor, By, Item, Outcome, Store, activity::Batch, agents::check, all, drafts::passed_over, json, json_or_none, one,
    people, server, to_json, words,
};
use crate::{
    Attachment, DraftState, Error, Kind, Level, Look, Message, Note, Person, Place, Result, Thread, Verb, now,
};

/// The most conversations an agent may change with one command.
const BATCH_LIMIT: usize = 100;

/// How long somebody may be waiting for a sign-in code.
const CODE_LASTS: i64 = 3_600_000;

/// A conversation, and how many of its messages were seen by whoever names
/// it. Written `thr_x.4`; what would pass over mail nobody has seen is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct ThreadRef {
    pub id: String,
    pub seen: Option<u32>,
}

impl ThreadRef {
    /// Whether all `count` messages the conversation has by now were seen.
    pub fn check(&self, count: u32) -> Result<()> {
        if self.seen.is_some_and(|seen| seen < count) {
            return Err(Error::Refused("new messages arrived since you looked; read it again first".into()));
        }
        Ok(())
    }
}

impl From<&str> for ThreadRef {
    fn from(text: &str) -> ThreadRef {
        match text.split_once('.') {
            Some((id, seen)) => ThreadRef { id: id.to_owned(), seen: seen.parse().ok() },
            None => ThreadRef { id: text.to_owned(), seen: None },
        }
    }
}

impl From<String> for ThreadRef {
    fn from(text: String) -> ThreadRef {
        text.as_str().into()
    }
}

impl From<ThreadRef> for String {
    fn from(ThreadRef { id, seen }: ThreadRef) -> String {
        seen.map_or(id.clone(), |seen| format!("{id}.{seen}"))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Inbox,
    Later,
    Done,
    Screener,
    Sent,
    Spam,
    Trash,
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// Who is looking. An agent does not see accounts that are closed to it.
    pub actor: Actor,
    pub view: View,
    pub account_id: Option<String>,
    pub part: Option<Part>,
    pub unread: bool,
    pub limit: u32,
    pub offset: u32,
}

/// Letters by who sends them. What is pinned lies among those people wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    People,
    /// The next three together.
    Machines,
    /// Those with a sign-in code that somebody may be waiting for.
    Codes,
    /// What else concerns the user: a parcel, a bill.
    Notices,
    /// What they subscribed to.
    Newsletters,
}

impl Part {
    /// Which of the threads `t` belong to it at a time.
    pub(super) fn condition(self, at: i64) -> String {
        const MACHINES: &str = "NOT t.pinned AND t.kind NOT IN ('person', 'returned')";
        // Those few are looked up by themselves, so that an index is still enough to count the others.
        let code = format!(
            "t.rowid IN (SELECT rowid FROM threads WHERE place = 'inbox' AND sort_at > {0} AND date > {0} AND code IS NOT NULL)",
            at - CODE_LASTS
        );
        match self {
            Part::People => "(t.pinned OR t.kind IN ('person', 'returned'))".to_owned(),
            Part::Machines => format!("({MACHINES})"),
            Part::Codes => format!("({MACHINES} AND {code})"),
            Part::Notices => format!("(NOT t.pinned AND t.kind IN ('code', 'notice') AND NOT {code})"),
            Part::Newsletters => format!("(NOT t.pinned AND t.kind = 'newsletter' AND NOT {code})"),
        }
    }
}

/// A part of the inbox to clear at once. What is pinned stays, and so does a
/// code that somebody may be waiting for.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sweep {
    Notices,
    Newsletters,
    /// Everything nothing was added to for two weeks: how an old inbox starts
    /// afresh.
    Old,
}

impl Sweep {
    /// Which of the threads `t` it takes at a time.
    pub(super) fn condition(self, at: i64) -> String {
        match self {
            Sweep::Notices => Part::Notices.condition(at),
            Sweep::Newsletters => Part::Newsletters.condition(at),
            Sweep::Old => format!("(t.sort_at < {} AND NOT t.pinned)", at - 14 * 24 * 3_600_000),
        }
    }
}

/// Where a conversation goes, or what else becomes of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "to", rename_all = "camelCase")]
pub enum Change {
    Done,
    Inbox,
    /// Out of the way until then, or until someone answers.
    Later {
        until: Option<i64>,
    },
    Spam,
    Trash,
    Read,
    Unread,
    Pin,
    Unpin,
    /// New messages in it go straight to Done.
    Mute,
    /// It is back in the inbox, and so is what comes.
    Unmute,
    /// An empty note takes the note away.
    Note {
        text: String,
    },
}

impl Change {
    fn verb(&self) -> Verb {
        match self {
            Change::Done => Verb::Done,
            Change::Inbox => Verb::Inbox,
            Change::Later { .. } => Verb::Later,
            Change::Spam => Verb::Spam,
            Change::Trash => Verb::Trash,
            Change::Read => Verb::Read,
            Change::Unread => Verb::Unread,
            Change::Pin => Verb::Pin,
            Change::Unpin => Verb::Unpin,
            Change::Mute => Verb::Mute,
            Change::Unmute => Verb::Unmute,
            Change::Note { .. } => Verb::Note,
        }
    }

    /// Whether it takes the conversation out of the user's sight.
    fn puts_away(&self) -> bool {
        matches!(self, Change::Done | Change::Later { .. } | Change::Spam | Change::Trash | Change::Mute)
    }
}

/// What the user, an agent or the server decides about a conversation. The
/// activity log keeps it from before and after each change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct State {
    pub place: Place,
    pub later_until: Option<i64>,
    /// The ids of its messages in the server's inbox, for Undo to put back.
    pub inbox: Vec<String>,
    /// The ids of its unread messages.
    pub unread: Vec<String>,
    pub pinned: bool,
    pub muted: bool,
    pub note: Option<Note>,
}

pub(super) fn state(db: &Connection, id: &str) -> Result<State> {
    let inbox = all(
        db,
        "SELECT id FROM messages m WHERE thread_id = ? AND EXISTS (SELECT 1 FROM locations l
           JOIN mailboxes b ON b.id = l.mailbox_id WHERE l.message_id = m.id AND b.role = 'inbox') ORDER BY date",
        [id],
        |r| r.get(0),
    )?;
    let unread = all(db, "SELECT id FROM messages WHERE thread_id = ? AND unread ORDER BY date", [id], |r| r.get(0))?;
    one(db, "SELECT * FROM threads WHERE id = ?", [id], |r| {
        Ok(State {
            place: r.get("place")?,
            later_until: r.get("later_until")?,
            inbox,
            unread,
            pinned: r.get("pinned")?,
            muted: r.get("muted")?,
            note: json_or_none(r, "note")?,
        })
    })?
    .ok_or_else(|| Error::NotFound(id.to_owned()))
}

/// Of a conversation `t`, whether it was never seen but in Spam or Trash, and
/// nobody has answered it. Its Message-IDs are not noted then.
pub(super) const ONLY_THROWN: &str =
    "(t.place IN ('spam', 'trash') AND NOT EXISTS (SELECT 1 FROM refs WHERE refs.thread_id = t.id))";

/// Notes the Message-IDs of a conversation, for what belongs to it to find it.
/// Its own may be noted for another one, which has an answer to them.
pub(super) fn note_ids(db: &Connection, id: &str) -> Result<()> {
    db.prepare_cached(
        "INSERT OR REPLACE INTO refs (account_id, rfc_id, thread_id)
         SELECT account_id, rfc_id, thread_id FROM messages WHERE thread_id = ?",
    )?
    .execute([id])?;
    db.prepare_cached(
        "INSERT OR IGNORE INTO refs (account_id, rfc_id, thread_id)
         SELECT account_id, value, thread_id FROM messages, json_each(messages.refs) WHERE thread_id = ?",
    )?
    .execute([id])?;
    Ok(())
}

/// Deletes the messages `m` for which `which` is true of an id.
pub(super) fn forget(db: &Connection, which: &str, id: &str) -> Result<()> {
    let found = format!("DELETE FROM search WHERE rowid IN (SELECT row FROM messages m WHERE {which})");
    db.prepare_cached(&found)?.execute([id])?;
    db.prepare_cached(&format!("DELETE FROM messages AS m WHERE {which}"))?.execute([id])?;
    Ok(())
}

/// Changes a conversation that is `was` now, with what lists show of it.
pub(super) fn set_state(db: &Connection, id: &str, was: &State, state: &State) -> Result<()> {
    if was.place.is_thrown() && !state.place.is_thrown() {
        note_ids(db, id)?;
    }
    if state.unread != was.unread {
        db.prepare_cached("UPDATE messages SET unread = id IN (SELECT value FROM json_each(?2)) WHERE thread_id = ?1")?
            .execute(params![id, to_json(&state.unread)?])?;
    }
    db.prepare_cached(
        "UPDATE threads SET woken_at = CASE WHEN place = ?2 THEN woken_at END,
           sort_at = CASE WHEN place = ?2 THEN sort_at ELSE date END,
           unread = EXISTS (SELECT 1 FROM messages WHERE thread_id = ?1 AND unread),
           place = ?2, later_until = ?3, pinned = ?4, muted = ?5, note = ?6 WHERE id = ?1",
    )?
    .execute(params![
        id,
        state.place,
        state.later_until,
        state.pinned,
        state.muted,
        state.note.as_ref().map(to_json).transpose()?
    ])?;
    server::want(db, id, was.place, state.place, &state.inbox)
}

/// Changes one conversation and logs it, unless that changes nothing.
pub(super) fn change(
    db: &Connection,
    batch: &Batch,
    verb: Verb,
    id: &str,
    edit: impl FnOnce(&mut State),
) -> Result<()> {
    let before = state(db, id)?;
    let mut after = before.clone();
    edit(&mut after);
    if after != before {
        set_state(db, id, &before, &after)?;
        batch.log_thread(db, verb, id, &before, &after)?;
    }
    Ok(())
}

/// Works out what lists show about a conversation from its messages.
pub(super) fn refresh(db: &Connection, id: &str) -> Result<()> {
    struct Line {
        from: Person,
        recipients: Recipients,
        date: i64,
        kind: Kind,
        code: Option<String>,
        subject: String,
        snippet: String,
        unread: bool,
        outgoing: bool,
    }
    let lines = all(
        db,
        "SELECT m.*, coalesce(p.kind, m.kind) AS sorted, coalesce(nullif(m.from_name, ''), p.name, '') AS called
         FROM messages m LEFT JOIN people p ON p.address = m.from_address WHERE thread_id = ? ORDER BY date",
        [id],
        |r| {
            Ok(Line {
                from: Person::new(r.get::<_, String>("called")?, r.get::<_, String>("from_address")?),
                recipients: json(r, "recipients")?,
                date: r.get("date")?,
                kind: r.get("sorted")?,
                code: r.get("code")?,
                subject: r.get("subject")?,
                snippet: r.get("snippet")?,
                unread: r.get("unread")?,
                outgoing: r.get("outgoing")?,
            })
        },
    )?;
    let Some(last) = lines.last() else {
        db.execute("DELETE FROM threads WHERE id = ?", [id])?;
        return Ok(());
    };
    let received = lines.iter().rfind(|l| !l.outgoing);
    let mut senders: Vec<&str> = vec![];
    for line in &lines {
        let name = if line.outgoing { "" } else { line.from.sender(line.kind) };
        senders.retain(|other| *other != name);
        senders.push(name);
    }
    let recipients = if received.is_some() { vec![] } else { last.recipients.names() };
    let kind = if lines.iter().any(|l| l.kind == Kind::Person) { Kind::Person } else { received.unwrap_or(last).kind };
    let attachments: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM attachments a JOIN messages m ON m.id = a.message_id WHERE m.thread_id = ? AND NOT a.inline)",
        [id],
        |r| r.get(0),
    )?;
    db.prepare_cached(
        "UPDATE threads SET kind = ?2, senders = ?3, recipients = ?4, address = ?5, subject = ?6, snippet = ?7, date = ?8,
           sort_at = max(?8, ifnull(woken_at, 0)), sent_at = ?9, count = ?10, unread = ?11, has_attachments = ?12, code = ?13
         WHERE id = ?1",
    )?
    .execute(params![
        id,
        kind,
        to_json(&senders)?,
        to_json(&recipients)?,
        received.map_or("", |l| &l.from.address),
        lines[0].subject,
        last.snippet,
        last.date,
        lines.iter().rfind(|l| l.outgoing).map(|l| l.date),
        lines.len(),
        lines.iter().any(|l| l.unread),
        attachments,
        received.and_then(|l| l.code.as_ref()),
    ])?;
    Ok(())
}

pub(super) fn refresh_from(db: &Connection, address: &str) -> Result<()> {
    let ids: Vec<String> =
        all(db, "SELECT DISTINCT thread_id FROM messages WHERE from_address = ?", [address], |r| r.get(0))?;
    ids.iter().try_for_each(|id| refresh(db, id))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Recipients {
    pub to: Vec<Person>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cc: Vec<Person>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bcc: Vec<Person>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reply_to: Vec<Person>,
}

impl Recipients {
    /// Whom a letter went to, by name. One that is addressed to nobody went to those who got a copy.
    fn names(&self) -> Vec<&str> {
        let them = [&self.to, &self.cc, &self.bcc].into_iter().find(|them| !them.is_empty());
        them.into_iter().flatten().map(Person::display).collect()
    }
}

/// The columns [`read`] needs.
pub(super) const COLUMNS: &str = concat!(
    "t.*, (SELECT state FROM drafts d WHERE d.thread_id = t.id AND d.state <> 'sent' AND NOT ",
    passed_over!(),
    " ORDER BY updated_at DESC LIMIT 1) AS draft,
    CASE t.place WHEN 'done' THEN (SELECT max(at) FROM activity a WHERE a.thread_id = t.id AND a.at > t.date
      AND a.verb IN ('done', 'mute') AND NOT a.undone) END AS done_at,
    CASE t.address WHEN '' THEN (SELECT coalesce(m.recipients ->> '$.to[0].address', m.recipients ->> '$.cc[0].address',
      m.recipients ->> '$.bcc[0].address', '') FROM messages m WHERE m.thread_id = t.id ORDER BY m.date DESC LIMIT 1)
      ELSE t.address END AS other"
);

pub(super) fn read(row: &Row) -> rusqlite::Result<Thread> {
    Ok(Thread {
        id: row.get("id")?,
        account_id: row.get("account_id")?,
        place: row.get("place")?,
        kind: row.get("kind")?,
        senders: json(row, "senders")?,
        recipients: json(row, "recipients")?,
        address: row.get("other")?,
        subject: row.get("subject")?,
        snippet: row.get("snippet")?,
        date: row.get("date")?,
        unread: row.get("unread")?,
        pinned: row.get("pinned")?,
        muted: row.get("muted")?,
        count: row.get("count")?,
        has_attachments: row.get("has_attachments")?,
        later_until: row.get("later_until")?,
        woken: row.get::<_, Option<i64>>("woken_at")?.is_some(),
        code: row.get("code")?,
        note: json_or_none(row, "note")?,
        draft: row.get::<_, Option<DraftState>>("draft")?,
        done_at: row.get("done_at")?,
        found: None,
    })
}

/// Leaves out the accounts that are closed to agents, where one is looking.
pub(super) const OPEN_TO_AGENTS: &str = "t.account_id NOT IN (SELECT id FROM accounts WHERE agent_level = 'off')";

impl Store {
    pub fn threads(&self, filter: &Filter) -> Result<Vec<Thread>> {
        self.check(&filter.actor, Level::Read, filter.account_id.as_deref())?;
        let (condition, order) = match filter.view {
            View::Inbox => ("t.place = 'inbox'", "t.pinned DESC, t.sort_at DESC"),
            View::Later => ("t.place = 'later'", "t.later_until IS NULL, t.later_until, t.sort_at DESC"),
            View::Done => ("t.place = 'done'", "t.sort_at DESC"),
            View::Screener => ("t.place = 'screener'", "t.sort_at DESC"),
            View::Sent => ("t.sent_at IS NOT NULL AND t.place NOT IN ('spam', 'trash')", "t.sent_at DESC"),
            View::Spam => ("t.place = 'spam'", "t.sort_at DESC"),
            View::Trash => ("t.place = 'trash'", "t.sort_at DESC"),
        };
        // What the user sent is listed with their own words, whom those went to and when, whatever came back since.
        let sent = filter.view == View::Sent;
        let (own, letter) = match sent {
            true => (
                ", m.snippet AS own_snippet, m.recipients AS own_recipients",
                "JOIN messages m ON m.row =
                   (SELECT row FROM messages WHERE thread_id = t.id AND outgoing ORDER BY date DESC LIMIT 1)",
            ),
            false => ("", ""),
        };
        let part = filter.part.map_or("TRUE".to_owned(), |part| part.condition(now()));
        all(
            &self.db,
            &format!(
                "SELECT {COLUMNS}{own} FROM threads t {letter}
                 WHERE {condition} AND {part} AND t.account_id = ifnull(?1, t.account_id)
                   AND (NOT ?2 OR t.unread) AND (NOT ?5 OR {OPEN_TO_AGENTS})
                 ORDER BY {order} LIMIT ?3 OFFSET ?4",
            ),
            params![filter.account_id, filter.unread, filter.limit, filter.offset, filter.actor.agent().is_some()],
            |row| {
                let thread = read(row)?;
                if !sent {
                    return Ok(thread);
                }
                let recipients: Recipients = json(row, "own_recipients")?;
                Ok(Thread {
                    date: row.get("sent_at")?,
                    snippet: row.get("own_snippet")?,
                    recipients: recipients.names().into_iter().map(str::to_owned).collect(),
                    ..thread
                })
            },
        )
    }

    pub fn thread(&self, id: &str) -> Result<Thread> {
        one(&self.db, &format!("SELECT {COLUMNS} FROM threads t WHERE id = ?"), [id], read)?
            .ok_or_else(|| Error::NotFound(id.to_owned()))
    }

    /// Its messages, oldest first.
    pub fn messages(&self, thread_id: &str) -> Result<Vec<Message>> {
        self.read_messages("thread_id = ? ORDER BY date, m.row", thread_id)
    }

    pub fn message(&self, id: &str) -> Result<Message> {
        self.read_messages("id = ?", id)?.pop().ok_or_else(|| Error::NotFound(id.to_owned()))
    }

    fn read_messages(&self, which: &str, id: &str) -> Result<Vec<Message>> {
        let sql = format!(
            "SELECT m.*, b.held, b.text, b.history, b.html FROM messages m LEFT JOIN bodies b ON b.row = m.row WHERE {which}"
        );
        let mut messages = all(&self.db, &sql, [id], |r| {
            let recipients: Recipients = json(r, "recipients")?;
            let words = words::read(r)?;
            Ok(Message {
                id: r.get("id")?,
                thread_id: r.get("thread_id")?,
                account_id: r.get("account_id")?,
                from: Person::new(r.get::<_, String>("from_name")?, r.get::<_, String>("from_address")?),
                to: recipients.to,
                cc: recipients.cc,
                bcc: recipients.bcc,
                reply_to: recipients.reply_to,
                subject: r.get("subject")?,
                date: r.get("date")?,
                kind: r.get("kind")?,
                code: r.get("code")?,
                snippet: r.get("snippet")?,
                text: words.text,
                history: words.history,
                html: words.html,
                unread: r.get("unread")?,
                outgoing: r.get("outgoing")?,
                held: words.held,
                attachments: vec![],
                unsubscribe: json_or_none(r, "unsubscribe")?,
                rfc_id: r.get("rfc_id")?,
                references: json(r, "refs")?,
            })
        })?;
        for message in &mut messages {
            message.attachments = self.attachments(&message.id)?;
        }
        Ok(messages)
    }

    /// The newest message there is, to ask later what came after it.
    pub fn last_row(&self) -> Result<i64> {
        Ok(self.db.query_row("SELECT ifnull(max(row), 0) FROM messages", [], |r| r.get(0))?)
    }

    /// Unread messages from others that came in after `row`, each with its
    /// own row, oldest first. Mail that was there before Lihua did not come in,
    /// and mail an agent may not read is left out for one.
    pub fn arrived_after(&self, actor: &Actor, row: i64) -> Result<Vec<(i64, Message)>> {
        let rows: Vec<(i64, String)> = all(
            &self.db,
            &format!(
                "SELECT m.row, m.id FROM messages m JOIN threads t ON t.id = m.thread_id
                 WHERE m.row > ?1 AND m.news AND m.unread AND NOT m.outgoing AND t.place IN ('inbox', 'screener')
                   AND (NOT ?2 OR {OPEN_TO_AGENTS})
                 ORDER BY m.row"
            ),
            params![row, actor.agent().is_some()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        rows.into_iter().map(|(row, id)| Ok((row, self.message(&id)?))).collect()
    }

    pub fn attachment(&self, id: &str) -> Result<Attachment> {
        one(&self.db, "SELECT * FROM attachments WHERE id = ?", [id], |r| self.read_attachment(r))?
            .ok_or_else(|| Error::NotFound(id.to_owned()))
    }

    fn attachments(&self, message_id: &str) -> Result<Vec<Attachment>> {
        let sql = "SELECT * FROM attachments WHERE message_id = ? ORDER BY position";
        all(&self.db, sql, [message_id], |r| self.read_attachment(r))
    }

    fn read_attachment(&self, r: &Row) -> rusqlite::Result<Attachment> {
        let (message_id, name): (String, String) = (r.get("message_id")?, r.get("name")?);
        let path = self.place(&message_id, r.get("position")?, &name);
        Ok(Attachment {
            id: r.get("id")?,
            message_id,
            name,
            mime: r.get("mime")?,
            size: r.get("size")?,
            inline: r.get("inline")?,
            content_id: r.get("content_id")?,
            path: r.get::<_, bool>("here")?.then(|| path.to_string_lossy().into_owned()),
        })
    }

    /// The conversations a sweep takes out of the inbox: those that were counted
    /// when the user looked. What came in since stays, also while they go.
    pub fn sweep(&self, sweep: Sweep, account_id: Option<&str>, look: Look) -> Result<Vec<ThreadRef>> {
        all(
            &self.db,
            &format!(
                "SELECT id, count FROM threads t WHERE place = 'inbox' AND {} AND account_id = ifnull(?1, account_id)
                   AND id NOT IN (SELECT thread_id FROM messages WHERE row > ?2)",
                sweep.condition(look.at)
            ),
            params![account_id, look.row],
            |r| Ok(ThreadRef { id: r.get(0)?, seen: Some(r.get(1)?) }),
        )
    }

    /// Brings back what was put off until now. On a device the server does that,
    /// and tells of it.
    pub fn wake(&mut self, now: i64) -> Result<Vec<String>> {
        if self.follows {
            return Ok(vec![]);
        }
        self.write(|tx| {
            let due: Vec<String> =
                all(tx, "SELECT id FROM threads WHERE place = 'later' AND later_until <= ?", [now], |r| r.get(0))?;
            for id in &due {
                tx.execute(
                    "UPDATE threads SET place = 'inbox', later_until = NULL, woken_at = ?2, sort_at = max(sort_at, ?2) WHERE id = ?1",
                    params![id, now],
                )?;
            }
            Ok(due)
        })
    }
}

pub(super) fn act(
    db: &Connection,
    by: &By,
    change: &Change,
    threads: &[ThreadRef],
    reason: Option<&str>,
) -> Result<Outcome> {
    if matches!(by.actor, Actor::Agent(_)) && threads.len() > BATCH_LIMIT {
        return Err(Error::Refused(format!(
            "that is {} conversations; an agent may change {BATCH_LIMIT} at a time, so the user can follow",
            threads.len()
        )));
    }
    check(db, &by.actor, Level::Triage, None)?;
    let mut batch = Batch::new(by, reason);
    for wanted in threads {
        let subject = one(
            db,
            &format!("SELECT subject, count, account_id FROM threads t WHERE id = ?1 AND (NOT ?2 OR {OPEN_TO_AGENTS})"),
            params![wanted.id, by.actor.agent().is_some()],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?, r.get::<_, String>(2)?)),
        )?;
        let allowed = match &subject {
            None => Err(Error::Refused("no such conversation".into())),
            Some((_, count, account)) => check(db, &by.actor, Level::Triage, Some(account))
                .and_then(|()| if change.puts_away() { wanted.check(*count) } else { Ok(()) }),
        };
        let error = allowed.err().map(|error| error.to_string());
        match change {
            _ if error.is_some() => {}
            Change::Read => mark_read(db, &batch, wanted)?,
            Change::Unread => mark_unread(db, &batch, &wanted.id)?,
            _ => {
                if matches!(change, Change::Inbox) {
                    people::pardon(db, &batch, &wanted.id)?;
                }
                self::change(db, &batch, change.verb(), &wanted.id, |state| apply(change, state, by))?
            }
        }
        batch.items.push(Item { id: wanted.id.clone(), subject: subject.map(|s| s.0).unwrap_or_default(), error });
    }
    Ok(batch.outcome())
}

fn apply(change: &Change, state: &mut State, by: &By) {
    let mut go = |place, later_until| (state.place, state.later_until) = (place, later_until);
    match change {
        Change::Done => go(Place::Done, None),
        Change::Inbox => go(Place::Inbox, None),
        Change::Later { until } => go(Place::Later, *until),
        Change::Spam => go(Place::Spam, None),
        Change::Trash => go(Place::Trash, None),
        Change::Pin => state.pinned = true,
        Change::Unpin => state.pinned = false,
        Change::Mute => {
            state.muted = true;
            go(Place::Done, None);
        }
        Change::Unmute => {
            state.muted = false;
            if state.place == Place::Done {
                state.place = Place::Inbox;
            }
        }
        Change::Note { text } => {
            let text = text.trim();
            state.note = (!text.is_empty()).then(|| Note {
                text: text.to_owned(),
                agent: by.actor.agent().map(str::to_owned),
                at: by.at,
            });
        }
        Change::Read | Change::Unread => {}
    }
    if matches!(change, Change::Done | Change::Mute | Change::Spam | Change::Trash) {
        state.unread.clear();
    }
}

/// Marks its messages read, but for those that came after someone looked.
fn mark_read(db: &Connection, batch: &Batch, wanted: &ThreadRef) -> Result<()> {
    let seen: Vec<String> = all(
        db,
        "SELECT id FROM messages WHERE thread_id = ? ORDER BY row LIMIT ?",
        params![wanted.id, wanted.seen.map_or(-1, i64::from)],
        |r| r.get(0),
    )?;
    change(db, batch, Verb::Read, &wanted.id, |state| state.unread.retain(|id| !seen.contains(id)))
}

/// Marks its last received message unread, as if it had just come.
fn mark_unread(db: &Connection, batch: &Batch, id: &str) -> Result<()> {
    let last: Option<String> = one(
        db,
        "SELECT id FROM messages WHERE thread_id = ? AND NOT outgoing ORDER BY date DESC LIMIT 1",
        [id],
        |r| r.get(0),
    )?;
    change(db, batch, Verb::Unread, id, |state| {
        if state.unread.is_empty() {
            state.unread.extend(last);
        }
    })
}
