use std::collections::{BTreeSet, HashMap};

use jiff::tz::TimeZone;
use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

use super::{
    Actor, By, Item, Outcome, Store, activity::Batch, agents::check, all, drafts::passed_over, folders, json,
    json_or_none, one, people, server, to_json, words,
};
use crate::{
    Answer, Attachment, DraftState, Enclosure, Error, Kind, Level, Look, Meeting, Message, Method, Note, Person, Place,
    Result, Thread, Verb, now, subject,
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Inbox,
    Later,
    Done,
    Pinned,
    Screener,
    Sent,
    Spam,
    Trash,
    /// What is in a folder of the user's, by its name.
    Folder(String),
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// Who is looking. An agent does not see accounts that are closed to it.
    pub actor: Actor,
    pub view: View,
    pub account_id: Option<String>,
    pub part: Option<Part>,
    /// Only what comes first, or only the rest.
    pub priority: Option<bool>,
    pub unread: bool,
    pub limit: u32,
    pub offset: u32,
}

/// Which of the threads `t` come before all others in the inbox: a priority
/// sender wrote in them. What is pinned has a place of its own.
pub(super) const PRIORITY: &str = "(t.priority IS NOT NULL AND NOT t.pinned)";

/// Letters by who sends them. What is pinned lies among those people wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    People,
    /// What asks the user to a meeting, whoever sent it.
    Invitations,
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
        const MACHINES: &str = "NOT t.pinned AND t.kind NOT IN ('person', 'returned', 'invitation')";
        // Those few are looked up by themselves, so that an index is still enough to count the others.
        let code = format!(
            "t.rowid IN (SELECT rowid FROM threads WHERE place = 'inbox' AND sort_at > {0} AND date > {0} AND code IS NOT NULL)",
            at - CODE_LASTS
        );
        match self {
            Part::People => "(t.pinned OR t.kind IN ('person', 'returned'))".to_owned(),
            Part::Invitations => "(NOT t.pinned AND t.kind = 'invitation')".to_owned(),
            Part::Machines => format!("({MACHINES})"),
            Part::Codes => format!("({MACHINES} AND {code})"),
            Part::Notices => format!("(NOT t.pinned AND t.kind IN ('code', 'notice') AND NOT {code})"),
            Part::Newsletters => format!("(NOT t.pinned AND t.kind = 'newsletter' AND NOT {code})"),
        }
    }
}

/// A part of the inbox to clear at once. What is pinned or comes first stays,
/// and so does a code that somebody may be waiting for.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sweep {
    Invitations,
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
            Sweep::Invitations => Part::Invitations.condition(at),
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
    /// Into a folder of the user's, by its name, and out of the inbox. A `new`
    /// one is made where there is none of that name.
    File {
        folder: String,
        #[serde(default)]
        new: bool,
    },
    /// Out of that folder. It stays done.
    Unfile {
        folder: String,
    },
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
            Change::File { .. } => Verb::File,
            Change::Unfile { .. } => Verb::Unfile,
            Change::Mute => Verb::Mute,
            Change::Unmute => Verb::Unmute,
            Change::Note { .. } => Verb::Note,
        }
    }

    /// Whether it takes the conversation out of the user's sight.
    fn puts_away(&self) -> bool {
        matches!(
            self,
            Change::Done | Change::Later { .. } | Change::Spam | Change::Trash | Change::File { .. } | Change::Mute
        )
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
    /// The ids of its unread messages, and of those that it is pinned for.
    pub unread: Vec<String>,
    pub pinned: Vec<String>,
    /// Which of its messages are in which folders: the name of one, and an id.
    pub folders: BTreeSet<(String, String)>,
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
    let those = |which| {
        all(db, &format!("SELECT id FROM messages WHERE thread_id = ? AND {which} ORDER BY date"), [id], |r| r.get(0))
    };
    let (unread, pinned) = (those("unread")?, those("pinned")?);
    let filed = "SELECT f.value, m.id FROM messages m, json_each(m.folders) f WHERE m.thread_id = ?";
    let filed = all(db, filed, [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    one(db, "SELECT * FROM threads WHERE id = ?", [id], |r| {
        Ok(State {
            place: r.get("place")?,
            later_until: r.get("later_until")?,
            inbox,
            unread,
            pinned,
            folders: filed.into_iter().collect(),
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
         SELECT account_id, value, thread_id FROM messages, json_each(messages.refs) WHERE thread_id = ?1
         UNION ALL SELECT account_id, 'uid ' || (meeting ->> 'uid'), thread_id FROM messages
           WHERE thread_id = ?1 AND meeting IS NOT NULL",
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
    for (column, now, before) in [("unread", &state.unread, &was.unread), ("pinned", &state.pinned, &was.pinned)] {
        if now != before {
            let sql =
                format!("UPDATE messages SET {column} = id IN (SELECT value FROM json_each(?2)) WHERE thread_id = ?1");
            db.prepare_cached(&sql)?.execute(params![id, to_json(now)?])?;
        }
    }
    if state.folders != was.folders {
        db.prepare_cached(
            "UPDATE messages SET folders = (SELECT json_group_array(value ->> 0 ORDER BY value ->> 0)
               FROM json_each(?2) WHERE value ->> 1 = messages.id) WHERE thread_id = ?1",
        )?
        .execute(params![id, to_json(&state.folders)?])?;
        server::want_folders(db, id)?;
    }
    db.prepare_cached(&format!(
        "UPDATE threads SET woken_at = CASE WHEN place = ?2 THEN woken_at END,
           sort_at = CASE WHEN place = ?2 THEN sort_at ELSE date END,
           unread = EXISTS (SELECT 1 FROM messages WHERE thread_id = ?1 AND unread),
           pinned = EXISTS (SELECT 1 FROM messages WHERE thread_id = ?1 AND pinned),
           folders = {FOLDERS}, gone = gone AND place = ?2, place = ?2, later_until = ?3, muted = ?4, note = ?5
         WHERE id = ?1"
    ))?
    .execute(params![
        id,
        state.place,
        state.later_until,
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
    // A folder that is no label is a place like any other: whoever takes a
    // conversation somewhere else takes it out of there.
    let leaves = after.place.is_thrown() || before.place == Place::Done && !has_labels(db, id)?;
    if after.place != before.place && leaves {
        after.folders.clear();
    }
    if after != before {
        set_state(db, id, &before, &after)?;
        batch.log_thread(db, verb, id, &before, &after)?;
    }
    Ok(())
}

/// The folders that the messages of a conversation, `?1`, are in.
const FOLDERS: &str = "(SELECT json_group_array(DISTINCT f.value ORDER BY f.value)
    FROM messages m, json_each(m.folders) f WHERE m.thread_id = ?1)";

/// The priority sender who wrote last in a thread.
const FIRST: &str = "(SELECT from_address FROM messages JOIN people ON address = from_address
    WHERE thread_id = threads.id AND standing = 'priority' AND NOT outgoing ORDER BY date DESC LIMIT 1)";

/// A message as the list of conversations needs to know it.
struct Line {
    id: String,
    from: Person,
    recipients: Recipients,
    date: i64,
    kind: Kind,
    code: Option<String>,
    subject: String,
    snippet: String,
    meeting: Option<Meeting>,
    unread: bool,
    pinned: bool,
    outgoing: bool,
    is_answer: bool,
}

impl Line {
    /// What it is about, without the "Re:" before that.
    fn about(&self) -> &str {
        subject::read(&self.subject).1
    }
}

/// Whether a message only tells somebody if the user comes to a meeting. That
/// shows where they were asked, and it does not count as a letter.
const IS_ANSWER: &str = "(outgoing AND ifnull(meeting ->> 'method' = 'reply', FALSE))";

/// Works out what the user has said to the meetings in a conversation: by the
/// answer that is on its way, the last one they sent, or else the list that the
/// organizer keeps.
fn note_answers(db: &Connection, id: &str, lines: &mut [Line]) -> Result<()> {
    if lines.iter().all(|line| line.meeting.is_none()) {
        return Ok(());
    }
    let own: Vec<String> = all(db, "SELECT address FROM own", [], |r| r.get(0))?;
    let which = |meeting: &Meeting| (meeting.uid.clone(), meeting.one, meeting.start);
    let mut said: HashMap<_, Option<Answer>> = HashMap::new();
    // In the order in which the user chose them, whenever each of them is sent.
    let leaving = "SELECT message_id, answer FROM drafts
        WHERE thread_id = ? AND answer IS NOT NULL AND state IN ('queued', 'sending') ORDER BY rowid";
    for (asked, answer) in all(db, leaving, [id], |r| Ok((r.get::<_, Option<String>>(0)?, r.get(1)?)))? {
        let line = lines.iter().find(|line| Some(&line.id) == asked.as_ref());
        if let Some(meeting) = line.and_then(|line| line.meeting.as_ref()) {
            said.insert(which(meeting), answer);
        }
    }
    // From the newest on: an answer is one to what came before it, and to the
    // time that it names.
    for line in lines.iter_mut().rev() {
        let Some(meeting) = &mut line.meeting else { continue };
        let which = which(meeting);
        if meeting.method == Method::Reply {
            if line.outgoing {
                said.entry(which).or_insert(meeting.answer);
            }
            continue;
        }
        let listed = meeting.guests.iter().find(|guest| own.contains(&guest.person.address));
        let answer = said.get(&which).copied().flatten().or(listed.and_then(|guest| guest.answer));
        if meeting.answer != answer {
            meeting.answer = answer;
            db.prepare_cached("UPDATE messages SET meeting = ?2 WHERE id = ?1")?
                .execute(params![line.id, to_json(meeting)?])?;
        }
    }
    Ok(())
}

/// Works out what lists show about a conversation from its messages.
pub(super) fn refresh(db: &Connection, id: &str) -> Result<()> {
    let mut lines = all(
        db,
        &format!(
            "SELECT m.*, CASE m.kind WHEN 'invitation' THEN m.kind ELSE coalesce(p.kind, m.kind) END AS sorted,
               coalesce(nullif(m.from_name, ''), p.name, '') AS called, {IS_ANSWER} AS is_answer
             FROM messages m LEFT JOIN people p ON p.address = m.from_address WHERE thread_id = ? ORDER BY date"
        ),
        [id],
        |r| {
            Ok(Line {
                id: r.get("id")?,
                from: Person::new(r.get::<_, String>("called")?, r.get::<_, String>("from_address")?),
                recipients: json(r, "recipients")?,
                date: r.get("date")?,
                kind: r.get("sorted")?,
                code: r.get("code")?,
                subject: r.get("subject")?,
                snippet: r.get("snippet")?,
                meeting: json_or_none(r, "meeting")?,
                unread: r.get("unread")?,
                pinned: r.get("pinned")?,
                outgoing: r.get("outgoing")?,
                is_answer: r.get("is_answer")?,
            })
        },
    )?;
    note_answers(db, id, &mut lines)?;
    let sent_at = lines.iter().rfind(|l| l.outgoing).map(|l| l.date);
    // What the user says to a meeting leaves the conversation where it was.
    if !lines.iter().all(|l| l.is_answer) {
        lines.retain(|l| !l.is_answer);
    }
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
    let kind = match received.unwrap_or(last).kind {
        _ if lines.iter().any(|l| l.kind == Kind::Person) => Kind::Person,
        // Anybody can say that a letter comes back. Here is none of the user's.
        Kind::Returned if sent_at.is_none() => Kind::Notice,
        kind => kind,
    };
    let attachments: bool = db.query_row(
        // The calendar file of an invitation is nothing to open.
        "SELECT EXISTS (SELECT 1 FROM attachments a JOIN messages m ON m.id = a.message_id WHERE m.thread_id = ? AND NOT a.inline
           AND (m.meeting IS NULL OR a.mime NOT IN ('text/calendar', 'application/ics')))",
        [id],
        |r| r.get(0),
    )?;
    let about = |reply: fn(&Line) -> bool| {
        lines
            .iter()
            .rfind(|l| l.meeting.as_ref().is_some_and(|it| it.method != Method::Reply || reply(l)))?
            .meeting
            .as_ref()
    };
    // What a guest says is news of it, and what the user said is not.
    let meeting = about(|l| !l.outgoing).map(|it| Meeting { notes: String::new(), guests: vec![], ..it.clone() });
    // A meeting may be called something else by now, and letters about one put more than that over them.
    let title = lines[0].meeting.as_ref().map(|first| &*about(|_| false).unwrap_or(first).title);
    // Any other conversation may turn to something else, so it is called what its newest letter is about. One that comes
    // back is about the one that did not get through.
    let newest = lines.iter().rev().filter(|l| l.kind != Kind::Returned).map(Line::about).find(|it| !it.is_empty());
    let name = newest.filter(|it| *it != lines[0].about()).unwrap_or(&lines[0].subject);
    db.prepare_cached(&format!(
        "UPDATE threads SET kind = ?2, senders = ?3, recipients = ?4, address = ?5, subject = ?6, snippet = ?7, date = ?8,
           sort_at = max(?8, ifnull(woken_at, 0)), sent_at = ?9, count = ?10, unread = ?11, pinned = ?12,
           has_attachments = ?13, code = ?14, meeting = ?15, folders = {FOLDERS}, priority = {FIRST}
         WHERE id = ?1"
    ))?
    .execute(params![
        id,
        kind,
        to_json(&senders)?,
        to_json(&recipients)?,
        received.map_or("", |l| &l.from.address),
        title.filter(|title| !title.is_empty()).unwrap_or(name),
        last.snippet,
        last.date,
        sent_at,
        lines.len(),
        lines.iter().any(|l| l.unread),
        lines.iter().any(|l| l.pinned),
        attachments,
        received.and_then(|l| l.code.as_ref()),
        meeting.as_ref().map(to_json).transpose()?,
    ])?;
    Ok(())
}

/// Notes in which threads somebody who wrote in them comes first now, or no longer.
pub(super) fn rank(db: &Connection, address: &str) -> Result<()> {
    let theirs = "SELECT thread_id FROM messages WHERE from_address = ?";
    let sql = format!("UPDATE threads SET priority = {FIRST} WHERE id IN ({theirs})");
    db.prepare_cached(&sql)?.execute([address])?;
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
      AND a.verb IN ('done', 'file', 'mute') AND NOT a.undone) END AS done_at,
    CASE t.address WHEN '' THEN (SELECT coalesce(m.recipients ->> '$.to[0].address', m.recipients ->> '$.cc[0].address',
      m.recipients ->> '$.bcc[0].address', '') FROM messages m WHERE m.thread_id = t.id ORDER BY m.date DESC LIMIT 1)
      ELSE t.address END AS other"
);

pub(super) fn read(row: &Row, zone: &TimeZone) -> rusqlite::Result<Thread> {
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
        priority: row.get("priority")?,
        folders: json(row, "folders")?,
        muted: row.get("muted")?,
        count: row.get("count")?,
        has_attachments: row.get("has_attachments")?,
        later_until: row.get("later_until")?,
        woken: row.get::<_, Option<i64>>("woken_at")?.is_some(),
        code: row.get("code")?,
        meeting: json_or_none(row, "meeting")?.map(|it: Meeting| it.at(now(), zone)),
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
        let mut folder = None;
        let (condition, order) = match &filter.view {
            View::Inbox => ("t.place = 'inbox'", "t.pinned DESC, t.sort_at DESC"),
            View::Later => ("t.place = 'later'", "t.later_until IS NULL, t.later_until, t.sort_at DESC"),
            View::Done => ("t.place = 'done'", "t.sort_at DESC"),
            View::Pinned => ("t.pinned AND t.place NOT IN ('spam', 'trash')", "t.date DESC"),
            View::Screener => ("t.place = 'screener'", "t.sort_at DESC"),
            View::Sent => ("t.sent_at IS NOT NULL AND t.place NOT IN ('spam', 'trash')", "t.sent_at DESC"),
            View::Spam => ("t.place = 'spam'", "t.sort_at DESC"),
            View::Trash => ("t.place = 'trash'", "t.sort_at DESC"),
            View::Folder(name) => {
                folder = Some(name);
                ("t.folders <> '[]'", "t.date DESC")
            }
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
        let zone = self.zone()?;
        all(
            &self.db,
            &format!(
                "SELECT {COLUMNS}{own} FROM threads t {letter}
                 WHERE {condition} AND {part} AND NOT t.gone AND t.account_id = ifnull(?1, t.account_id)
                   AND (NOT ?2 OR t.unread) AND (NOT ?5 OR {OPEN_TO_AGENTS})
                   AND (?6 IS NULL OR EXISTS (SELECT 1 FROM json_each(t.folders) WHERE value = ?6))
                   AND (?7 IS NULL OR {PRIORITY} = ?7)
                 ORDER BY {order} LIMIT ?3 OFFSET ?4",
            ),
            params![
                filter.account_id,
                filter.unread,
                filter.limit,
                filter.offset,
                filter.actor.agent().is_some(),
                folder,
                filter.priority
            ],
            |row| {
                let thread = read(row, &zone)?;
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
        let zone = self.zone()?;
        one(&self.db, &format!("SELECT {COLUMNS} FROM threads t WHERE id = ? AND NOT gone"), [id], |r| read(r, &zone))?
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
        let zone = self.zone()?;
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
                meeting: json_or_none(r, "meeting")?.map(|it: Meeting| it.at(now(), &zone)),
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

    /// The files that somebody sent the user, and that the user sent them, newest
    /// first. What was thrown away is none of them.
    pub fn files_with(&self, address: &str) -> Result<Vec<Enclosure>> {
        let sql = "SELECT a.*, m.thread_id, m.from_name, m.from_address, m.outgoing, m.date, t.subject
            FROM attachments a JOIN messages m ON m.id = a.message_id JOIN threads t ON t.id = m.thread_id
            WHERE NOT a.inline AND t.place NOT IN ('spam', 'trash')
              AND iif(m.outgoing, instr(json_remove(m.recipients, '$.replyTo'), '\"address\":\"' || ?1 || '\"'),
                m.from_address = ?1)
            ORDER BY m.date DESC, a.position";
        all(&self.db, sql, [address], |r| {
            Ok(Enclosure {
                file: self.read_attachment(r)?,
                thread_id: r.get("thread_id")?,
                subject: r.get("subject")?,
                from: Person::new(r.get::<_, String>("from_name")?, r.get::<_, String>("from_address")?),
                outgoing: r.get("outgoing")?,
                date: r.get("date")?,
            })
        })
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
                "SELECT id, count FROM threads t WHERE place = 'inbox' AND {} AND NOT {PRIORITY}
                   AND account_id = ifnull(?1, account_id) AND id NOT IN (SELECT thread_id FROM messages WHERE row > ?2)",
                sweep.condition(look.at)
            ),
            params![account_id, look.row],
            |r| Ok(ThreadRef { id: r.get(0)?, seen: Some(r.get(1)?) }),
        )
    }

    /// The conversations in Spam or Trash, for [`Command::Empty`] to name what the
    /// user has before them. What comes in later stays, whenever the server hears
    /// of it.
    ///
    /// [`Command::Empty`]: super::Command::Empty
    pub fn thrown(&self, place: Place, account_id: Option<&str>) -> Result<Vec<ThreadRef>> {
        all(
            &self.db,
            "SELECT id, count FROM threads WHERE place = ?1 AND account_id = ifnull(?2, account_id) AND NOT gone",
            params![place, account_id],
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
            &format!(
                "SELECT subject, count, account_id FROM threads t
                 WHERE id = ?1 AND NOT gone AND (NOT ?2 OR {OPEN_TO_AGENTS})"
            ),
            params![wanted.id, by.actor.agent().is_some()],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?, r.get::<_, String>(2)?)),
        )?;
        let allowed = match &subject {
            None => Err(Error::Refused("no such conversation".into())),
            Some((_, count, account)) => check(db, &by.actor, Level::Triage, Some(account))
                .and_then(|()| if change.puts_away() { wanted.check(*count) } else { Ok(()) })
                .and_then(|()| match change {
                    Change::File { folder, new: true } => folders::make(db, account, folder).map(Some),
                    Change::File { folder, .. } | Change::Unfile { folder } => {
                        folders::find(db, account, folder).map(Some)
                    }
                    _ => Ok(None),
                }),
        };
        let error = allowed.as_ref().err().map(ToString::to_string);
        // What the account calls the folder, if it is about one.
        batch.folder = allowed.unwrap_or_default();
        let folder = batch.folder.as_deref().unwrap_or_default();
        match change {
            _ if error.is_some() => {}
            Change::Read => mark_read(db, &batch, wanted)?,
            Change::Unread => mark_unread(db, &batch, &wanted.id)?,
            Change::Pin => pin(db, &batch, &wanted.id)?,
            Change::File { .. } => file(db, &batch, &wanted.id, folder)?,
            Change::Unfile { .. } => self::change(db, &batch, Verb::Unfile, &wanted.id, |state| {
                state.folders.retain(|(name, _)| *name != folder);
            })?,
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

/// Deletes conversations in Spam or Trash for good. They are out of sight at
/// once, and go when the server has deleted them. One that the user is still
/// writing in stays.
pub(super) fn empty(db: &Connection, place: Place, account_id: Option<&str>, threads: &[ThreadRef]) -> Result<()> {
    if !place.is_thrown() {
        return Err(Error::Refused("only Spam and Trash can be emptied".into()));
    }
    let sql = format!(
        "UPDATE threads AS t SET gone = 1, unsettled = 1
         WHERE id = ?1 AND place = ?2 AND account_id = ifnull(?3, account_id) AND count <= ifnull(?4, count)
           AND NOT EXISTS (SELECT 1 FROM drafts d WHERE d.thread_id = t.id AND d.state <> 'sent' AND NOT {})",
        passed_over!()
    );
    for ThreadRef { id, seen } in threads {
        if db.prepare_cached(&sql)?.execute(params![id, place, account_id, seen])? > 0 {
            server::want_deleted(db, id)?;
        }
    }
    server::empty(db, place, account_id)
}

fn apply(change: &Change, state: &mut State, by: &By) {
    let mut go = |place, later_until| (state.place, state.later_until) = (place, later_until);
    match change {
        Change::Done => go(Place::Done, None),
        Change::Inbox => go(Place::Inbox, None),
        Change::Later { until } => go(Place::Later, *until),
        Change::Spam => go(Place::Spam, None),
        Change::Trash => go(Place::Trash, None),
        Change::Unpin => state.pinned.clear(),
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
        Change::Read | Change::Unread | Change::Pin | Change::File { .. } | Change::Unfile { .. } => {}
    }
    if matches!(change, Change::Done | Change::Mute | Change::Spam | Change::Trash) {
        state.unread.clear();
    }
}

/// Marks its messages read, but for those that came after someone looked.
fn mark_read(db: &Connection, batch: &Batch, wanted: &ThreadRef) -> Result<()> {
    let seen: Vec<String> = all(
        db,
        &format!("SELECT id FROM messages WHERE thread_id = ? AND NOT {IS_ANSWER} ORDER BY row LIMIT ?"),
        params![wanted.id, wanted.seen.map_or(-1, i64::from)],
        |r| r.get(0),
    )?;
    change(db, batch, Verb::Read, &wanted.id, |state| state.unread.retain(|id| !seen.contains(id)))
}

/// Marks its last received message unread, as if it had just come.
fn mark_unread(db: &Connection, batch: &Batch, id: &str) -> Result<()> {
    let last = last(db, id, "NOT outgoing")?;
    change(db, batch, Verb::Unread, id, |state| {
        if state.unread.is_empty() {
            state.unread.extend(last);
        }
    })
}

/// Pins a conversation for its last message. Mail services know of nothing but
/// messages with a flag, and do the same.
fn pin(db: &Connection, batch: &Batch, id: &str) -> Result<()> {
    let last = last(db, id, "TRUE")?;
    change(db, batch, Verb::Pin, id, |state| {
        if state.pinned.is_empty() {
            state.pinned.extend(last);
        }
    })
}

/// Puts a conversation into a folder. What the user wrote themselves stays in
/// Sent, unless folders are labels, or it is all there is.
fn file(db: &Connection, batch: &Batch, id: &str, folder: &str) -> Result<()> {
    let labels = has_labels(db, id)?;
    let messages: Vec<String> = all(
        db,
        "SELECT id FROM messages WHERE thread_id = ?1 AND (?2 OR NOT outgoing
           OR NOT EXISTS (SELECT 1 FROM messages WHERE thread_id = ?1 AND NOT outgoing))",
        params![id, labels],
        |r| r.get(0),
    )?;
    change(db, batch, Verb::File, id, |state| {
        if !labels {
            state.folders.clear();
        }
        state.folders.extend(messages.into_iter().map(|id| (folder.to_owned(), id)));
        (state.place, state.later_until) = (Place::Done, None);
        state.unread.clear();
    })
}

/// Whether a letter in this conversation can be in several folders, and in the
/// inbox as well.
fn has_labels(db: &Connection, id: &str) -> Result<bool> {
    let sql = "SELECT labels FROM accounts WHERE id = (SELECT account_id FROM threads WHERE id = ?)";
    Ok(one(db, sql, [id], |r| r.get(0))?.unwrap_or_default())
}

/// The last message of a conversation of those that are so.
fn last(db: &Connection, id: &str, so: &str) -> Result<Option<String>> {
    let sql = format!("SELECT id FROM messages WHERE thread_id = ? AND {so} ORDER BY date DESC LIMIT 1");
    one(db, &sql, [id], |r| r.get(0))
}
