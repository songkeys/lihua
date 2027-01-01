//! Messages on their way into the store: which conversation each belongs to,
//! where that goes, and what is kept of it.

use std::{collections::BTreeSet, fs};

use rusqlite::{Connection, params};

use super::{
    Store, all,
    files::mark_received,
    index, json, one,
    people::{self, Standing},
    server::{self, Flags},
    settings, threads, to_json,
    words::{self, Words},
};
use crate::{Attachment, Held, Kind, Level, Meeting, Notify, Person, Place, Result, Role, ids, mime::Incoming};

/// A message as a mailbox has it.
#[derive(Clone, Copy, Debug)]
pub struct Letter<'a> {
    pub mail: &'a Incoming,
    /// What the mailbox is for.
    pub role: Role,
    /// Where the server keeps it: the mailbox, and its uid there.
    pub at: Option<(i64, u32)>,
    pub flags: Flags,
    /// It was there before Lihua, or was thrown away. Nothing announces it, and
    /// its sender is no stranger unless it was thrown away.
    pub old: bool,
}

impl<'a> Letter<'a> {
    /// One that has just come.
    pub fn new(role: Role, mail: &'a Incoming) -> Letter<'a> {
        Letter { mail, role, at: None, flags: Flags::default(), old: false }
    }
}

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
    pub fn arrive(&mut self, account_id: &str, letter: &Letter) -> Result<Arrived> {
        let files = self.keep_files(&letter.mail.id(account_id), letter.mail)?;
        self.write(|tx| arrive(tx, account_id, letter, &files))
    }

    /// Files messages of which only the header was read: those that are here
    /// already, and old ones. Says of each whether it is here now. The others
    /// are news, and come with what they say.
    ///
    /// One that was never seen but in Spam or Trash and turns up somewhere else
    /// was taken out of there on another device. It comes like any other then.
    pub fn list(&mut self, account_id: &str, letters: &[Letter]) -> Result<Vec<bool>> {
        self.write(|tx| {
            let mut changed = BTreeSet::new();
            let mut here = vec![];
            for letter in letters {
                let id = letter.mail.id(account_id);
                if !letter.role.is_thrown()
                    && let Some(thread) = only_thrown(tx, &id)?
                {
                    threads::forget(tx, "m.id = ?", &id)?;
                    changed.insert(thread);
                }
                let is_here = letter.old || known(tx, &id)?.is_some();
                if is_here {
                    file(tx, account_id, letter, &[], &mut changed)?;
                }
                here.push(is_here);
            }
            changed.iter().try_for_each(|id| threads::refresh(tx, id))?;
            Ok(here)
        })
    }

    /// Keeps what messages say that were only listed, or came in part. `None`
    /// is one of which no more is to be had. Their files are for when somebody
    /// wants them, and then this is called `with_files`.
    pub fn fill(&mut self, letters: &[(String, Option<Incoming>)], with_files: bool) -> Result<()> {
        let files = letters.iter().map(|(id, mail)| match mail {
            Some(mail) if with_files => self.keep_files(id, mail),
            Some(mail) => Ok(mail.files.iter().enumerate().map(|(i, file)| file.describe(id, i, None)).collect()),
            None => Ok(vec![]),
        });
        let files: Vec<Vec<Attachment>> = files.collect::<Result<_>>()?;
        self.write(|tx| {
            let mut changed = BTreeSet::new();
            for ((id, mail), files) in letters.iter().zip(&files) {
                // It may be gone meanwhile, or somebody has fetched more of it.
                let Some(Known { row, thread_id, account_id, rfc_id, held }) = known(tx, id)? else { continue };
                match mail {
                    Some(mail) if held < mail.held || with_files => {
                        write_words(tx, row, id, mail, files)?;
                        // Only now it is known to be about a meeting, and there may be more about that.
                        let uid = mail.meeting.as_ref().map(uid);
                        let tied = match uid {
                            Some(uid) if only_thrown(tx, id)?.is_none() => tie(tx, &account_id, &[&rfc_id, &uid])?,
                            _ => None,
                        };
                        changed.insert(tied.unwrap_or(thread_id));
                    }
                    Some(_) => {}
                    None => words::keep(tx, row, &Words::default())?,
                }
            }
            changed.iter().try_for_each(|id| threads::refresh(tx, id))
        })
    }

    /// Writes the files a message carries to disk.
    pub(super) fn keep_files(&self, message_id: &str, mail: &Incoming) -> Result<Vec<Attachment>> {
        let mut kept: Vec<Attachment> = vec![];
        for (i, file) in mail.files.iter().enumerate() {
            let path = self.place(message_id, i, &file.name);
            path.parent().map_or(Ok(()), fs::create_dir_all)?;
            fs::write(&path, &file.data)?;
            mark_received(&path);
            kept.push(file.describe(message_id, i, file.whole.then(|| path.to_string_lossy().into_owned())));
        }
        Ok(kept)
    }
}

/// Files a message whose `files` are kept already.
pub(super) fn arrive(db: &Connection, account_id: &str, letter: &Letter, files: &[Attachment]) -> Result<Arrived> {
    let mut changed = BTreeSet::new();
    let arrived = file(db, account_id, letter, files, &mut changed)?;
    changed.iter().try_for_each(|id| threads::refresh(db, id))?;
    Ok(arrived)
}

/// What the store has of a message.
struct Known {
    row: i64,
    thread_id: String,
    account_id: String,
    rfc_id: String,
    held: Held,
}

/// The conversation of a message, if that was never seen but in Spam or Trash
/// and nobody is passing it on.
fn only_thrown(db: &Connection, id: &str) -> Result<Option<String>> {
    let sql = format!(
        "SELECT t.id FROM messages m JOIN threads t ON t.id = m.thread_id WHERE m.id = ? AND {}
           AND NOT EXISTS (SELECT 1 FROM drafts d WHERE d.thread_id = t.id AND d.state <> 'sent')",
        threads::ONLY_THROWN
    );
    one(db, &sql, [id], |r| r.get(0))
}

fn known(db: &Connection, id: &str) -> Result<Option<Known>> {
    let sql = "SELECT m.*, b.held FROM messages m LEFT JOIN bodies b ON b.row = m.row WHERE m.id = ?";
    one(db, sql, [id], |r| {
        Ok(Known {
            row: r.get("row")?,
            thread_id: r.get("thread_id")?,
            account_id: r.get("account_id")?,
            rfc_id: r.get("rfc_id")?,
            held: r.get::<_, Option<Held>>("held")?.unwrap_or_default(),
        })
    })
}

/// Files one message. What lists show of a conversation in `changed` has to be
/// worked out afterwards.
fn file(
    db: &Connection,
    account_id: &str,
    letter: &Letter,
    files: &[Attachment],
    changed: &mut BTreeSet<String>,
) -> Result<Arrived> {
    let Letter { mail, role, at, flags, old } = *letter;
    let id = mail.id(account_id);
    if let Some(Known { row, thread_id, rfc_id, held, .. }) = known(db, &id)? {
        if held < mail.held {
            write_words(db, row, &id, mail, files)?;
            changed.insert(thread_id.clone());
        }
        if rfc_id != mail.rfc_id {
            // Everyone else knows it by this one.
            db.execute("UPDATE messages SET rfc_id = ?2 WHERE id = ?1", [&id, &mail.rfc_id])?;
            mention(db, account_id, &thread_id, [&mail.rfc_id])?;
        }
        if role == Role::Sent && sent(db, &id)? {
            changed.insert(thread_id.clone());
        }
        at.map_or(Ok(()), |at| server::found(db, &id, at, flags))?;
        return Ok(Arrived { message_id: id, thread_id, fresh: false, notify: false });
    }

    // Anybody can write the user's address over a letter. What comes in from
    // outside is read like the rest.
    let own = people::is_user(db, &mail.from.address)?;
    let outgoing = role == Role::Sent || own && !matches!(role, Role::Inbox | Role::Spam);
    let thread_id = thread_for(db, account_id, &id, letter)?;
    let row = write_message(db, account_id, letter, &id, &thread_id, outgoing)?;
    if mail.held == Held::Nothing {
        index::index(db, row)?;
    } else {
        write_words(db, row, &id, mail, files)?;
    }
    if role == Role::Sent {
        let recipients = mail.to.iter().chain(&mail.cc).chain(&mail.bcc);
        people::wrote_to(db, account_id, recipients, mail.date)?;
    } else if !own && !role.is_thrown() {
        people::heard_from(db, &mail.from, mail.date, old)?;
    }
    if let Some(at) = at {
        server::keep_location(db, &id, at, flags)?;
        server::refile(db, &id)?;
    }
    let person = people::find(db, &mail.from.address)?;
    let standing = person.as_ref().map_or(Standing::New, |person| person.standing);
    let written = person.as_ref().is_some_and(|person| person.sent > 0);
    let kind = match kind(db, mail)? {
        Kind::Invitation => Kind::Invitation,
        kind => person.and_then(|person| person.kind).unwrap_or(kind),
    };
    let sender = Sender { own, standing, written, kind };
    let place = place(db, account_id, &thread_id, &id, letter, &sender)?;
    if role == Role::Inbox && !is_open(place) {
        // Muted, blocked or put away: it leaves the server's inbox as well.
        server::want(db, &thread_id, Place::Inbox, place, &[])?;
    }
    changed.insert(thread_id.clone());
    let mut arrived = Arrived { message_id: id, thread_id, fresh: true, notify: false };
    let waits = matches!(place, Place::Inbox | Place::Screener) && sender.standing != Standing::Blocked;
    if waits && !old && !flags.seen && !outgoing && is_told(db, account_id, mail, &sender, place, &arrived)? {
        db.execute("UPDATE messages SET news = 2 WHERE id = ?", [&arrived.message_id])?;
        arrived.notify = true;
    }
    Ok(arrived)
}

/// Whether the user wants to hear at once of a message that waits for them now.
fn is_told(
    db: &Connection,
    account_id: &str,
    mail: &Incoming,
    sender: &Sender,
    place: Place,
    Arrived { message_id, thread_id, .. }: &Arrived,
) -> Result<bool> {
    let level = "SELECT notify FROM accounts WHERE id = ?";
    // A code is waited for, whoever sends it, and so is all that a priority sender writes.
    let awaited = mail.kind == Kind::Code || sender.kind == Kind::Returned || sender.standing == Standing::Priority;
    let theirs = matches!(sender.kind, Kind::Person | Kind::Invitation);
    Ok(match db.prepare_cached(level)?.query_row([account_id], |r| r.get(0))? {
        Notify::Everything => true,
        // The user knows what they wrote at another address of theirs.
        _ if sender.own => false,
        // Somebody new knocks once, and then waits.
        Notify::People if place == Place::Screener => theirs && !wrote_before(db, &mail.from.address, message_id)?,
        Notify::People => awaited || theirs,
        // An answer to the user may come from a colleague of whom they wrote to.
        Notify::Known => awaited || theirs && (sender.written || wrote_in(db, thread_id)?),
        Notify::Priority => awaited,
        Notify::Nothing => false,
    })
}

/// Whether the user has written in a conversation.
fn wrote_in(db: &Connection, thread_id: &str) -> Result<bool> {
    Ok(db.prepare_cached("SELECT 1 FROM messages WHERE thread_id = ? AND outgoing")?.exists([thread_id])?)
}

/// What a message is. Whoever the user has written to is a person, whatever
/// their address looks like, unless the letter says that a machine sent it.
fn kind(db: &Connection, mail: &Incoming) -> Result<Kind> {
    let known = mail.guessed && people::find(db, &mail.from.address)?.is_some_and(|person| person.sent > 0);
    Ok(if known { Kind::Person } else { mail.kind })
}

/// Whether somebody wrote from the address before this message. What a program
/// sends in their name, such as that they are away, is not them, and what was
/// caught as spam was not heard.
fn wrote_before(db: &Connection, address: &str, id: &str) -> Result<bool> {
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM threads t JOIN messages m ON m.thread_id = t.id
           WHERE t.address = ?1 AND m.from_address = ?1 AND m.kind IN ('person', 'invitation') AND m.id <> ?2 AND NOT {})",
        threads::ONLY_THROWN
    );
    Ok(db.query_row(&sql, [address, id], |r| r.get(0))?)
}

/// Writes down a message that is new here, but for what it says.
fn write_message(
    db: &Connection,
    account_id: &str,
    letter: &Letter,
    id: &str,
    thread_id: &str,
    outgoing: bool,
) -> Result<i64> {
    let Letter { mail, flags, old, .. } = *letter;
    let recipients = threads::Recipients {
        to: mail.to.clone(),
        cc: mail.cc.clone(),
        bcc: mail.bcc.clone(),
        reply_to: mail.reply_to.clone(),
    };
    db.prepare_cached(
        "INSERT INTO messages (id, thread_id, account_id, rfc_id, refs, from_name, from_address, recipients, subject, date,
           kind, code, snippet, unsubscribe, unread, pinned, outgoing, news)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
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
        kind(db, mail)?,
        mail.code,
        mail.snippet,
        mail.unsubscribe.as_ref().map(to_json).transpose()?,
        !flags.seen && !outgoing,
        flags.flagged,
        outgoing,
        !old,
    ])?;
    Ok(db.last_insert_rowid())
}

/// Writes down what a message says, and what follows from that.
fn write_words(db: &Connection, row: i64, id: &str, mail: &Incoming, files: &[Attachment]) -> Result<()> {
    let sql = "UPDATE messages SET kind = ?2, code = ?3, snippet = ?4, meeting = ?5 WHERE row = ?1";
    db.prepare_cached(sql)?.execute(params![
        row,
        kind(db, mail)?,
        mail.code,
        mail.snippet,
        mail.meeting.as_ref().map(to_json).transpose()?
    ])?;
    let words =
        Words { held: mail.held, text: mail.text.clone(), history: mail.history.clone(), html: mail.html.clone() };
    words::keep(db, row, &words)?;

    // The beginning of a message tells no more about its files than is known.
    let whole = mail.held == Held::Whole;
    db.prepare_cached("DELETE FROM attachments WHERE message_id = ? AND position >= ? AND ?")?.execute(params![
        id,
        files.len(),
        whole
    ])?;
    for (i, file) in files.iter().enumerate() {
        db.prepare_cached(
            "INSERT INTO attachments (id, message_id, position, name, mime, size, inline, content_id, here)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET name = ?4, mime = ?5, size = ?6, inline = ?7, content_id = ?8, here = ?9
             WHERE ?10",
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
            file.path.is_some(),
            whole
        ])?;
    }
    index::index(db, row)
}

/// The conversation a message belongs to, by the ids it mentions. Subjects
/// are never compared: "Hello" is no conversation. One that is new here and was
/// thrown away already stays by itself: spam may mention whatever it likes.
fn thread_for(
    db: &Connection,
    account_id: &str,
    message_id: &str,
    Letter { mail, role, .. }: &Letter,
) -> Result<String> {
    let uid = mail.meeting.as_ref().map(uid);
    let mentions: Vec<&String> =
        if role.is_thrown() { vec![] } else { mail.references.iter().chain([&mail.rfc_id]).chain(&uid).collect() };
    if let Some(id) = tie(db, account_id, &mentions)? {
        return Ok(id);
    }
    let id = ids::derived("thr", &[message_id]);
    // It may be back, and what it once began still here.
    let sql = "INSERT INTO threads (id, account_id, place) VALUES (?1, ?2, 'done') ON CONFLICT DO NOTHING";
    db.execute(sql, [&id, account_id])?;
    mention(db, account_id, &id, mentions)?;
    Ok(id)
}

/// The conversation that has or mentions one of these ids. Several are one
/// from now on, though they did not look like it.
fn tie(db: &Connection, account_id: &str, rfc_ids: &[&String]) -> Result<Option<String>> {
    let found: Vec<String> = all(
        db,
        "SELECT DISTINCT t.id FROM refs r JOIN threads t ON t.id = r.thread_id
         WHERE r.account_id = ?1 AND r.rfc_id IN (SELECT value FROM json_each(?2)) ORDER BY t.date",
        params![account_id, to_json(&rfc_ids)?],
        |r| r.get(0),
    )?;
    let Some((first, others)) = found.split_first() else { return Ok(None) };
    for other in others {
        merge(db, first, other)?;
    }
    mention(db, account_id, first, rfc_ids.iter().copied())?;
    Ok(Some(first.clone()))
}

/// What a meeting goes by among the ids that messages mention.
fn uid(meeting: &Meeting) -> String {
    format!("uid {}", meeting.uid)
}

/// Notes that a conversation has or mentions messages with these Message-IDs.
fn mention<'a>(
    db: &Connection,
    account_id: &str,
    thread_id: &str,
    rfc_ids: impl IntoIterator<Item = &'a String>,
) -> Result<()> {
    let mut add =
        db.prepare_cached("INSERT OR IGNORE INTO refs (account_id, rfc_id, thread_id) VALUES (?1, ?2, ?3)")?;
    for rfc_id in rfc_ids {
        add.execute([account_id, rfc_id, thread_id])?;
    }
    Ok(())
}

fn merge(db: &Connection, into: &str, from: &str) -> Result<()> {
    for table in ["messages", "refs", "drafts", "activity"] {
        db.execute(&format!("UPDATE {table} SET thread_id = ?1 WHERE thread_id = ?2"), [into, from])?;
    }
    let (kept, gone) = (threads::state(db, into)?, threads::state(db, from)?);
    // Whichever is closer to the user's eyes wins.
    let place = if gone.place < kept.place { gone.place } else { kept.place };
    db.execute(
        "UPDATE threads SET gone = gone AND (SELECT gone FROM threads WHERE id = ?5), place = ?2, muted = ?3,
           note = ifnull(note, ?4) WHERE id = ?1",
        params![into, place, kept.muted && gone.muted, gone.note.as_ref().map(to_json).transpose()?, from],
    )?;
    db.execute("DELETE FROM threads WHERE id = ?", [from])?;
    Ok(())
}

/// The message is among what the user sent. A copy of it that came in, to
/// themselves or over a list, may have been here before: then this is news.
fn sent(db: &Connection, message_id: &str) -> Result<bool> {
    let sent = one(
        db,
        "UPDATE messages SET outgoing = 1, unread = 0 WHERE id = ? AND NOT outgoing
         RETURNING account_id, recipients, date",
        [message_id],
        |r| {
            let recipients: threads::Recipients = json(r, "recipients")?;
            Ok((r.get::<_, String>("account_id")?, recipients, r.get("date")?))
        },
    )?;
    let Some((account_id, people, date)) = sent else { return Ok(false) };
    people::wrote_to(db, &account_id, people.to.iter().chain(&people.cc).chain(&people.bcc), date)?;
    Ok(true)
}

/// What is known of whoever a message is from.
struct Sender {
    /// Whether that is the user's own address.
    own: bool,
    standing: Standing,
    /// Whether the user has ever written to them.
    written: bool,
    /// What the user says they are, or else what the message looks like.
    kind: Kind,
}

/// Where a conversation goes now that a message is in it.
fn place(
    db: &Connection,
    account_id: &str,
    thread_id: &str,
    message_id: &str,
    letter: &Letter,
    sender: &Sender,
) -> Result<Place> {
    let Letter { mail, role, old, .. } = *letter;
    let (place, muted, others): (Place, bool, bool) = db
        .prepare_cached(
            "SELECT place, muted, EXISTS (SELECT 1 FROM messages WHERE thread_id = ?1 AND id <> ?2)
             FROM threads WHERE id = ?1",
        )?
        .query_row([thread_id, message_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    // Old mail moves nothing that is before the user or was put away. That the
    // server has it in the inbox is news for the rest.
    if others && old && (role != Role::Inbox || is_open(place) || was_placed(db, thread_id)?) {
        return Ok(place);
    }
    let blocked = sender.standing == Standing::Blocked;
    // Codes and notices follow something the user did a moment ago; whoever
    // sends the rest can be a stranger.
    let stranger = !sender.own
        && sender.standing == Standing::New
        && matches!(sender.kind, Kind::Person | Kind::Newsletter | Kind::Invitation);

    let next = match role {
        // What others wrote in as well is not theirs to take along.
        Role::Inbox if blocked && !people::is_unwanted(db, thread_id)? => return Ok(place),
        Role::Inbox if blocked => Place::Spam,
        Role::Inbox if muted => Place::Done,
        // What a stranger began waits until the user writes in it, or somebody they know.
        Role::Inbox if place == Place::Screener && !sender.own && sender.standing == Standing::New => Place::Screener,
        // Nor has anybody let them in whose first letter was thrown away.
        Role::Inbox if (!others || place.is_thrown()) && stranger && !old && screens(db, account_id)? => {
            Place::Screener
        }
        Role::Inbox => Place::Inbox,
        Role::Sent if place == Place::Screener => Place::Inbox,
        _ if others => return Ok(place),
        Role::Spam => Place::Spam,
        Role::Trash => Place::Trash,
        _ => Place::Done,
    };
    if next == Place::Inbox && stranger {
        people::admit(db, &mail.from.address)?;
    }
    db.execute(
        "UPDATE threads SET gone = gone AND place = ?2, place = ?2, later_until = NULL, woken_at = NULL WHERE id = ?1",
        params![thread_id, next],
    )?;
    Ok(next)
}

/// Whether the user still has a conversation before them, now or later.
fn is_open(place: Place) -> bool {
    matches!(place, Place::Inbox | Place::Later | Place::Screener)
}

/// Whether somebody has decided here where a conversation is.
fn was_placed(db: &Connection, thread_id: &str) -> Result<bool> {
    let sql = "SELECT 1 FROM activity WHERE thread_id = ? AND NOT undone
        AND verb IN ('done', 'inbox', 'later', 'file', 'spam', 'trash', 'mute')";
    Ok(db.prepare_cached(sql)?.exists([thread_id])?)
}

/// Whether strangers have to wait. Until all old mail is listed, nobody can
/// tell who is one.
fn screens(db: &Connection, account_id: &str) -> Result<bool> {
    let unlisted = "SELECT 1 FROM mailboxes WHERE account_id = ? AND older > 0 AND role NOT IN ('spam', 'trash')";
    let mut unlisted = db.prepare_cached(unlisted)?;
    Ok(settings(db)?.screener && !unlisted.exists([account_id])?)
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
