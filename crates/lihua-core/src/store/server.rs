//! What the store knows about the mail server, for sync: which mailboxes it
//! has, where in them each message is, and what still has to change there.

use std::{borrow::Cow, collections::HashSet};

use rusqlite::{Connection, Row, params};

use super::{Store, all, drafts::passed_over, one, threads, to_json, words};
use crate::{Place, Problem, Result, Role};

/// A mailbox as the server's list has it.
#[derive(Clone, Debug, PartialEq)]
pub struct ListEntry {
    pub name: String,
    pub role: Role,
    /// What the user calls it, if it is a folder of theirs.
    pub folder: Option<String>,
}

/// A mailbox on the server, and how far it has been read (RFC 4549).
#[derive(Clone, Debug, PartialEq)]
pub struct Mailbox {
    pub id: i64,
    pub name: String,
    pub role: Role,
    pub folder: Option<String>,
    /// It is a folder that the user has deleted here, and the server not yet.
    pub deleted: bool,
    /// The uids known in it are good for as long as the server says the same.
    pub uid_validity: Option<u32>,
    /// New mail has this uid or a higher one. `None` before the first look.
    pub uid_next: Option<u32>,
    /// Up to where the flags are known (CONDSTORE).
    pub mod_seq: Option<i64>,
    /// How many of the oldest messages in it were never listed.
    pub older: u32,
    /// How many there were at the last look, if that accounts for all of them.
    pub count: Option<u32>,
    /// When it was last listed from the first known message on.
    pub listed_at: Option<i64>,
    /// Where to go on from, in the words of a service that has no uids.
    pub cursor: Option<String>,
}

/// A flag of a message that means something here as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flag {
    Seen,
    /// What is pinned here. Gmail shows a star.
    Flagged,
}

impl Flag {
    fn as_str(self) -> &'static str {
        match self {
            Flag::Seen => "seen",
            Flag::Flagged => "flagged",
        }
    }
}

/// Which of them a message has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub seen: bool,
    pub flagged: bool,
}

impl Flags {
    pub fn has(self, flag: Flag) -> bool {
        match flag {
            Flag::Seen => self.seen,
            Flag::Flagged => self.flagged,
        }
    }

    fn each(self) -> [(Flag, bool); 2] {
        [Flag::Seen, Flag::Flagged].map(|flag| (flag, self.has(flag)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub mailbox_id: i64,
    pub role: Role,
    pub uid: u32,
    pub flags: Flags,
}

/// Something about a message that should be different on the server.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub message_id: String,
    pub change: ServerChange,
    /// Where the message is now.
    pub locations: Vec<Location>,
    pub tries: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ServerChange {
    /// Into the mailbox with this role: inbox, archive, spam or trash.
    Move(Role),
    Flag(Flag, bool),
    /// Into the folder of the user's that is this mailbox, or out of it.
    Folder(i64, bool),
    /// Out of Spam or Trash, for good.
    Delete,
}

impl ServerChange {
    fn columns(self) -> (Cow<'static, str>, &'static str) {
        let yes_or_no = |on| if on { "1" } else { "0" };
        match self {
            ServerChange::Move(role) => ("place".into(), role.as_str()),
            ServerChange::Flag(flag, on) => (flag.as_str().into(), yes_or_no(on)),
            ServerChange::Folder(mailbox, on) => (format!("folder {mailbox}").into(), yes_or_no(on)),
            ServerChange::Delete => ("gone".into(), yes_or_no(true)),
        }
    }

    fn read(what: &str, value: &str) -> Result<ServerChange> {
        let on = value == "1";
        Ok(match (what, what.strip_prefix("folder ").and_then(|mailbox| mailbox.parse().ok())) {
            (_, Some(mailbox)) => ServerChange::Folder(mailbox, on),
            ("seen", _) => ServerChange::Flag(Flag::Seen, on),
            ("flagged", _) => ServerChange::Flag(Flag::Flagged, on),
            ("gone", _) => ServerChange::Delete,
            _ => ServerChange::Move(value.parse()?),
        })
    }
}

fn mailbox(row: &Row) -> rusqlite::Result<Mailbox> {
    Ok(Mailbox {
        id: row.get("id")?,
        name: row.get("name")?,
        role: row.get("role")?,
        folder: row.get("folder")?,
        deleted: row.get::<_, Option<String>>("folder")?.is_none() && row.get::<_, Option<u32>>("tries")?.is_some(),
        uid_validity: row.get("uid_validity")?,
        uid_next: row.get("uid_next")?,
        mod_seq: row.get("mod_seq")?,
        older: row.get("older")?,
        count: row.get("count")?,
        listed_at: row.get("listed_at")?,
        cursor: row.get("cursor")?,
    })
}

/// The mailbox a place is on the server. Later is Lihua's own and leaves mail
/// in the inbox, and so does the screener until the user decides.
fn role_of(place: Place) -> Role {
    match place {
        Place::Inbox | Place::Later | Place::Screener => Role::Inbox,
        Place::Done => Role::Archive,
        Place::Spam => Role::Spam,
        Place::Trash => Role::Trash,
    }
}

/// Whether a conversation that is nowhere on the server may just be too old
/// for it to show. QQ Mail and NetEase may let mail programs see only the last
/// 30 days, which is a setting on their web pages.
fn out_of_sight(db: &Connection, thread_id: &str) -> Result<bool> {
    let came: Option<i64> =
        db.query_row("SELECT max(date) FROM messages WHERE thread_id = ? AND NOT outgoing", [thread_id], |r| r.get(0))?;
    // A day less, whatever clock the server goes by.
    let Some(came) = came.filter(|at| *at < crate::now() - 29 * 24 * 3_600_000) else { return Ok(false) };
    let shows_older: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM threads t JOIN mailboxes b ON b.account_id = t.account_id AND b.role = 'inbox'
           JOIN locations l ON l.mailbox_id = b.id JOIN messages m ON m.id = l.message_id
           WHERE t.id = ? AND m.date < ?)",
        params![thread_id, came],
        |r| r.get(0),
    )?;
    Ok(!shows_older)
}

/// Whether nobody knows where on the server some of what came in is.
fn is_missed(db: &Connection, thread_id: &str) -> Result<bool> {
    let sql = "SELECT 1 FROM messages m WHERE thread_id = ? AND NOT outgoing
        AND NOT EXISTS (SELECT 1 FROM locations l WHERE l.message_id = m.id)";
    Ok(db.prepare_cached(sql)?.exists([thread_id])?)
}

/// Compares a conversation that was changed here with how the server last had
/// it, and notes the difference. `was` is the place it has left. Of one that
/// comes back to the inbox, `inbox` are the messages to put there, if known.
pub(super) fn want(db: &Connection, thread_id: &str, was: Place, place: Place, inbox: &[String]) -> Result<()> {
    struct Line {
        id: String,
        outgoing: bool,
        /// It was to move already, or has and nobody knows where it is yet.
        moving: bool,
        /// Where it is, but for the copies that never move.
        at: Vec<Role>,
    }
    let messages = all(
        db,
        "SELECT id, outgoing, EXISTS (SELECT 1 FROM wants w WHERE w.message_id = m.id AND w.what = 'place'), unread, pinned
         FROM messages m WHERE thread_id = ? ORDER BY date",
        [thread_id],
        |r| Ok((Line { id: r.get(0)?, outgoing: r.get(1)?, moving: r.get(2)?, at: vec![] }, wanted(r)?)),
    )?;
    let mut lines = vec![];
    for (line, flags) in messages {
        let locations = locations(db, &line.id)?;
        note_flags(db, &line.id, flags, &locations)?;
        let roles = locations.into_iter().map(|l| l.role);
        lines.push(Line { at: roles.filter(|r| !matches!(r, Role::Sent | Role::Drafts)).collect(), ..line });
    }
    let role = role_of(place);
    if role == role_of(was) {
        return Ok(());
    }
    if was.is_thrown() {
        // It was to be deleted, perhaps. Whoever takes it out of there has thought again.
        lines.iter().try_for_each(|line| note(db, &line.id, ServerChange::Delete, true))?;
    }
    let thrown = |line: &Line| line.at.iter().any(|role| role.is_thrown());
    // One message in the server's inbox is enough to show the conversation
    // there. The others were put away long before, and stay so.
    let shown = lines.iter().any(|l| l.at.contains(&Role::Inbox));
    let is_there = |l: &Line| l.moving || !l.at.is_empty();
    let newest = lines.iter().rposition(|l| !l.outgoing && is_there(l) && (was.is_thrown() || !thrown(l)));
    for (i, line) in lines.iter().enumerate() {
        let shows = match inbox {
            _ if line.at.contains(&Role::Inbox) => true,
            [] => !shown && newest == Some(i),
            known => known.contains(&line.id),
        };
        let role = if role == Role::Inbox && !shows { Role::Archive } else { role };
        let settled = match role {
            _ if line.at.is_empty() => !line.moving,
            Role::Trash => line.at.contains(&Role::Trash),
            Role::Spam => line.outgoing || line.at.contains(&Role::Spam),
            Role::Archive if line.at.contains(&Role::Inbox) => false,
            Role::Inbox if line.at.contains(&Role::Inbox) => true,
            // Deleted by itself on another device, it stays deleted. With
            // its conversation it comes back.
            _ if thrown(line) => !line.moving && !was.is_thrown(),
            Role::Inbox => false,
            _ => true,
        };
        note(db, &line.id, ServerChange::Move(role), settled)?;
    }
    Ok(())
}

/// Notes that the server has to delete a conversation that was thrown away. What
/// the user sent stays among what they sent, unless it went to Trash as well.
pub(super) fn want_deleted(db: &Connection, thread_id: &str) -> Result<()> {
    let sql = "SELECT id, EXISTS (SELECT 1 FROM wants w WHERE w.message_id = m.id AND w.what = 'place'
            AND w.value IN ('spam', 'trash')) FROM messages m WHERE thread_id = ?";
    for (message, moving) in all(db, sql, [thread_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))? {
        let thrown = moving || locations(db, &message)?.iter().any(|at| at.role.is_thrown());
        note(db, &message, ServerChange::Delete, !thrown)?;
    }
    Ok(())
}

/// Notes that the server has to delete what is in Spam or Trash there and was
/// never listed. What comes from now on has a higher uid. At Microsoft it need
/// not, and mailboxes have no next one: there it is told by being listed.
pub(super) fn empty(db: &Connection, place: Place, account_id: Option<&str>) -> Result<()> {
    db.execute(
        "UPDATE mailboxes SET emptied = ifnull(uid_next, ?3)
         WHERE role = ?1 AND account_id = ifnull(?2, account_id) AND older > 0",
        params![role_of(place), account_id, u32::MAX],
    )?;
    db.execute(&format!("UPDATE accounts SET older_{place} = 0 WHERE id = ifnull(?, id)"), [account_id])?;
    Ok(())
}

/// The flags a message should have by what is known of it here.
fn wanted(row: &Row) -> rusqlite::Result<Flags> {
    Ok(Flags { seen: !row.get("unread")?, flagged: row.get("pinned")? })
}

/// Notes which flags of a message the server has to change.
fn want_flags(db: &Connection, message_id: &str) -> Result<()> {
    let flags = one(db, "SELECT unread, pinned FROM messages WHERE id = ?", [message_id], wanted)?;
    flags.map_or(Ok(()), |flags| note_flags(db, message_id, flags, &locations(db, message_id)?))
}

fn note_flags(db: &Connection, message_id: &str, flags: Flags, at: &[Location]) -> Result<()> {
    for (flag, on) in flags.each() {
        note(db, message_id, ServerChange::Flag(flag, on), at.iter().all(|l| l.flags.has(flag) == on))?;
    }
    Ok(())
}

fn note(db: &Connection, message_id: &str, change: ServerChange, settled: bool) -> Result<()> {
    let (what, value) = change.columns();
    if settled {
        db.prepare_cached("DELETE FROM wants WHERE message_id = ? AND what = ?")?.execute([message_id, &what])?;
    } else {
        db.prepare_cached(
            "INSERT INTO wants (message_id, what, value) VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE SET value = ?3, tries = 0, error = NULL WHERE value <> ?3",
        )?
        .execute([message_id, &what, value])?;
    }
    Ok(())
}

/// Notes which messages of a conversation the server has to put into a folder,
/// or take out of one, for them to be where the user wants them.
pub(super) fn want_folders(db: &Connection, thread_id: &str) -> Result<()> {
    let sql = "SELECT m.id, b.id,
          EXISTS (SELECT 1 FROM json_each(m.folders) WHERE value = b.folder) AS wanted,
          EXISTS (SELECT 1 FROM locations l WHERE l.message_id = m.id AND l.mailbox_id = b.id) AS there
        FROM messages m JOIN mailboxes b ON b.account_id = m.account_id AND b.folder IS NOT NULL
        WHERE m.thread_id = ? AND (wanted <> there
          OR EXISTS (SELECT 1 FROM wants WHERE message_id = m.id AND what = 'folder ' || b.id))";
    let row = |r: &Row| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?));
    for (message, mailbox, wanted, there) in all(db, sql, [thread_id], row)? {
        let there: bool = there;
        note(db, &message, ServerChange::Folder(mailbox, wanted), wanted == there)?;
    }
    Ok(())
}

/// Follows a message into the folders that the server has it in, and out of the
/// others. What the user wants and the server has not heard of yet stays as
/// they want it.
pub(super) fn refile(db: &Connection, message_id: &str) -> Result<()> {
    db.prepare_cached(
        "DELETE FROM wants WHERE message_id = ?1 AND what LIKE 'folder %'
           AND value = EXISTS (SELECT 1 FROM locations WHERE message_id = ?1 AND 'folder ' || mailbox_id = what)",
    )?
    .execute([message_id])?;
    let sql = "UPDATE messages SET folders = now.folders FROM
          (SELECT json_group_array(b.folder ORDER BY b.folder) AS folders
           FROM messages m JOIN mailboxes b ON b.account_id = m.account_id AND b.folder IS NOT NULL
             LEFT JOIN wants w ON w.message_id = m.id AND w.what = 'folder ' || b.id
           WHERE m.id = ?1 AND ifnull(w.value = '1',
             EXISTS (SELECT 1 FROM locations l WHERE l.message_id = m.id AND l.mailbox_id = b.id))) AS now
        WHERE id = ?1 AND messages.folders <> now.folders RETURNING thread_id";
    let thread: Option<String> = one(db, sql, [message_id], |r| r.get(0))?;
    thread.map_or(Ok(()), |thread| threads::refresh(db, &thread))
}

fn locations(db: &Connection, message_id: &str) -> Result<Vec<Location>> {
    all(
        db,
        "SELECT l.*, b.role FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id WHERE l.message_id = ?",
        [message_id],
        |r| {
            Ok(Location {
                mailbox_id: r.get("mailbox_id")?,
                role: r.get("role")?,
                uid: r.get("uid")?,
                flags: Flags { seen: r.get("seen")?, flagged: r.get("flagged")? },
            })
        },
    )
}

pub(super) fn keep_location(
    db: &Connection,
    message_id: &str,
    (mailbox, uid): (i64, u32),
    Flags { seen, flagged }: Flags,
) -> Result<()> {
    db.prepare_cached(
        "INSERT OR REPLACE INTO locations (mailbox_id, uid, message_id, seen, flagged) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?
    .execute(params![mailbox, uid, message_id, seen, flagged])?;
    Ok(())
}

/// Notes a flag as the server has it for one copy of a message. Gives which
/// message that is, if it is news.
fn set_flag(db: &Connection, mailbox_id: i64, uid: u32, flag: Flag, on: bool) -> Result<Option<String>> {
    let flag = flag.as_str();
    let sql = format!(
        "UPDATE locations SET {flag} = ?3 WHERE mailbox_id = ?1 AND uid = ?2 AND {flag} <> ?3 RETURNING message_id"
    );
    one(db, &sql, params![mailbox_id, uid, on], |r| r.get(0))
}

/// A message the store knew has turned up somewhere on the server.
pub(super) fn found(db: &Connection, message_id: &str, at: (i64, u32), flags: Flags) -> Result<()> {
    keep_location(db, message_id, at, flags)?;
    refile(db, message_id)?;
    words::look_again(db, message_id)?;
    // Of two copies one may well be unread. Read anywhere is read, and pinned
    // anywhere is pinned.
    let alone = locations(db, message_id)?.len() == 1;
    for (flag, on) in flags.each().into_iter().filter(|(_, on)| *on || alone) {
        take_flag(db, message_id, flag, on)?;
    }
    let role: Role = db.query_row("SELECT role FROM mailboxes WHERE id = ?", [at.0], |r| r.get(0))?;
    if role == Role::Inbox { back_in_inbox(db, message_id) } else { Ok(()) }
}

/// Takes a flag as the server has it. One the user changed here and the server
/// has not heard of yet stays as the user wants it.
fn take_flag(db: &Connection, message_id: &str, flag: Flag, on: bool) -> Result<()> {
    let changes = match flag {
        Flag::Seen => "unread = NOT ?2 WHERE unread = ?2 AND NOT outgoing",
        Flag::Flagged => "pinned = ?2 WHERE pinned <> ?2",
    };
    let sql = format!(
        "UPDATE messages SET {changes} AND id = ?1
           AND NOT EXISTS (SELECT 1 FROM wants w WHERE w.message_id = messages.id AND w.what = ?3)
         RETURNING thread_id"
    );
    let thread: Option<String> = one(db, &sql, params![message_id, on, flag.as_str()], |r| r.get(0))?;
    thread.map_or(Ok(()), |thread| threads::refresh(db, &thread))
}

/// Forgets what is in a mailbox, and gives which messages that were. Where that
/// leaves their conversations is for [`Store::settle`].
fn clear(db: &Connection, mailbox_id: i64) -> Result<Vec<String>> {
    db.execute(
        "UPDATE threads SET unsettled = 1 WHERE id IN
           (SELECT m.thread_id FROM locations l JOIN messages m ON m.id = l.message_id WHERE l.mailbox_id = ?)",
        [mailbox_id],
    )?;
    all(db, "DELETE FROM locations WHERE mailbox_id = ? RETURNING message_id", [mailbox_id], |r| r.get(0))
}

/// Lets go of what was to be put into a folder or taken out of it, and gives
/// which messages that were.
pub(super) fn want_nothing_in(db: &Connection, mailbox_id: i64) -> Result<Vec<String>> {
    let (what, _) = ServerChange::Folder(mailbox_id, true).columns();
    all(db, "DELETE FROM wants WHERE what = ? RETURNING message_id", [what], |r| r.get(0))
}

/// Forgets a mailbox. What was in it is where else it is.
pub(super) fn forget_mailbox(db: &Connection, id: i64) -> Result<()> {
    let were_there = [clear(db, id)?, want_nothing_in(db, id)?].concat();
    db.execute("DELETE FROM mailboxes WHERE id = ?", [id])?;
    were_there.iter().try_for_each(|message| refile(db, message))
}

fn mailboxes(db: &Connection, account_id: &str) -> Result<Vec<Mailbox>> {
    all(db, "SELECT * FROM mailboxes WHERE account_id = ? AND name IS NOT NULL ORDER BY id", [account_id], mailbox)
}

/// Somebody moved a message to the inbox on another device, unless Lihua is
/// about to move it away.
fn back_in_inbox(db: &Connection, message_id: &str) -> Result<()> {
    db.execute(
        "UPDATE threads SET place = 'inbox', gone = 0 WHERE place IN ('done', 'spam', 'trash')
           AND id = (SELECT thread_id FROM messages WHERE id = ?1)
           AND NOT EXISTS (SELECT 1 FROM wants WHERE message_id = ?1 AND what = 'place')",
        [message_id],
    )?;
    Ok(())
}

impl Store {
    /// Takes the server's list of mailboxes, keeping what is known of those
    /// that are still there. One that is for something else now is a new one.
    /// What the user did to a folder holds until the list shows it.
    /// `labels` says that a message can be in several folders.
    pub fn set_mailboxes(&mut self, account_id: &str, found: &[ListEntry], labels: bool) -> Result<Vec<Mailbox>> {
        struct Known {
            id: i64,
            name: Option<String>,
            role: Role,
            folder: Option<String>,
            /// There is nothing about it that the server was yet to hear.
            settled: bool,
        }
        self.write(|tx| {
            let sql = "SELECT id, name, role, folder, tries IS NULL FROM mailboxes WHERE account_id = ?";
            let known = all(tx, sql, [account_id], |r| {
                Ok(Known { id: r.get(0)?, name: r.get(1)?, role: r.get(2)?, folder: r.get(3)?, settled: r.get(4)? })
            })?;
            let mut names: HashSet<_> = known.iter().filter_map(|row| row.name.as_ref()).collect();
            for Known { id, name, role, folder, settled } in &known {
                let same = |entry: &&ListEntry| name.as_ref() == Some(&entry.name) && entry.role == *role;
                // One that the server has made or renamed since looks like a new one.
                let made = |entry: &&ListEntry| {
                    !settled && folder.is_some() && entry.folder == *folder && !names.contains(&entry.name)
                };
                match found.iter().find(same).or_else(|| found.iter().find(made)) {
                    Some(entry) if *settled || entry.folder == *folder => {
                        names.insert(&entry.name);
                        tx.execute(
                            "UPDATE mailboxes SET name = ?2, folder = ?3, tries = NULL
                             WHERE id = ?1 AND (name IS NOT ?2 OR folder IS NOT ?3 OR tries IS NOT NULL)",
                            params![id, entry.name, entry.folder],
                        )?;
                        if entry.folder != *folder {
                            let sql = "SELECT message_id FROM locations WHERE mailbox_id = ?1
                                UNION SELECT message_id FROM wants WHERE what = 'folder ' || ?1";
                            let there: Vec<String> = all(tx, sql, [id], |r| r.get(0))?;
                            there.iter().try_for_each(|message| refile(tx, message))?;
                        }
                    }
                    None if name.is_some() && (*settled || folder.is_none()) => forget_mailbox(tx, *id)?,
                    _ => {}
                }
            }
            for ListEntry { name, role, folder } in found {
                tx.execute(
                    "INSERT INTO mailboxes (account_id, name, role, folder) VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                    params![account_id, name, role, folder],
                )?;
            }
            tx.execute(
                "UPDATE accounts SET labels = ?2, folders = now.folders
                 FROM (SELECT json_group_array(DISTINCT folder ORDER BY folder) AS folders
                   FROM mailboxes WHERE account_id = ?1 AND folder IS NOT NULL) AS now
                 WHERE id = ?1 AND (labels <> ?2 OR accounts.folders <> now.folders)",
                params![account_id, labels],
            )?;
            mailboxes(tx, account_id)
        })
    }

    /// The mailboxes that the server has, as far as it has told.
    pub fn mailboxes(&self, account_id: &str) -> Result<Vec<Mailbox>> {
        mailboxes(&self.db, account_id)
    }

    /// Notes how far a mailbox has been read.
    pub fn mailbox_read(&mut self, mailbox: &Mailbox) -> Result<()> {
        let Mailbox { id, uid_validity, uid_next, mod_seq, older, count, listed_at, cursor, .. } = mailbox;
        self.db.execute(
            "UPDATE mailboxes SET uid_validity = ?2, uid_next = ?3, mod_seq = ?4, older = ?5, count = ?6, listed_at = ?7,
               cursor = ?8, emptied = CASE WHEN ?5 > 0 THEN emptied END WHERE id = ?1",
            params![id, uid_validity, uid_next, mod_seq, older, count, listed_at, cursor],
        )?;
        Ok(())
    }

    /// The server numbered a mailbox anew: every uid known in it is void. Gives
    /// the mailbox as nobody has looked at it.
    pub fn mailbox_renumbered(&mut self, id: i64) -> Result<Mailbox> {
        self.write(|tx| {
            clear(tx, id)?.iter().try_for_each(|message| refile(tx, message))?;
            tx.execute("UPDATE copies SET mailbox_id = NULL WHERE mailbox_id = ?", [id])?;
            let sql =
                "UPDATE mailboxes SET uid_validity = NULL, uid_next = NULL, mod_seq = NULL, older = 0, emptied = NULL,
                count = NULL, listed_at = NULL, cursor = NULL WHERE id = ? RETURNING *";
            Ok(tx.query_row(sql, [id], mailbox)?)
        })
    }

    /// The mailboxes of an account that the user has emptied, each with a uid: what
    /// was never listed in it below that is still to be deleted.
    pub fn emptied(&self, account_id: &str) -> Result<Vec<(i64, u32)>> {
        let sql = "SELECT id, emptied FROM mailboxes WHERE account_id = ? AND emptied IS NOT NULL";
        all(&self.db, sql, [account_id], |r| Ok((r.get(0)?, r.get(1)?)))
    }

    /// The newest message that a mailbox has handed over before: its header, or
    /// what it says.
    pub fn handed_over(&self, mailbox_id: i64, words: bool) -> Result<Option<u32>> {
        let sql = "SELECT l.uid FROM locations l JOIN messages m ON m.id = l.message_id
            WHERE l.mailbox_id = ?1 AND (NOT ?2 OR EXISTS (SELECT 1 FROM bodies b WHERE b.row = m.row))
            ORDER BY l.uid DESC LIMIT 1";
        one(&self.db, sql, params![mailbox_id, words], |r| r.get(0))
    }

    /// The uids known in a mailbox with their flags, lowest first.
    pub fn uids(&self, mailbox_id: i64) -> Result<Vec<(u32, Flags)>> {
        let sql = "SELECT uid, seen, flagged FROM locations WHERE mailbox_id = ? ORDER BY uid";
        all(&self.db, sql, [mailbox_id], |r| Ok((r.get(0)?, Flags { seen: r.get(1)?, flagged: r.get(2)? })))
    }

    /// Where on the server a message is.
    pub fn locations(&self, message_id: &str) -> Result<Vec<Location>> {
        locations(&self.db, message_id)
    }

    /// Where on the server the newest messages of an account are that came since
    /// then and were only listed, or only those of them that somebody waits for:
    /// their ids, each with a mailbox and the uid there. One that is in two
    /// mailboxes is named twice.
    pub fn to_read(
        &self,
        account_id: &str,
        since: i64,
        waited_for: bool,
        limit: usize,
    ) -> Result<Vec<(String, i64, u32)>> {
        let which = if waited_for { "m.lacking = 2" } else { "m.lacking" };
        let sql = format!(
            "SELECT m.id, l.mailbox_id, l.uid FROM messages m JOIN locations l ON l.message_id = m.id
             WHERE m.account_id = ? AND {which} AND m.date >= ? ORDER BY m.date DESC LIMIT ?"
        );
        all(&self.db, &sql, params![account_id, since, limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    }

    /// Notes that something was read from an account's server for which old mail
    /// would have taken so long, at the pace it comes in. Says until when all
    /// that was read would have taken.
    pub fn account_read(&mut self, account_id: &str, takes: i64) -> Result<i64> {
        let sql = "UPDATE accounts SET read_until = max(read_until, ?2) + ?3 WHERE id = ?1 RETURNING read_until";
        let until = one(&self.db, sql, params![account_id, crate::now(), takes], |r| r.get(0))?;
        Ok(until.unwrap_or_default())
    }

    /// Takes flags as the server has them.
    pub fn server_flags(&mut self, mailbox_id: i64, flags: &[(u32, Flags)]) -> Result<()> {
        self.write(|tx| {
            for (uid, flags) in flags {
                for (flag, on) in flags.each() {
                    if let Some(message) = set_flag(tx, mailbox_id, *uid, flag, on)? {
                        take_flag(tx, &message, flag, on)?;
                    }
                }
            }
            Ok(())
        })
    }

    /// Which of these messages, that a mailbox leaves out for now, it can be
    /// taken to have no more: those that are in another one as well, where a copy
    /// in Sent or Drafts says nothing, for those never move. And in Spam and Trash
    /// what was never seen elsewhere or is old enough to be cleared, unless the
    /// user wants it somewhere else: should it be back, it is new again.
    pub fn surely_gone(&self, mailbox_id: i64, uids: &[u32]) -> Result<Vec<u32>> {
        let sql = format!(
            "SELECT uid FROM locations l WHERE mailbox_id = ?1 AND uid IN (SELECT value FROM json_each(?2))
               AND (EXISTS (SELECT 1 FROM locations o JOIN mailboxes b ON b.id = o.mailbox_id
                   WHERE o.message_id = l.message_id AND b.id <> ?1 AND b.role NOT IN ('sent', 'drafts'))
                 OR (SELECT role FROM mailboxes WHERE id = ?1) IN ('spam', 'trash')
                   AND NOT EXISTS (SELECT 1 FROM wants w WHERE w.message_id = l.message_id AND w.what = 'place')
                   AND EXISTS (SELECT 1 FROM messages m JOIN threads t ON t.id = m.thread_id
                     WHERE m.id = l.message_id AND (m.date < ?3 OR {})))",
            threads::ONLY_THROWN
        );
        let month_ago = crate::now() - 30 * 24 * 3_600_000;
        all(&self.db, &sql, params![mailbox_id, to_json(&uids)?, month_ago], |r| r.get(0))
    }

    /// Notes that messages are no longer in a mailbox. Where that leaves their
    /// conversations is for [`Store::settle`], once every mailbox was read:
    /// they may have moved to one that comes later.
    pub fn server_gone(&mut self, mailbox_id: i64, uids: &[u32]) -> Result<()> {
        self.write(|tx| {
            for uid in uids {
                tx.prepare_cached(
                    "UPDATE threads SET unsettled = 1 WHERE id = (SELECT m.thread_id FROM locations l
                       JOIN messages m ON m.id = l.message_id WHERE l.mailbox_id = ?1 AND l.uid = ?2)",
                )?
                .execute(params![mailbox_id, uid])?;
                let sql = "DELETE FROM locations WHERE mailbox_id = ?1 AND uid = ?2 RETURNING message_id";
                let message: Option<String> = one(tx, sql, params![mailbox_id, uid], |r| r.get(0))?;
                message.map_or(Ok(()), |message| refile(tx, &message))?;
            }
            Ok(())
        })
    }

    /// Follows what was moved on other devices: a conversation with nothing
    /// left in the server's inbox is done there, or deleted, and is so here. Of
    /// what was thrown away nothing stays here once the server has cleared it.
    /// True when there is more: somebody may have emptied the whole of Trash.
    pub fn settle(&mut self, account_id: &str) -> Result<bool> {
        self.write(|tx| Ok(settle_some(tx, account_id)? == SOME))
    }

    /// What the server should change for an account, oldest first.
    pub fn wants(&self, account_id: &str) -> Result<Vec<Want>> {
        // Asked before every step, and mostly there is nothing. With a plain JOIN
        // SQLite would begin with the messages, and go through all of them.
        let rows = all(
            &self.db,
            "SELECT w.* FROM wants w CROSS JOIN messages m ON m.id = w.message_id
             WHERE m.account_id = ? ORDER BY m.row, w.what",
            [account_id],
            |r| {
                Ok((
                    r.get::<_, String>("message_id")?,
                    r.get::<_, String>("what")?,
                    r.get::<_, String>("value")?,
                    r.get("tries")?,
                ))
            },
        )?;
        rows.into_iter()
            .map(|(message_id, what, value, tries)| {
                let change = ServerChange::read(&what, &value)?;
                Ok(Want { locations: locations(&self.db, &message_id)?, message_id, change, tries })
            })
            .collect()
    }

    /// The server took a flag for one copy of a message.
    pub fn server_marked(&mut self, want: &Want, at: &Location, flag: Flag, on: bool) -> Result<()> {
        self.write(|tx| {
            set_flag(tx, at.mailbox_id, at.uid, flag, on)?;
            // The user may have thought again while the server was at it.
            want_flags(tx, &want.message_id)
        })
    }

    /// The server moved a message, which left these places, and when it said so,
    /// to `to`: a mailbox and the uid the message has there. If it did not, the
    /// wish stands until the message is seen there: the user may think again.
    pub fn server_moved(&mut self, want: &Want, left: &[Location], to: Option<(i64, u32)>) -> Result<()> {
        self.write(|tx| {
            let wanted = is_wanted(tx, want)?;
            for from in left {
                tx.execute(
                    "DELETE FROM locations WHERE mailbox_id = ?1 AND uid = ?2",
                    params![from.mailbox_id, from.uid],
                )?;
            }
            if let Some(to) = to {
                let any = |flag| want.locations.iter().any(|l| l.flags.has(flag));
                let flags = Flags { seen: any(Flag::Seen), flagged: any(Flag::Flagged) };
                keep_location(tx, &want.message_id, to, flags)?;
            }
            if wanted {
                if to.is_some() {
                    done(tx, want)?;
                }
                return refile(tx, &want.message_id);
            }
            // The user thought again while the server was at it.
            let sql = "SELECT t.id, t.place FROM threads t JOIN messages m ON m.thread_id = t.id WHERE m.id = ?";
            let thread: Option<(String, Place)> = one(tx, sql, [&want.message_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let Some((thread, place)) = thread else { return Ok(()) };
            if let ServerChange::Move(_) = want.change {
                let change = ServerChange::Move(role_of(place));
                note(tx, &want.message_id, change, change == want.change)?;
            }
            want_folders(tx, &thread)
        })
    }

    /// Lets a wish go: the message is no longer there to change.
    pub fn drop_want(&mut self, want: &Want) -> Result<()> {
        self.write(|tx| {
            done(tx, want)?;
            refile(tx, &want.message_id)
        })
    }

    /// Notes that the server refused a change. What it refuses twice shows as
    /// the account's error for as long as it is wanted.
    pub fn want_failed(&mut self, want: &Want, error: &Problem) -> Result<()> {
        let (what, value) = want.change.columns();
        // Two copies of a message are one try.
        self.db.execute(
            "UPDATE wants SET tries = ?4, error = ?5 WHERE message_id = ?1 AND what = ?2 AND value = ?3",
            params![want.message_id, &*what, value, want.tries + 1, to_json(error)?],
        )?;
        Ok(())
    }

    /// The server let Lihua in: what kept it out is over.
    pub fn reached(&mut self, account_id: &str) -> Result<()> {
        self.db.execute("UPDATE accounts SET error = NULL WHERE id = ? AND error IS NOT NULL", [account_id])?;
        Ok(())
    }

    /// Notes how the last sync of an account went.
    pub fn synced(&mut self, account_id: &str, error: Option<&Problem>) -> Result<()> {
        self.write(|tx| {
            if error.is_none() {
                // The first time shows what other addresses the user writes
                // from. One that mostly writes to them is somebody else's:
                // there are clients that pass a letter on in its author's name.
                // In Spam and Trash nobody can tell who sent a letter.
                tx.execute(
                    "UPDATE accounts SET aliases = (SELECT json_group_array(from_address) FROM
                       (SELECT from_address FROM messages m JOIN threads t ON t.id = m.thread_id
                        WHERE m.account_id = ?1 AND from_address NOT IN (SELECT address FROM own)
                          AND t.place NOT IN ('spam', 'trash')
                        GROUP BY from_address HAVING sum(outgoing) > 2 AND 2 * sum(outgoing) > count(*)
                        ORDER BY sum(outgoing) DESC))
                     WHERE id = ?1 AND synced_at IS NULL",
                    [account_id],
                )?;
            }
            tx.execute(
                "UPDATE accounts SET error = ?2, synced_at = CASE WHEN ?2 IS NULL THEN ?3 ELSE synced_at END WHERE id = ?1",
                params![account_id, error.map(to_json).transpose()?, crate::now()],
            )?;
            Ok(())
        })
    }
}

/// How many conversations are settled at once.
const SOME: usize = 200;

/// Settles the next conversations of an account, and says how many that were.
fn settle_some(db: &Connection, account_id: &str) -> Result<usize> {
    // An older one may be in the part of the inbox that is still to be listed,
    // and waits until then.
    let since: Option<i64> = one(
        db,
        "SELECT ifnull((SELECT m.date FROM locations l JOIN messages m ON m.id = l.message_id
           WHERE l.mailbox_id = b.id ORDER BY l.uid LIMIT 1), ?2)
         FROM mailboxes b WHERE b.account_id = ?1 AND b.role = 'inbox' AND b.older > 0",
        params![account_id, i64::MAX],
        |r| r.get(0),
    )?;
    // One that was thrown away may have to go. So it waits while somebody is
    // answering it, and while the server does not show where it would be.
    let settled = format!(
        "UPDATE threads SET unsettled = 0 WHERE id IN (SELECT id FROM threads t
           WHERE unsettled AND account_id = ?1 AND date >= ?2 AND (place NOT IN ('spam', 'trash')
             OR place IN (SELECT role FROM mailboxes WHERE account_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM drafts d WHERE d.thread_id = t.id AND d.state <> 'sent' AND NOT {}))
           LIMIT ?3) RETURNING id",
        passed_over!()
    );
    let ids: Vec<String> = all(db, &settled, params![account_id, since.unwrap_or(i64::MIN), SOME], |r| r.get(0))?;
    let deleted = format!(
        "DELETE FROM wants WHERE what = 'gone' AND message_id IN (SELECT id FROM messages m WHERE {NOWHERE})
         RETURNING message_id"
    );
    for id in &ids {
        // What the user deleted for good goes once it is nowhere, whatever has come in since.
        let deleted: Vec<String> = all(db, &deleted, [id], |r| r.get(0))?;
        deleted.iter().try_for_each(|message| threads::forget(db, "m.id = ?", message))?;
        // What is nowhere on the server has no words to be had.
        db.prepare_cached(&format!("UPDATE messages AS m SET lacking = 0 WHERE lacking AND {NOWHERE}"))?
            .execute([id])?;
        let roles: Vec<(Role, bool)> = all(
            db,
            "SELECT DISTINCT b.role, m.outgoing FROM messages m JOIN locations l ON l.message_id = m.id
               JOIN mailboxes b ON b.id = l.mailbox_id WHERE m.thread_id = ?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let is_in = |role| roles.iter().any(|(at, _)| *at == role);
        let leaving = "SELECT 1 FROM wants w JOIN messages m ON m.id = w.message_id
            WHERE m.thread_id = ? AND w.what = 'place'";
        // A letter that waits for an answer was never in the server's inbox.
        let unanswered = "SELECT 1 FROM threads t
            WHERE id = ? AND (place = 'later' OR place = 'inbox' AND woken_at IS NOT NULL)
              AND NOT EXISTS (SELECT 1 FROM messages m WHERE m.thread_id = t.id AND NOT m.outgoing)";
        if is_in(Role::Inbox)
            || db.prepare_cached(leaving)?.exists([id])?
            || !is_in(Role::Trash) && db.prepare_cached(unanswered)?.exists([id])?
        {
            if !deleted.is_empty() {
                threads::refresh(db, id)?;
            }
            continue;
        }
        let (was, gone): (Place, bool) = db
            .prepare_cached("SELECT place, gone FROM threads WHERE id = ?")?
            .query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        // The user's own letters may have stayed there when the rest was thrown
        // away.
        let put_away =
            |(at, own): &(Role, bool)| matches!(at, Role::Archive | Role::Other) && !(*own && was.is_thrown());
        let place = match () {
            _ if was.is_thrown() && is_in(Role::Trash) => Place::Trash,
            _ if was.is_thrown() && is_in(Role::Spam) => Place::Spam,
            _ if roles.iter().any(put_away) => Place::Done,
            _ if was.is_thrown() => {
                db.execute("DELETE FROM drafts WHERE thread_id = ? AND state <> 'sent'", [id])?;
                threads::forget(db, NOWHERE, id)?;
                threads::refresh(db, id)?;
                Place::Done
            }
            // Something of it may be in the part of the archive that is still to
            // be listed.
            _ if was == Place::Done && is_missed(db, id)? => continue,
            _ if is_in(Role::Trash) => Place::Trash,
            _ if is_in(Role::Spam) => Place::Spam,
            _ if out_of_sight(db, id)? => continue,
            _ => Place::Done,
        };
        if gone {
            threads::forget(db, NOWHERE, id)?;
        }
        if gone || !deleted.is_empty() {
            threads::refresh(db, id)?;
        }
        // Once the server has deleted what it was to delete, what has come in since shows.
        let deleting = "EXISTS (SELECT 1 FROM wants w JOIN messages m ON m.id = w.message_id
            WHERE m.thread_id = ?1 AND w.what = 'gone')";
        let sql = format!(
            "UPDATE threads SET gone = gone AND place = ?2 AND {deleting}, place = ?2, later_until = NULL WHERE id = ?1"
        );
        db.prepare_cached(&sql)?.execute(params![id, place])?;
    }
    Ok(ids.len())
}

/// Of the messages `m` of a conversation, those that are nowhere on the server.
const NOWHERE: &str = "m.thread_id = ? AND NOT EXISTS (SELECT 1 FROM locations l WHERE l.message_id = m.id)";

/// Whether a wish is still what the user wants.
fn is_wanted(db: &Connection, want: &Want) -> Result<bool> {
    let (what, value) = want.change.columns();
    let sql = "SELECT 1 FROM wants WHERE message_id = ?1 AND what = ?2 AND value = ?3";
    Ok(db.prepare_cached(sql)?.exists([&*want.message_id, &*what, value])?)
}

/// Removes a wish, unless the user wants something else by now.
fn done(db: &Connection, want: &Want) -> Result<()> {
    let (what, value) = want.change.columns();
    db.execute(
        "DELETE FROM wants WHERE message_id = ?1 AND what = ?2 AND value = ?3",
        [&*want.message_id, &*what, value],
    )?;
    Ok(())
}
