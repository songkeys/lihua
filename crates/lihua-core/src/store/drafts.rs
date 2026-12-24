use std::{collections::HashSet, fs, path::Path};

use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

use super::{
    Actor, Arrived, Store, activity::Batch, agents::check, all, arrive, json, json_or_none, one, settings,
    threads::Recipients, to_json,
};
use crate::{
    Account, Draft, DraftFile, DraftKind, DraftState, Error, Level, Message, Person, Problem, ProblemKind, Result,
    Role, Verb, ids,
    mime::Incoming,
    subject::{self, Prefix},
};

/// How long a letter waits before it looks for a connection again.
const RETRY: i64 = 60_000;
/// How long an agent's mail waits before it leaves, so the user can stop it.
const AGENT_DELAY: i64 = 60_000;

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
}

impl Write {
    fn recipients(&self) -> impl Iterator<Item = &Person> {
        self.to.iter().chain(&self.cc).chain(&self.bcc)
    }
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
        })
    }

    /// The start of passing `message` on, with its files.
    pub fn forward(&self, message: &Message) -> Result<Write> {
        let files = message
            .attachments
            .iter()
            .filter(|a| !a.inline)
            .filter_map(|a| Some(DraftFile { name: a.name.clone(), path: a.path.clone()?, size: a.size }));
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
        })
    }

    /// The address of the user's that `message` came to or went out from,
    /// which is the one its people know.
    fn met_at(&self, message: &Message) -> Result<String> {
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
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Sending {
    /// It leaves at this time and can be stopped until then.
    Queued { at: i64 },
    /// The user has to say yes first.
    Waiting { why: String },
}

fn read(row: &Row) -> rusqlite::Result<Draft> {
    let recipients: Recipients = json(row, "recipients")?;
    Ok(Draft {
        id: row.get("id")?,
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
        state: row.get("state")?,
        send_at: row.get("send_at")?,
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

/// Moves a draft on, if it is still where the caller thinks it is.
fn step(db: &Connection, id: &str, from: &[DraftState], to: DraftState) -> Result<Draft> {
    let draft = find(db, id)?;
    if !from.contains(&draft.state) {
        return Err(Error::Refused(format!("this draft is {} and cannot be changed that way", draft.state)));
    }
    // Never the same time twice: it tells one version of a draft from another.
    db.execute(
        "UPDATE drafts SET state = ?2, updated_at = max(updated_at + 1, ?3) WHERE id = ?1",
        params![id, to, crate::now()],
    )?;
    find(db, id)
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

    pub fn thread_drafts(&self, thread_id: &str) -> Result<Vec<Draft>> {
        all(
            &self.db,
            "SELECT * FROM drafts WHERE thread_id = ? AND state <> 'sent' ORDER BY updated_at",
            [thread_id],
            read,
        )
    }

    /// Writes a draft: a new one, or over the one named by `id`.
    pub fn write_draft(&mut self, actor: &Actor, id: Option<&str>, write: &Write) -> Result<Draft> {
        self.check(actor, Level::Draft, Some(&write.account_id))?;
        let account = self.account(&write.account_id)?;
        if !account.addresses().any(|address| *address == write.from) {
            return Err(Error::Refused(format!("{} is no address of {}", write.from, account.email)));
        }
        for person in write.recipients() {
            valid(&person.address)?;
        }
        let thread_id = write.message_id.as_deref().map(|id| self.message(id)).transpose()?.map(|m| m.thread_id);
        let recipients =
            Recipients { to: write.to.clone(), cc: write.cc.clone(), bcc: write.bcc.clone(), reply_to: vec![] };
        let known = id.is_some();
        let id = id.map_or_else(|| ids::fresh("drf"), str::to_owned);
        let files = self.keep_draft_files(&id, &write.files)?;
        self.write(|tx| {
            if known {
                let draft = find(tx, &id)?;
                owned(actor, &draft)?;
                if matches!(draft.state, DraftState::Queued | DraftState::Sending | DraftState::Sent | DraftState::Unsure) {
                    return Err(Error::Refused(format!("this draft is {}", draft.state)));
                }
            }
            tx.execute(
                "INSERT INTO drafts (id, account_id, kind, thread_id, message_id, recipients, subject, body, files, state,
                   agent, updated_at, from_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'editing', ?10, ?11, ?12)
                 ON CONFLICT DO UPDATE SET account_id = ?2, recipients = ?6, subject = ?7, body = ?8, files = ?9,
                   from_address = ?12,
                   updated_at = max(updated_at + 1, ?11),
                   state = CASE state WHEN 'waiting' THEN 'waiting' ELSE 'editing' END, error = NULL",
                params![
                    id,
                    write.account_id,
                    write.kind,
                    thread_id,
                    write.message_id,
                    to_json(&recipients)?,
                    write.subject.trim(),
                    write.body,
                    to_json(&files)?,
                    actor.agent(),
                    crate::now(),
                    write.from
                ],
            )?;
            let draft = find(tx, &id)?;
            if actor.agent().is_some() {
                Batch::new(actor, None).log_draft(tx, Verb::Draft, &draft)?;
            }
            Ok(draft)
        })
    }

    /// Copies the files a draft goes out with. What was attached is what is
    /// sent, whatever becomes of the file before the user says yes.
    fn keep_draft_files(&self, id: &str, files: &[DraftFile]) -> Result<Vec<DraftFile>> {
        let keep = |file: &DraftFile| {
            let from = Path::new(&file.path);
            if from.starts_with(self.dir.join("files")) {
                return Ok(file.clone());
            }
            let refuse = |why: &dyn std::fmt::Display| Error::Refused(format!("cannot attach {}: {why}", file.path));
            let name = from.file_name().ok_or_else(|| refuse(&"it is no file"))?;
            let folder = self.files_of(id).join(ids::fresh("att"));
            fs::create_dir_all(&folder)?;
            let kept = folder.join(name);
            let size = fs::copy(from, &kept).map_err(|e| refuse(&e))?;
            Ok(DraftFile { path: kept.to_string_lossy().into_owned(), size, ..file.clone() })
        };
        files.iter().map(keep).collect()
    }

    /// Sends a draft, now or at `at`. It waits out the time the user has to
    /// take it back. An agent's draft goes to the user for approval, unless
    /// the agent may send by itself and the user has written to everyone it
    /// goes to from the same account.
    ///
    /// `seen` is the `updated_at` of the draft someone looked at before they
    /// said yes to it. If it says something else by now, it is not sent.
    pub fn send_draft(
        &mut self,
        actor: &Actor,
        id: &str,
        seen: Option<i64>,
        at: Option<i64>,
        reason: Option<&str>,
    ) -> Result<Sending> {
        self.write(|tx| {
            let draft = find(tx, id)?;
            check(tx, actor, Level::Draft, Some(&draft.account_id))?;
            owned(actor, &draft)?;
            if seen.is_some_and(|seen| seen != draft.updated_at) {
                return Err(Error::Refused("this letter has changed since you looked at it".into()));
            }
            if draft.state == DraftState::Unsure && *actor != Actor::User {
                return Err(Error::Refused("this letter may have gone out; only the user can send it again".into()));
            }
            let recipients: Vec<&Person> = draft.to.iter().chain(&draft.cc).chain(&draft.bcc).collect();
            if recipients.is_empty() {
                return Err(Error::Refused("this draft goes to nobody yet".into()));
            }
            if draft.body.trim().is_empty() && draft.files.is_empty() && draft.kind != DraftKind::Forward {
                return Err(Error::Refused("this draft is empty".into()));
            }
            if let Some(file) = draft.files.iter().find(|f| !Path::new(&f.path).is_file()) {
                return Err(Error::Refused(format!("the file {} is gone", file.path)));
            }
            let now = crate::now();
            let why = match actor {
                Actor::User => None,
                Actor::Agent(name) => {
                    if !arrive::may_send(tx, actor, &draft.account_id)? {
                        Some(format!("{name} asks before it sends"))
                    } else {
                        arrive::stranger(tx, &draft.account_id, recipients.iter().copied())?
                            .map(|p| format!("the user has never written to {} from this account", p.address))
                    }
                }
            };
            let from =
                [DraftState::Editing, DraftState::Waiting, DraftState::Failed, DraftState::Declined, DraftState::Unsure];
            let batch = Batch::new(actor, reason);
            if let Some(why) = why {
                step(tx, id, &from, DraftState::Waiting)?;
                tx.execute(
                    "UPDATE drafts SET reason = ?2, send_at = ?3, feedback = NULL, error = NULL WHERE id = ?1",
                    params![id, reason, at],
                )?;
                batch.log_draft(tx, Verb::Ask, &draft)?;
                return Ok(Sending::Waiting { why });
            }
            let delay = match actor {
                Actor::User => i64::from(settings(tx)?.undo_send_seconds) * 1000,
                Actor::Agent(_) => AGENT_DELAY,
            };
            let at = at.or(draft.send_at).unwrap_or(now).max(now + delay);
            step(tx, id, &from, DraftState::Queued)?;
            tx.execute(
                "UPDATE drafts SET send_at = ?2, reason = ifnull(?3, reason), feedback = NULL, error = NULL WHERE id = ?1",
                params![id, at, reason],
            )?;
            batch.log_draft(tx, Verb::Send, &draft)?;
            Ok(Sending::Queued { at })
        })
    }

    /// Says no to a draft an agent asked to send. The agent reads why.
    pub fn decline_draft(&mut self, id: &str, feedback: &str) -> Result<Draft> {
        self.write(|tx| {
            let draft = step(tx, id, &[DraftState::Waiting], DraftState::Declined)?;
            let feedback = Some(feedback.trim()).filter(|f| !f.is_empty());
            tx.execute("UPDATE drafts SET feedback = ?2, send_at = NULL WHERE id = ?1", params![id, feedback])?;
            Batch::new(&Actor::User, feedback).log_draft(tx, Verb::Decline, &draft)?;
            find(tx, id)
        })
    }

    /// Takes back a draft that has not left yet.
    pub fn unsend_draft(&mut self, actor: &Actor, id: &str) -> Result<Draft> {
        let draft = self.draft(id)?;
        owned(actor, &draft)?;
        self.write(|tx| {
            step(tx, id, &[DraftState::Queued], DraftState::Editing)?;
            tx.execute("UPDATE drafts SET send_at = NULL, try_at = NULL, error = NULL WHERE id = ?", [id])?;
            find(tx, id)
        })
    }

    pub fn discard_draft(&mut self, actor: &Actor, id: &str) -> Result<()> {
        self.write(|tx| {
            let draft = find(tx, id)?;
            owned(actor, &draft)?;
            if matches!(draft.state, DraftState::Sending | DraftState::Sent) {
                return Err(Error::Refused(format!("this draft is {}", draft.state)));
            }
            tx.execute("DELETE FROM drafts WHERE id = ?", [id])?;
            Ok(())
        })?;
        let _ = fs::remove_dir_all(self.files_of(id));
        Ok(())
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

    /// The server has taken the message. Nothing that goes wrong with the copy
    /// here makes that uncertain again.
    pub fn draft_sent(&mut self, id: &str) -> Result<()> {
        self.db.execute(
            "UPDATE drafts SET state = 'sent', error = NULL, updated_at = ?2 WHERE id = ?1",
            params![id, crate::now()],
        )?;
        Ok(())
    }

    /// Drafts that went out and are not filed yet.
    pub fn unfiled_drafts(&self) -> Result<Vec<Draft>> {
        all(&self.db, "SELECT * FROM drafts WHERE state = 'sent' AND rfc_id IS NULL", [], read)
    }

    /// Files a draft that went out as the message it became.
    pub fn file_draft(&mut self, id: &str, mail: &Incoming) -> Result<Arrived> {
        let draft = self.draft(id)?;
        let arrived = self.arrive(&draft.account_id, Role::Sent, None, true, false, mail)?;
        self.db.execute(
            "UPDATE drafts SET rfc_id = ?2, thread_id = ?3 WHERE id = ?1",
            params![id, mail.rfc_id, arrived.thread_id],
        )?;
        let _ = fs::remove_dir_all(self.files_of(id));
        Ok(arrived)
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
        self.db.execute(
            "UPDATE drafts SET state = ?2, error = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, state, to_json(error)?, crate::now()],
        )?;
        Ok(())
    }

    /// Drafts a crash left half sent. Call it when no other process sends.
    pub fn recover_drafts(&mut self) -> Result<()> {
        let error = Problem {
            kind: ProblemKind::Interrupted,
            host: None,
            said: None,
            text: "Lihua stopped while this was being sent".into(),
        };
        self.db.execute("UPDATE drafts SET state = 'unsure', error = ? WHERE state = 'sending'", [to_json(&error)?])?;
        Ok(())
    }

    /// The draft as the bytes that go to the server.
    pub fn compose(&self, id: &str) -> Result<crate::compose::Outgoing> {
        let draft = self.draft(id)?;
        let account: Account = self.account(&draft.account_id)?;
        let original = draft.message_id.as_deref().map(|id| self.message(id)).transpose()?;
        crate::compose::compose(&draft, &account, original.as_ref())
    }
}

pub(super) fn valid(address: &str) -> Result<()> {
    let fits = address.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
    }) && !address
        .contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | ',' | ';'));
    if fits { Ok(()) } else { Err(Error::Refused(format!("{address:?} is no mail address"))) }
}
