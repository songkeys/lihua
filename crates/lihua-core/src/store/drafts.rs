use std::collections::HashSet;

use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

use super::{
    Actor, Arrived, By, Letter, Store,
    activity::Batch,
    agents::check,
    all, arrive, find_account, json, json_or_none, one,
    server::Flags,
    settings,
    threads::{self, Recipients, State},
    to_json,
};
use crate::{
    Answer, Draft, DraftFile, DraftKind, DraftState, Error, Level, Message, Method, Person, Place, Problem,
    ProblemKind, Result, Role, Verb,
    compose::{Outgoing, compose},
    ids,
    mime::Incoming,
    subject::{self, Prefix},
};

/// How long a letter waits before it looks for a connection again.
const RETRY: i64 = 60_000;
/// How long an agent's mail waits before it leaves, so the user can stop it.
const AGENT_DELAY: i64 = 60_000;

/// Of a draft `d`, whether it is a letter that an agent asked to send and the
/// user does without: they said no and nothing else, have answered by
/// themselves since, or put the letter it answers away. It stays with its
/// conversation, and nobody is waiting for them.
macro_rules! passed_over {
    () => {
        "(d.state = 'declined' AND d.feedback IS NULL
          OR d.state = 'waiting' AND d.kind = 'reply' AND EXISTS (SELECT 1 FROM threads o WHERE o.id = d.thread_id AND (o.sent_at > d.updated_at
            OR o.place <> 'inbox' AND EXISTS (SELECT 1 FROM activity a WHERE a.thread_id = o.id AND a.agent IS NULL
              AND NOT a.undone AND a.at > d.updated_at
              AND a.verb IN ('done', 'later', 'file', 'spam', 'trash', 'mute', 'block')))))"
    };
}
pub(super) use passed_over;

/// What a draft says and to whom.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Write {
    pub account_id: String,
    pub kind: DraftKind,
    /// The message it answers or forwards.
    pub message_id: Option<String>,
    /// Which of the account's addresses it is written from.
    pub from: String,
    #[serde(default)]
    pub to: Vec<Person>,
    #[serde(default)]
    pub cc: Vec<Person>,
    #[serde(default)]
    pub bcc: Vec<Person>,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub files: Vec<DraftFile>,
    /// See [`Draft::signature`].
    #[serde(default)]
    pub signature: Option<String>,
    /// What it says to the meeting that the message asks the user to.
    #[serde(default)]
    pub answer: Option<Answer>,
    /// When to remind the user of it if nobody has answered.
    #[serde(default)]
    pub remind_at: Option<i64>,
}

impl Store {
    /// The start of a reply to `message`: to its author, or for `all` also to
    /// everyone else who got it. A reply to one's own message goes to the
    /// people it went to.
    pub fn reply(&self, message: &Message, all: bool) -> Result<Write> {
        let own: Vec<String> = super::all(&self.db, "SELECT address FROM own", [], |r| r.get(0))?;
        let not_me = |p: &&Person| !own.contains(&p.address);
        let mut to: Vec<Person> = match () {
            _ if message.outgoing => message.to.clone(),
            _ if !message.reply_to.is_empty() => message.reply_to.clone(),
            _ => vec![message.from.clone()],
        };
        let mut cc = vec![];
        if all {
            to.extend(message.to.iter().filter(not_me).cloned());
            cc.extend(message.cc.iter().filter(not_me).cloned());
        }
        let mut seen = HashSet::new();
        to.retain(|p| seen.insert(p.address.clone()));
        cc.retain(|p| seen.insert(p.address.clone()));
        Ok(Write {
            account_id: message.account_id.clone(),
            kind: DraftKind::Reply,
            message_id: Some(message.id.clone()),
            from: self.met_at(message)?,
            to,
            cc,
            bcc: vec![],
            subject: prefixed("Re: ", Prefix::Answer, &message.subject),
            body: String::new(),
            files: vec![],
            signature: None,
            answer: None,
            remind_at: None,
        })
    }

    /// The start of saying to the organizer whether the user comes to the
    /// meeting that `message` asks them to. It goes out from the address that
    /// was asked: a calendar knows nobody else by it.
    pub fn answer(&self, message: &Message, answer: Answer) -> Result<Write> {
        let meeting = message.meeting.as_ref().filter(|meeting| meeting.method == Method::Request);
        let meeting = meeting.ok_or_else(|| Error::Refused("this letter asks nobody to a meeting".into()))?;
        let account = self.account(&message.account_id)?;
        let asked = |address: &&String| meeting.guests.iter().any(|guest| guest.person.address == **address);
        let from = match account.addresses().find(asked) {
            Some(address) => address.clone(),
            None => self.met_at(message)?,
        };
        let me = Person::new(account.name, &from);
        let (says, has) = match answer {
            Answer::Accepted => ("Accepted", "has accepted"),
            Answer::Tentative => ("Maybe", "has tentatively accepted"),
            Answer::Declined => ("Declined", "has declined"),
        };
        Ok(Write {
            account_id: message.account_id.clone(),
            kind: DraftKind::Reply,
            message_id: Some(message.id.clone()),
            to: vec![meeting.organizer.clone()],
            cc: vec![],
            bcc: vec![],
            subject: format!("{says}: {}", meeting.title),
            body: format!("{} {has} this invitation.", me.display()),
            from,
            files: vec![],
            signature: None,
            answer: Some(answer),
            remind_at: None,
        })
    }

    /// The start of passing `message` on, with its files. Those that its words
    /// show go along by themselves.
    pub fn forward(&self, message: &Message) -> Result<Write> {
        let files = message.attachments.iter().filter(|a| !a.inline || a.content_id.is_none());
        let files = files.map(|a| DraftFile { id: a.id.clone(), name: a.name.clone(), size: a.size, picture: None });
        Ok(Write {
            account_id: message.account_id.clone(),
            kind: DraftKind::Forward,
            message_id: Some(message.id.clone()),
            from: self.met_at(message)?,
            to: vec![],
            cc: vec![],
            bcc: vec![],
            subject: prefixed("Fwd: ", Prefix::Forward, &message.subject),
            body: String::new(),
            files: files.collect(),
            signature: None,
            answer: None,
            remind_at: None,
        })
    }

    /// The address of the user's that `message` came to or went out from,
    /// which is the one its people know.
    pub(super) fn met_at(&self, message: &Message) -> Result<String> {
        let account = self.account(&message.account_id)?;
        let met = |address: &&String| match message.outgoing {
            true => message.from.address == **address,
            false => message.to.iter().chain(&message.cc).any(|p| p.address == **address),
        };
        Ok(account.addresses().find(met).unwrap_or(&account.email).clone())
    }
}

/// The subject with `prefix`, unless it has one that says the same.
fn prefixed(prefix: &str, says: Prefix, subject: &str) -> String {
    if subject::read(subject).0 == Some(says) { subject.to_owned() } else { format!("{prefix}{subject}") }
}

/// What asking to send a draft led to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sending {
    /// Queued until it leaves, or waiting for the user.
    pub draft: Draft,
    /// Why the user has to say yes first, if they do.
    pub why: Option<String>,
}

pub(super) fn read(row: &Row) -> rusqlite::Result<Draft> {
    let recipients: Recipients = json(row, "recipients")?;
    Ok(Draft {
        id: row.get("id")?,
        version: row.get("version")?,
        account_id: row.get("account_id")?,
        kind: row.get("kind")?,
        thread_id: row.get("thread_id")?,
        message_id: row.get("message_id")?,
        from: row.get("from_address")?,
        to: recipients.to,
        cc: recipients.cc,
        bcc: recipients.bcc,
        subject: row.get("subject")?,
        body: row.get("body")?,
        files: json(row, "files")?,
        signature: row.get("signature")?,
        answer: row.get("answer")?,
        state: row.get("state")?,
        send_at: row.get("send_at")?,
        remind_at: row.get("remind_at")?,
        agent: row.get("agent")?,
        reason: row.get("reason")?,
        feedback: row.get("feedback")?,
        error: json_or_none(row, "error")?,
        updated_at: row.get("updated_at")?,
    })
}

fn find(db: &Connection, id: &str) -> Result<Draft> {
    one(db, "SELECT * FROM drafts WHERE id = ?", [id], read)?.ok_or_else(|| Error::NotFound(id.to_owned()))
}

/// The draft somebody had before them, if nobody has changed it since.
fn seen(db: &Connection, version: &str) -> Result<Draft> {
    one(db, "SELECT * FROM drafts WHERE version = ?", [version], read)?
        .ok_or_else(|| Error::Refused("this letter has changed since you looked at it".into()))
}

/// Puts off the conversation that a draft went out in until the user wants to be
/// reminded of it. Whatever comes in brings it back at once, so it stays where it
/// is if something came that they have not read. And the app puts it off as soon
/// as an answer is sent: what they have done with it since then stands.
fn remind(db: &Connection, draft: &Draft, thread_id: &str) -> Result<()> {
    let Some(until) = draft.remind_at.filter(|at| *at > crate::now()) else { return Ok(()) };
    let news = "SELECT 1 FROM messages WHERE thread_id = ?1 AND unread
        AND row > ifnull((SELECT row FROM messages WHERE id = ?2), 0)";
    let done = "SELECT 1 FROM activity WHERE thread_id = ?1 AND at >= ?2 AND NOT undone
        AND after ->> 'laterUntil' = ?3";
    if db.prepare(news)?.exists(params![thread_id, draft.message_id])?
        || db.prepare(done)?.exists(params![thread_id, draft.updated_at, until])?
    {
        return Ok(());
    }
    let was = threads::state(db, thread_id)?;
    let later = State { place: Place::Later, later_until: Some(until), ..was.clone() };
    threads::set_state(db, thread_id, &was, &later)
}

/// Moves a draft on, if it is still where the caller thinks it is.
fn step(db: &Connection, by: &By, draft: &Draft, from: &[DraftState], to: DraftState) -> Result<()> {
    if !from.contains(&draft.state) {
        return Err(Error::Refused(format!("this draft is {} and cannot be changed that way", draft.state)));
    }
    db.execute(
        "UPDATE drafts SET version = ?2, updated_at = ?3, state = ?4 WHERE id = ?1",
        params![draft.id, by.id, by.at, to],
    )?;
    note_answer(db, draft)
}

/// What a draft says to a meeting shows where the user was asked as long as it
/// is on its way.
fn note_answer(db: &Connection, draft: &Draft) -> Result<()> {
    let thread = draft.thread_id.as_ref().filter(|_| draft.answer.is_some());
    thread.map_or(Ok(()), |thread| threads::refresh(db, thread))
}

/// An agent works on its own drafts and leaves the user's alone.
fn owned(actor: &Actor, draft: &Draft) -> Result<()> {
    match actor.agent() {
        Some(name) if draft.agent.as_deref() != Some(name) => {
            Err(Error::Refused(format!("{} was not written by {name}", draft.id)))
        }
        _ => Ok(()),
    }
}

impl Store {
    pub fn draft(&self, id: &str) -> Result<Draft> {
        find(&self.db, id)
    }

    /// Everything that has not gone out, newest first.
    pub fn drafts(&self) -> Result<Vec<Draft>> {
        all(&self.db, "SELECT * FROM drafts WHERE state <> 'sent' ORDER BY updated_at DESC, rowid DESC", [], read)
    }

    /// The same, but for what the user has passed over.
    pub fn drafts_at_hand(&self) -> Result<Vec<Draft>> {
        let sql = concat!(
            "SELECT * FROM drafts d WHERE state <> 'sent' AND NOT ",
            passed_over!(),
            " ORDER BY updated_at DESC, rowid DESC"
        );
        all(&self.db, sql, [], read)
    }

    pub fn thread_drafts(&self, thread_id: &str) -> Result<Vec<Draft>> {
        all(
            &self.db,
            "SELECT * FROM drafts WHERE thread_id = ? AND state <> 'sent' ORDER BY updated_at",
            [thread_id],
            read,
        )
    }

    /// Queued drafts whose time has come.
    pub fn due_drafts(&self, now: i64) -> Result<Vec<Draft>> {
        let due = "SELECT * FROM drafts WHERE state = 'queued' AND ifnull(try_at, send_at) <= ? ORDER BY send_at";
        all(&self.db, due, [now], read)
    }

    /// Has what leaves within the time to take a letter back leave now.
    pub fn hurry_drafts(&mut self) -> Result<()> {
        let now = crate::now();
        let soon = now + i64::from(self.settings()?.undo_send_seconds) * 1000;
        self.db.execute(
            "UPDATE drafts SET send_at = ?1 WHERE state = 'queued' AND error IS NULL AND send_at BETWEEN ?1 AND ?2",
            [now, soon],
        )?;
        Ok(())
    }

    /// Takes the next draft of an account whose time has come, to send it. It
    /// stays as it is then: nobody can change it or take it back any more.
    pub fn take_draft(&mut self, account_id: &str, now: i64) -> Result<Option<Draft>> {
        self.write(|tx| {
            one(
                tx,
                "UPDATE drafts SET state = 'sending', try_at = NULL WHERE id =
                   (SELECT id FROM drafts WHERE account_id = ?1 AND state = 'queued' AND ifnull(try_at, send_at) <= ?2
                    ORDER BY send_at LIMIT 1)
                 RETURNING *",
                params![account_id, now],
                read,
            )
        })
    }

    /// The server has taken the message, under this Message-ID. Nothing that
    /// goes wrong with the copy here makes that uncertain again.
    pub fn draft_went_out(&mut self, id: &str, rfc_id: &str) -> Result<()> {
        self.db.execute("UPDATE drafts SET rfc_id = ?2, error = NULL WHERE id = ?1", [id, rfc_id])?;
        Ok(())
    }

    /// Drafts that went out and are not filed yet.
    pub fn unfiled_drafts(&self) -> Result<Vec<Draft>> {
        all(&self.db, "SELECT * FROM drafts WHERE state = 'sending' AND rfc_id IS NOT NULL", [], read)
    }

    /// Files a draft that went out as the message it became. It is a draft up to
    /// that very moment, so a letter is never out of sight.
    pub fn file_draft(&mut self, id: &str, mail: &Incoming) -> Result<Arrived> {
        let draft = self.draft(id)?;
        let files = self.keep_files(&mail.id(&draft.account_id), mail)?;
        self.write(|tx| {
            if draft.kind == DraftKind::Reply
                && let Some(thread) = &draft.thread_id
            {
                let was = threads::state(tx, thread)?;
                // What was answered is no longer thrown away, and the answer is found in Sent.
                if was.place.is_thrown() {
                    threads::set_state(tx, thread, &was, &State { place: Place::Done, ..was.clone() })?;
                }
            }
            let flags = Flags { seen: true, flagged: false };
            let letter = Letter { flags, ..Letter::new(Role::Sent, mail) };
            let arrived = arrive::arrive(tx, &draft.account_id, &letter, &files)?;
            remind(tx, &draft, &arrived.thread_id)?;
            tx.execute(
                "UPDATE drafts SET state = 'sent', thread_id = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, arrived.thread_id, crate::now()],
            )?;
            // From what an agent did one gets to the letter that came of it.
            tx.execute("UPDATE activity SET thread_id = ?2 WHERE draft_id = ?1", [id, &arrived.thread_id])?;
            Ok(arrived)
        })
    }

    /// There is no connection to send the message over. It goes back into the
    /// queue, with the reason why it is still there.
    pub fn draft_waits(&mut self, id: &str, error: &Problem) -> Result<()> {
        self.db.execute(
            "UPDATE drafts SET state = 'queued', error = ?2, try_at = ?3 WHERE id = ?1",
            params![id, to_json(error)?, crate::now() + RETRY],
        )?;
        Ok(())
    }

    /// Lets an account's letters that wait for a connection try again now.
    pub fn retry_drafts(&mut self, account_id: &str) -> Result<()> {
        self.db.execute("UPDATE drafts SET try_at = NULL WHERE account_id = ? AND try_at IS NOT NULL", [account_id])?;
        Ok(())
    }

    /// The message did not go out, and may be sent again.
    pub fn draft_failed(&mut self, id: &str, error: &Problem) -> Result<()> {
        self.set_draft_error(id, DraftState::Failed, error)
    }

    /// Nobody knows whether the message went out. Sending it again is for the
    /// user to decide.
    pub fn draft_unsure(&mut self, id: &str, error: &Problem) -> Result<()> {
        self.set_draft_error(id, DraftState::Unsure, error)
    }

    fn set_draft_error(&mut self, id: &str, state: DraftState, error: &Problem) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE drafts SET state = ?2, error = ?3, updated_at = ?4 WHERE id = ?1",
                params![id, state, to_json(error)?, crate::now()],
            )?;
            note_answer(tx, &find(tx, id)?)
        })
    }

    /// Drafts a crash left half sent. Call it when no other process sends.
    pub fn recover_drafts(&mut self) -> Result<()> {
        let error = Problem {
            kind: ProblemKind::Interrupted,
            host: None,
            said: None,
            text: "Lihua stopped while this was being sent".into(),
        };
        self.write(|tx| {
            let sql =
                "UPDATE drafts SET state = 'unsure', error = ? WHERE state = 'sending' AND rfc_id IS NULL RETURNING *";
            all(tx, sql, [to_json(&error)?], read)?.iter().try_for_each(|draft| note_answer(tx, draft))
        })
    }

    /// The draft as the bytes that go to the server.
    pub fn compose(&self, id: &str) -> Result<Outgoing> {
        self.composed(&self.draft(id)?, false)
    }

    /// The draft as it goes out or, for a `copy`, as it lies at the mail service.
    pub(super) fn composed(&self, draft: &Draft, copy: bool) -> Result<Outgoing> {
        let account = self.account(&draft.account_id)?;
        let original = draft.message_id.as_deref().map(|id| self.message(id)).transpose()?;
        let answers = one(&self.db, "SELECT refs FROM drafts WHERE id = ?", [&draft.id], |r| json(r, "refs"))?;
        let signature = self.signature_of(draft, &account)?;
        compose(self, draft, &account, signature.as_ref(), original.as_ref(), answers.unwrap_or_default(), copy)
    }
}

/// Writes a new draft, or one over the version `over`. What the user wrote is
/// never lost: if that version is gone by now, it becomes a draft of its own.
pub(super) fn write(db: &Connection, by: &By, over: Option<&str>, write: &Write) -> Result<Draft> {
    check(db, &by.actor, Level::Draft, Some(&write.account_id))?;
    let account = find_account(db, &write.account_id)?;
    if !account.addresses().any(|address| *address == write.from) {
        return Err(Error::Refused(format!("{} is no address of {}", write.from, account.email)));
    }
    let answered = match &write.message_id {
        Some(id) => match one(db, "SELECT thread_id FROM messages WHERE id = ?", [id], |r| r.get::<_, String>(0))? {
            Some(thread) => {
                // What is answered is a conversation, also if it was thrown away.
                if write.kind == DraftKind::Reply {
                    threads::note_ids(db, &thread)?;
                }
                Some((id, thread))
            }
            // The mail service has cleared the letter meanwhile. What the user wrote stays.
            None if by.actor == Actor::User => None,
            None => return Err(Error::NotFound(id.clone())),
        },
        None => None,
    };
    let (message_id, thread_id) = answered.unzip();
    let recipients =
        Recipients { to: write.to.clone(), cc: write.cc.clone(), bcc: write.bcc.clone(), reply_to: vec![] };
    let written_over = match over.map(|version| changeable(db, &by.actor, version)) {
        Some(Err(Error::Refused(_))) if by.actor == Actor::User => None,
        found => found.transpose()?,
    };
    let id = written_over.map_or_else(|| ids::derived("drf", &[&by.id]), |draft| draft.id);
    db.execute(
        "INSERT INTO drafts (id, version, account_id, kind, thread_id, message_id, from_address, recipients, subject, body,
           files, state, agent, updated_at, answer, remind_at, signature)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'editing', ?12, ?13, ?14, ?15, ?16)
         ON CONFLICT (id) DO UPDATE SET version = ?2, account_id = ?3, from_address = ?7, recipients = ?8, subject = ?9,
           body = ?10, files = ?11, updated_at = ?13, answer = ?14, remind_at = ?15, signature = ?16, error = NULL,
           send_at = CASE state WHEN 'waiting' THEN send_at END,
           state = CASE state WHEN 'waiting' THEN 'waiting' ELSE 'editing' END",
        params![
            id,
            by.id,
            write.account_id,
            write.kind,
            thread_id,
            message_id,
            write.from,
            to_json(&recipients)?,
            write.subject.trim(),
            write.body,
            to_json(&write.files)?,
            by.actor.agent(),
            by.at,
            write.answer,
            write.remind_at,
            write.signature,
        ],
    )?;
    let draft = find(db, &id)?;
    if by.actor.agent().is_some() {
        Batch::new(by, None).log_draft(db, Verb::Draft, &draft)?;
    }
    Ok(draft)
}

/// The draft with this version, if it can still be written over.
fn changeable(db: &Connection, actor: &Actor, version: &str) -> Result<Draft> {
    let draft = seen(db, version)?;
    owned(actor, &draft)?;
    if matches!(draft.state, DraftState::Queued | DraftState::Sending | DraftState::Sent | DraftState::Unsure) {
        return Err(Error::Refused(format!("this draft is {}", draft.state)));
    }
    Ok(draft)
}

/// Sends a draft, now or at `at`. It waits out the time the user has to take
/// it back. An agent's draft goes to the user for approval, unless the agent
/// may send by itself and the user has written to everyone it goes to from the
/// same account.
pub(super) fn send(db: &Connection, by: &By, version: &str, at: Option<i64>, reason: Option<&str>) -> Result<Sending> {
    let draft = seen(db, version)?;
    check(db, &by.actor, Level::Draft, Some(&draft.account_id))?;
    owned(&by.actor, &draft)?;
    if draft.state == DraftState::Unsure && by.actor != Actor::User {
        return Err(Error::Refused("this letter may have gone out; only the user can send it again".into()));
    }
    let recipients: Vec<&Person> = draft.to.iter().chain(&draft.cc).chain(&draft.bcc).collect();
    if recipients.is_empty() {
        return Err(Error::Refused("this draft goes to nobody yet".into()));
    }
    recipients.iter().try_for_each(|person| valid(&person.address))?;
    if draft.body.trim().is_empty() && draft.files.is_empty() && draft.kind != DraftKind::Forward {
        return Err(Error::Refused("this draft is empty".into()));
    }
    let delay = match &by.actor {
        Actor::User => i64::from(settings(db)?.undo_send_seconds) * 1000,
        Actor::Agent(_) => AGENT_DELAY,
    };
    let leaves = at.or(draft.send_at).unwrap_or(by.at).max(by.at + delay);
    // One that has passed by the time the user says yes reminds of nothing any more.
    if draft.remind_at.is_some_and(|remind| remind > by.at && remind <= leaves) {
        return Err(Error::Refused("the reminder would come before the letter has left".into()));
    }
    let why = match &by.actor {
        Actor::User => None,
        Actor::Agent(name) if !arrive::may_send(db, &by.actor, &draft.account_id)? => {
            Some(format!("{name} asks before it sends"))
        }
        Actor::Agent(_) => arrive::stranger(db, &draft.account_id, recipients.iter().copied())?
            .map(|p| format!("the user has never written to {} from this account", p.address)),
    };
    let from = [DraftState::Editing, DraftState::Waiting, DraftState::Failed, DraftState::Declined, DraftState::Unsure];
    let batch = Batch::new(by, reason);
    if why.is_some() {
        step(db, by, &draft, &from, DraftState::Waiting)?;
        db.execute(
            "UPDATE drafts SET reason = ?2, send_at = ?3, feedback = NULL, error = NULL WHERE id = ?1",
            params![draft.id, reason, at],
        )?;
        batch.log_draft(db, Verb::Ask, &draft)?;
    } else {
        step(db, by, &draft, &from, DraftState::Queued)?;
        db.execute(
            "UPDATE drafts SET send_at = ?2, reason = ifnull(?3, reason), feedback = NULL, error = NULL WHERE id = ?1",
            params![draft.id, leaves, reason],
        )?;
        batch.log_draft(db, Verb::Send, &draft)?;
    }
    Ok(Sending { draft: find(db, &draft.id)?, why })
}

pub(super) fn decline(db: &Connection, by: &By, version: &str, feedback: &str) -> Result<Draft> {
    let draft = seen(db, version)?;
    step(db, by, &draft, &[DraftState::Waiting], DraftState::Declined)?;
    let feedback = Some(feedback.trim()).filter(|f| !f.is_empty());
    db.execute("UPDATE drafts SET feedback = ?2 WHERE id = ?1", params![draft.id, feedback])?;
    Batch::new(by, feedback).log_draft(db, Verb::Decline, &draft)?;
    find(db, &draft.id)
}

/// Takes back a no: the draft waits for the user's word again.
pub(super) fn reconsider(db: &Connection, by: &By, version: &str) -> Result<Draft> {
    let draft = seen(db, version)?;
    step(db, by, &draft, &[DraftState::Declined], DraftState::Waiting)?;
    db.execute("UPDATE drafts SET feedback = NULL WHERE id = ?", [&draft.id])?;
    find(db, &draft.id)
}

pub(super) fn unsend(db: &Connection, by: &By, version: &str) -> Result<Draft> {
    let draft = seen(db, version)?;
    owned(&by.actor, &draft)?;
    step(db, by, &draft, &[DraftState::Queued], DraftState::Editing)?;
    db.execute("UPDATE drafts SET send_at = NULL, try_at = NULL, error = NULL WHERE id = ?", [&draft.id])?;
    never_left(db, &draft)?;
    find(db, &draft.id)
}

/// Notes that a letter in the queue was not sent after all. Its version is the
/// command that put it there.
fn never_left(db: &Connection, queued: &Draft) -> Result<()> {
    db.execute("UPDATE activity SET undone = 1 WHERE batch = ?", [&queued.version])?;
    Ok(())
}

pub(super) fn discard(db: &Connection, by: &By, version: &str) -> Result<()> {
    let draft = seen(db, version)?;
    owned(&by.actor, &draft)?;
    if matches!(draft.state, DraftState::Sending | DraftState::Sent) {
        return Err(Error::Refused(format!("this draft is {}", draft.state)));
    }
    if draft.state == DraftState::Queued {
        never_left(db, &draft)?;
    }
    db.execute("DELETE FROM drafts WHERE id = ?", [&draft.id])?;
    note_answer(db, &draft)
}

/// Whether that can be an address. Its domain may be a single word, as on a
/// company's own network: whether mail gets there is for the mail server to say.
pub(super) fn valid(address: &str) -> Result<()> {
    let fits = address.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty() && !domain.is_empty() && !domain.starts_with('.') && !domain.ends_with('.')
    }) && !address
        .contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | ',' | ';'));
    if fits { Ok(()) } else { Err(Error::Refused(format!("{address:?} is no mail address"))) }
}
