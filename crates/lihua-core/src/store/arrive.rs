use std::{fs, path::Path};

use rusqlite::{Connection, params};

use super::{Store, all, json, one, people, search, server, settings, threads, to_json};
use crate::{Attachment, Kind, Level, Person, Place, Result, Role, ids, mime::Incoming};

/// What became of a message that came in.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrived {
    pub message_id: String,
    pub thread_id: String,
    /// It was not here before.
    pub fresh: bool,
    /// Worth telling the user about right away: someone wrote, or a code came.
    pub notify: bool,
}

impl Store {
    /// Files a message under its conversation and decides where that goes.
    ///
    /// `at` is where the server keeps it. `first_sync` is mail that was there
    /// before Lihua: its senders are no strangers and nothing announces it.
    pub fn arrive(
        &mut self,
        account_id: &str,
        role: Role,
        at: Option<(i64, u32)>,
        seen: bool,
        first_sync: bool,
        mail: &Incoming,
    ) -> Result<Arrived> {
        let id = mail.id(account_id);
        let attachments = self.keep_files(&id, mail)?;
        self.write(|tx| {
            // Anybody can write the user's address over a letter. What comes in
            // from outside is read like the rest.
            let own = people::is_user(tx, &mail.from.address)?;
            let outgoing = role == Role::Sent || own && !matches!(role, Role::Inbox | Role::Spam);
            let known = one(tx, "SELECT thread_id, partial FROM messages WHERE id = ?", [&id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))
            })?;
            let (thread_id, fresh) = match known {
                Some((thread_id, partial)) => {
                    if partial && !mail.partial {
                        write_message(tx, &id, &thread_id, account_id, mail, &attachments, None)?;
                        threads::refresh(tx, &thread_id)?;
                    }
                    if role == Role::Sent {
                        sent(tx, &id)?;
                    }
                    (thread_id, false)
                }
                None => {
                    let thread_id = thread_for(tx, account_id, &id, mail)?;
                    write_message(
                        tx,
                        &id,
                        &thread_id,
                        account_id,
                        mail,
                        &attachments,
                        Some((!seen && !outgoing, outgoing)),
                    )?;
                    if role == Role::Sent {
                        let recipients = mail.to.iter().chain(&mail.cc).chain(&mail.bcc);
                        people::wrote_to(tx, account_id, recipients, mail.date)?;
                    } else if !own && !matches!(role, Role::Spam | Role::Trash) {
                        people::heard_from(tx, &mail.from, mail.date, first_sync)?;
                    }
                    place(tx, &thread_id, role, own, first_sync, mail)?;
                    (thread_id, true)
                }
            };
            match at {
                Some(at) if fresh => server::keep_location(tx, &id, at, seen)?,
                Some(at) => server::found(tx, &id, at, seen)?,
                None => {}
            }
            let state = threads::state(tx, &thread_id)?;
            if fresh {
                if role == Role::Inbox && state.place == Place::Done {
                    // Muted or blocked: it leaves the server's inbox as well.
                    server::want(tx, &thread_id, Place::Inbox, Place::Done, &[])?;
                }
                threads::refresh(tx, &thread_id)?;
            }
            let notify = fresh
                && !first_sync
                && !own
                && state.place == Place::Inbox
                && state.unread.contains(&id)
                && matches!(mail.kind, Kind::Person | Kind::Code);
            Ok(Arrived { message_id: id, thread_id, fresh, notify })
        })
    }

    /// Writes the files a message carries to disk.
    fn keep_files(&self, message_id: &str, mail: &Incoming) -> Result<Vec<Attachment>> {
        let folder = self.files_of(message_id);
        let mut kept: Vec<Attachment> = vec![];
        for (i, file) in mail.files.iter().enumerate() {
            // Each has a folder of its own: two may have one name.
            let folder = folder.join(i.to_string());
            fs::create_dir_all(&folder)?;
            let path = folder.join(&file.name);
            fs::write(&path, &file.data)?;
            mark_received(&path);
            // The end of a cut message is missing, and so is the end of its last file.
            let whole = !mail.partial || i + 1 < mail.files.len();
            kept.push(file.describe(message_id, i, whole.then(|| path.to_string_lossy().into_owned())));
        }
        Ok(kept)
    }
}

/// Tells the system where the file came from, so that it asks before running a
/// program that came by mail, as it does with a download.
fn mark_received(path: &Path) {
    #[cfg(target_os = "macos")]
    let _ = xattr::set(path, "com.apple.quarantine", format!("0081;{:x};Lihua;", crate::now() / 1000).as_bytes());
    #[cfg(windows)]
    let _ = fs::write(format!("{}:Zone.Identifier", path.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = path;
}

fn write_message(
    db: &Connection,
    id: &str,
    thread_id: &str,
    account_id: &str,
    mail: &Incoming,
    attachments: &[Attachment],
    flags: Option<(bool, bool)>,
) -> Result<()> {
    let recipients = threads::Recipients {
        to: mail.to.clone(),
        cc: mail.cc.clone(),
        bcc: mail.bcc.clone(),
        reply_to: mail.reply_to.clone(),
    };
    let (unread, outgoing) = flags.unwrap_or_default();
    db.prepare_cached(
        "INSERT INTO messages (id, thread_id, account_id, rfc_id, refs, from_name, from_address, recipients, subject, date,
           kind, code, snippet, text, history, html, unsubscribe, unread, outgoing, partial)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
         ON CONFLICT (id) DO UPDATE SET kind = ?11, code = ?12, snippet = ?13, text = ?14, history = ?15, html = ?16, partial = ?20",
    )?
    .execute(params![
        id,
        thread_id,
        account_id,
        mail.rfc_id,
        to_json(&mail.references)?,
        mail.from.name,
        mail.from.address,
        to_json(&recipients)?,
        mail.subject,
        mail.date,
        mail.kind,
        mail.code,
        mail.snippet,
        mail.text,
        mail.history,
        mail.html,
        mail.unsubscribe.as_ref().map(to_json).transpose()?,
        unread,
        outgoing,
        mail.partial,
    ])?;
    let row: i64 = db.query_row("SELECT row FROM messages WHERE id = ?", [id], |r| r.get(0))?;

    db.execute("DELETE FROM attachments WHERE message_id = ?", [id])?;
    for (i, file) in attachments.iter().enumerate() {
        db.prepare_cached(
            "INSERT INTO attachments (id, message_id, position, name, mime, size, inline, content_id, path)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?
        .execute(params![
            file.id,
            id,
            i,
            file.name,
            file.mime,
            file.size,
            file.inline,
            file.content_id,
            file.path
        ])?;
    }

    let mut who = vec![&mail.from];
    who.extend(recipients.to.iter().chain(&recipients.cc));
    let who = who.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
    let files = attachments.iter().filter(|f| !f.inline).map(|f| &*f.name).collect::<Vec<_>>().join(" ");
    db.execute("DELETE FROM search WHERE rowid = ?", [row])?;
    db.prepare_cached("INSERT INTO search (rowid, subject, who, body) VALUES (?1, ?2, ?3, ?4)")?.execute(params![
        row,
        search::spaced(&mail.subject),
        search::spaced(&who),
        search::spaced(&format!("{} {files}", mail.text)),
    ])?;
    Ok(())
}

/// The conversation a message belongs to, by the ids it mentions. Subjects
/// are never compared: "Hello" is no conversation.
fn thread_for(db: &Connection, account_id: &str, message_id: &str, mail: &Incoming) -> Result<String> {
    let mentions: Vec<&String> = mail.references.iter().chain([&mail.rfc_id]).collect();
    let found: Vec<String> = all(
        db,
        "SELECT DISTINCT t.id FROM refs r JOIN threads t ON t.id = r.thread_id
         WHERE r.account_id = ?1 AND r.rfc_id IN (SELECT value FROM json_each(?2)) ORDER BY t.date",
        params![account_id, to_json(&mentions)?],
        |r| r.get(0),
    )?;
    let id = match found.split_first() {
        None => {
            let id = ids::derived("thr", &[message_id]);
            db.execute("INSERT INTO threads (id, account_id, place) VALUES (?1, ?2, 'done')", [&id, account_id])?;
            id
        }
        Some((first, others)) => {
            // This message ties together what looked like several conversations.
            for other in others {
                merge(db, first, other)?;
            }
            first.clone()
        }
    };
    let mut add =
        db.prepare_cached("INSERT OR IGNORE INTO refs (account_id, rfc_id, thread_id) VALUES (?1, ?2, ?3)")?;
    for mention in mentions {
        add.execute([account_id, mention, &id])?;
    }
    Ok(id)
}

fn merge(db: &Connection, into: &str, from: &str) -> Result<()> {
    for table in ["messages", "refs", "drafts", "activity"] {
        db.execute(&format!("UPDATE {table} SET thread_id = ?1 WHERE thread_id = ?2"), [into, from])?;
    }
    let (kept, gone) = (threads::state(db, into)?, threads::state(db, from)?);
    // Whichever is closer to the user's eyes wins.
    let place = if gone.place < kept.place { gone.place } else { kept.place };
    db.execute(
        "UPDATE threads SET place = ?2, pinned = ?3, muted = ?4, note = ifnull(note, ?5) WHERE id = ?1",
        params![
            into,
            place,
            kept.pinned || gone.pinned,
            kept.muted && gone.muted,
            gone.note.as_ref().map(to_json).transpose()?
        ],
    )?;
    db.execute("DELETE FROM threads WHERE id = ?", [from])?;
    Ok(())
}

/// The message is among what the user sent. A copy of it that came in, to
/// themselves or over a list, may have been here before.
pub(super) fn sent(db: &Connection, message_id: &str) -> Result<()> {
    let sent = one(
        db,
        "UPDATE messages SET outgoing = 1, unread = 0 WHERE id = ? AND NOT outgoing
         RETURNING thread_id, account_id, recipients, date",
        [message_id],
        |r| {
            let recipients: threads::Recipients = json(r, "recipients")?;
            Ok((r.get::<_, String>("thread_id")?, r.get::<_, String>("account_id")?, recipients, r.get("date")?))
        },
    )?;
    let Some((thread_id, account_id, people, date)) = sent else { return Ok(()) };
    people::wrote_to(db, &account_id, people.to.iter().chain(&people.cc).chain(&people.bcc), date)?;
    threads::refresh(db, &thread_id)
}

/// Decides where a conversation goes now that `mail` is in it.
fn place(db: &Connection, thread_id: &str, role: Role, own: bool, first_sync: bool, mail: &Incoming) -> Result<()> {
    let (place, muted, others): (Place, bool, bool) = db.query_row(
        "SELECT place, muted, EXISTS (SELECT 1 FROM messages WHERE thread_id = ?1 AND rfc_id <> ?2) FROM threads WHERE id = ?1",
        [thread_id, &mail.rfc_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let person = people::find(db, &mail.from.address)?;
    let standing = threads::standing(db, &mail.from.address)?;
    // Codes and notices follow something the user did a moment ago; only
    // people and newsletters can be strangers.
    let kind = person.and_then(|p| p.kind).unwrap_or(mail.kind);
    let stranger = !own && standing == people::Standing::New && matches!(kind, Kind::Person | Kind::Newsletter);

    let next = match role {
        Role::Inbox if muted || standing == people::Standing::Blocked => Place::Done,
        Role::Inbox if others && place == Place::Screener => Place::Screener,
        Role::Inbox if !others && stranger && !first_sync && settings(db)?.screener => Place::Screener,
        Role::Inbox => Place::Inbox,
        _ if others => return Ok(()),
        Role::Spam => Place::Spam,
        Role::Trash => Place::Trash,
        _ => Place::Done,
    };
    if next == Place::Inbox && stranger {
        people::set(db, &mail.from.address, people::Standing::Known, None)?;
    }
    db.execute(
        "UPDATE threads SET place = ?2, later_until = NULL, woken_at = NULL WHERE id = ?1",
        params![thread_id, next],
    )?;
    Ok(())
}

/// The first of `recipients` the user has never written to from this account.
/// Having written to them from another one does not count: that one may be
/// closed to the agent.
pub(super) fn stranger<'a>(
    db: &Connection,
    account_id: &str,
    recipients: impl Iterator<Item = &'a Person>,
) -> Result<Option<&'a Person>> {
    let mut written = db.prepare_cached("SELECT 1 FROM written_to WHERE account_id = ? AND address = ?")?;
    for person in recipients {
        if !written.exists([account_id, &person.address])? && !people::is_user(db, &person.address)? {
            return Ok(Some(person));
        }
    }
    Ok(None)
}

/// The level an agent has in an account, for what it may do without asking.
pub(super) fn may_send(db: &Connection, actor: &super::Actor, account_id: &str) -> Result<bool> {
    Ok(super::agents::check(db, actor, Level::Send, Some(account_id)).is_ok())
}
