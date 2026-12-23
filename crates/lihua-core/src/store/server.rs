//! What the store knows about the mail server, for sync: which mailboxes it
//! has, where in them each message is, and what still has to change there.

use rusqlite::{Connection, Row, params};

use super::{Store, all, one, threads};
use crate::{Place, Result, Role};

#[derive(Clone, Debug, PartialEq)]
pub struct Mailbox {
    pub id: i64,
    pub name: String,
    pub role: Role,
    pub uid_validity: Option<u32>,
    pub uid_next: Option<u32>,
    pub mod_seq: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub mailbox_id: i64,
    pub role: Role,
    pub uid: u32,
    pub seen: bool,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerChange {
    /// Into the mailbox with this role: inbox, archive, spam or trash.
    Move(Role),
    Seen(bool),
}

impl ServerChange {
    fn columns(self) -> (&'static str, &'static str) {
        match self {
            ServerChange::Move(role) => ("place", role.as_str()),
            ServerChange::Seen(true) => ("seen", "1"),
            ServerChange::Seen(false) => ("seen", "0"),
        }
    }
}

fn mailbox(row: &Row) -> rusqlite::Result<Mailbox> {
    Ok(Mailbox {
        id: row.get("id")?,
        name: row.get("name")?,
        role: row.get("role")?,
        uid_validity: row.get("uid_validity")?,
        uid_next: row.get("uid_next")?,
        mod_seq: row.get("mod_seq")?,
    })
}

/// Compares where a conversation's messages are on the server, and whether
/// they are read there, with how it should be, and notes the difference.
pub(super) fn want(db: &Connection, thread_id: &str, place: Place) -> Result<()> {
    let role = match place {
        Place::Inbox | Place::Later | Place::Screener => Role::Inbox,
        Place::Done => Role::Archive,
        Place::Spam => Role::Spam,
        Place::Trash => Role::Trash,
    };
    let messages: Vec<(String, bool)> =
        all(db, "SELECT id, unread FROM messages WHERE thread_id = ?", [thread_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    for (id, unread) in messages {
        let locations = locations(db, &id)?;
        let kept: Vec<Role> =
            locations.iter().map(|l| l.role).filter(|r| !matches!(r, Role::Sent | Role::Drafts)).collect();
        let settled = kept.is_empty()
            || match role {
                Role::Archive => !kept.iter().any(|r| matches!(r, Role::Inbox | Role::Spam | Role::Trash)),
                role => kept.contains(&role),
            };
        note(db, &id, ServerChange::Move(role), settled)?;
        note(db, &id, ServerChange::Seen(!unread), locations.iter().all(|l| l.seen != unread))?;
    }
    Ok(())
}

fn note(db: &Connection, message_id: &str, change: ServerChange, settled: bool) -> Result<()> {
    let (what, value) = change.columns();
    if settled {
        db.prepare_cached("DELETE FROM wants WHERE message_id = ? AND what = ?")?.execute([message_id, what])?;
    } else {
        db.prepare_cached(
            "INSERT INTO wants (message_id, what, value) VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE SET value = ?3, tries = 0, error = NULL WHERE value <> ?3",
        )?
        .execute([message_id, what, value])?;
    }
    Ok(())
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
                seen: r.get("seen")?,
            })
        },
    )
}

/// A message the store knew has turned up in the inbox: somebody moved it
/// there on another device, unless Lihua is about to move it away.
pub(super) fn back_in_inbox(db: &Connection, message_id: &str, thread_id: &str) -> Result<()> {
    let leaving: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM wants WHERE message_id = ? AND what = 'place')",
        [message_id],
        |r| r.get(0),
    )?;
    let state = threads::state(db, thread_id)?;
    if !leaving && matches!(state.place, Place::Done | Place::Spam | Place::Trash) {
        db.execute("UPDATE threads SET place = 'inbox' WHERE id = ?", [thread_id])?;
    }
    Ok(())
}

impl Store {
    /// Takes the server's list of mailboxes, keeping what is known of those
    /// that are still there.
    pub fn set_mailboxes(&mut self, account_id: &str, found: &[(String, Role)]) -> Result<Vec<Mailbox>> {
        self.write(|tx| {
            for (name, role) in found {
                tx.execute(
                    "INSERT INTO mailboxes (account_id, name, role) VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET role = ?3",
                    params![account_id, name, role],
                )?;
            }
            for known in all(tx, "SELECT * FROM mailboxes WHERE account_id = ?", [account_id], mailbox)? {
                if !found.iter().any(|(name, _)| *name == known.name) {
                    tx.execute("DELETE FROM mailboxes WHERE id = ?", [known.id])?;
                }
            }
            all(tx, "SELECT * FROM mailboxes WHERE account_id = ? ORDER BY id", [account_id], mailbox)
        })
    }

    pub fn mailboxes(&self, account_id: &str) -> Result<Vec<Mailbox>> {
        all(&self.db, "SELECT * FROM mailboxes WHERE account_id = ? ORDER BY id", [account_id], mailbox)
    }

    /// Notes how far a mailbox has been read.
    pub fn mailbox_read(&mut self, id: i64, uid_validity: u32, uid_next: u32, mod_seq: Option<i64>) -> Result<()> {
        self.db.execute(
            "UPDATE mailboxes SET uid_validity = ?2, uid_next = ?3, mod_seq = ?4 WHERE id = ?1",
            params![id, uid_validity, uid_next, mod_seq],
        )?;
        Ok(())
    }

    /// The server numbered a mailbox anew: every uid known in it is void.
    pub fn mailbox_renumbered(&mut self, id: i64) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE threads SET unsettled = 1 WHERE id IN
                   (SELECT m.thread_id FROM locations l JOIN messages m ON m.id = l.message_id WHERE l.mailbox_id = ?)",
                [id],
            )?;
            tx.execute("DELETE FROM locations WHERE mailbox_id = ?", [id])?;
            tx.execute("UPDATE mailboxes SET uid_validity = NULL, uid_next = NULL, mod_seq = NULL WHERE id = ?", [id])?;
            Ok(())
        })
    }

    /// The uids known in a mailbox with their read flags, lowest first.
    pub fn uids(&self, mailbox_id: i64) -> Result<Vec<(u32, bool)>> {
        all(&self.db, "SELECT uid, seen FROM locations WHERE mailbox_id = ? ORDER BY uid", [mailbox_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
    }

    /// Whether a message the server names by its Message-ID is here in full.
    pub fn has(&self, account_id: &str, rfc_id: &str) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM messages WHERE account_id = ? AND rfc_id = ? AND NOT partial)",
            [account_id, rfc_id],
            |r| r.get(0),
        )?)
    }

    /// Notes that a message the store has is also at this place on the server,
    /// without downloading it again. False when the store has no such message.
    pub fn locate(&mut self, account_id: &str, rfc_id: &str, mailbox_id: i64, uid: u32, seen: bool) -> Result<bool> {
        self.write(|tx| {
            let found = one(
                tx,
                "SELECT id, thread_id FROM messages WHERE account_id = ? AND rfc_id = ?",
                [account_id, rfc_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )?;
            let Some((id, thread_id)) = found else { return Ok(false) };
            tx.execute(
                "INSERT OR REPLACE INTO locations (mailbox_id, uid, message_id, seen) VALUES (?1, ?2, ?3, ?4)",
                params![mailbox_id, uid, id, seen],
            )?;
            let role: Role = tx.query_row("SELECT role FROM mailboxes WHERE id = ?", [mailbox_id], |r| r.get(0))?;
            if role == Role::Inbox {
                back_in_inbox(tx, &id, &thread_id)?;
            }
            Ok(true)
        })
    }

    /// Takes read flags as the server has them. A flag the user changed here
    /// and the server has not heard of yet stays as the user wants it.
    pub fn server_flags(&mut self, mailbox_id: i64, flags: &[(u32, bool)]) -> Result<()> {
        self.write(|tx| {
            for (uid, seen) in flags {
                let changed = tx
                    .prepare_cached("UPDATE locations SET seen = ?3 WHERE mailbox_id = ?1 AND uid = ?2 AND seen <> ?3")?
                    .execute(params![mailbox_id, uid, seen])?;
                if changed == 0 {
                    continue;
                }
                let thread: Option<String> = one(
                    tx,
                    "UPDATE messages SET unread = NOT ?3 WHERE NOT outgoing
                       AND id = (SELECT message_id FROM locations WHERE mailbox_id = ?1 AND uid = ?2)
                       AND NOT EXISTS (SELECT 1 FROM wants w WHERE w.message_id = messages.id AND w.what = 'seen')
                     RETURNING thread_id",
                    params![mailbox_id, uid, seen],
                    |r| r.get(0),
                )?;
                if let Some(thread) = thread {
                    threads::refresh(tx, &thread)?;
                }
            }
            Ok(())
        })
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
                tx.prepare_cached("DELETE FROM locations WHERE mailbox_id = ?1 AND uid = ?2")?
                    .execute(params![mailbox_id, uid])?;
            }
            Ok(())
        })
    }

    /// Follows what was moved on other devices: a conversation with nothing
    /// left in the server's inbox is done there, or deleted, and is so here.
    pub fn settle(&mut self, account_id: &str) -> Result<()> {
        self.write(|tx| {
            let moved: Vec<String> = all(
                tx,
                "UPDATE threads SET unsettled = 0 WHERE unsettled AND account_id = ? RETURNING id",
                [account_id],
                |r| r.get(0),
            )?;
            for id in moved {
                let roles: Vec<Role> = all(
                    tx,
                    "SELECT DISTINCT b.role FROM messages m JOIN locations l ON l.message_id = m.id
                       JOIN mailboxes b ON b.id = l.mailbox_id WHERE m.thread_id = ?",
                    [&id],
                    |r| r.get(0),
                )?;
                let leaving: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM wants w JOIN messages m ON m.id = w.message_id WHERE m.thread_id = ? AND w.what = 'place')",
                    [&id],
                    |r| r.get(0),
                )?;
                let state = threads::state(tx, &id)?;
                if leaving || roles.contains(&Role::Inbox) || !matches!(state.place, Place::Inbox | Place::Later | Place::Screener) {
                    continue;
                }
                let place = match () {
                    _ if roles.contains(&Role::Archive) || roles.contains(&Role::Other) => Place::Done,
                    _ if roles.contains(&Role::Trash) => Place::Trash,
                    _ if roles.contains(&Role::Spam) => Place::Spam,
                    _ => Place::Done,
                };
                tx.execute("UPDATE threads SET place = ?2, later_until = NULL WHERE id = ?1", params![id, place])?;
            }
            Ok(())
        })
    }

    /// What the server should change for an account, oldest first.
    pub fn wants(&self, account_id: &str) -> Result<Vec<Want>> {
        let rows = all(
            &self.db,
            "SELECT w.* FROM wants w JOIN messages m ON m.id = w.message_id WHERE m.account_id = ? ORDER BY m.row, w.what",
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
                let change = match &*what {
                    "seen" => ServerChange::Seen(value == "1"),
                    _ => ServerChange::Move(value.parse()?),
                };
                Ok(Want { locations: locations(&self.db, &message_id)?, message_id, change, tries })
            })
            .collect()
    }

    /// The server took a read flag.
    pub fn server_marked(&mut self, want: &Want, seen: bool) -> Result<()> {
        self.write(|tx| {
            tx.execute("UPDATE locations SET seen = ?2 WHERE message_id = ?1", params![want.message_id, seen])?;
            done(tx, want)
        })
    }

    /// The server moved a message out of `from` and, when it said so, to
    /// `to`: a mailbox and the uid the message has there.
    pub fn server_moved(&mut self, want: &Want, from: &Location, to: Option<(i64, u32)>) -> Result<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM locations WHERE mailbox_id = ?1 AND uid = ?2", params![from.mailbox_id, from.uid])?;
            if let Some((mailbox, uid)) = to {
                tx.execute(
                    "INSERT OR REPLACE INTO locations (mailbox_id, uid, message_id, seen) VALUES (?1, ?2, ?3, ?4)",
                    params![mailbox, uid, want.message_id, from.seen],
                )?;
            }
            done(tx, want)
        })
    }

    /// Lets a wish go: the message is no longer there to change.
    pub fn drop_want(&mut self, want: &Want) -> Result<()> {
        done(&self.db, want)
    }

    pub fn want_failed(&mut self, want: &Want, error: &str) -> Result<()> {
        let (what, value) = want.change.columns();
        self.db.execute(
            "UPDATE wants SET tries = tries + 1, error = ?4 WHERE message_id = ?1 AND what = ?2 AND value = ?3",
            [&*want.message_id, what, value, error],
        )?;
        Ok(())
    }

    /// Notes how the last sync of an account went.
    pub fn synced(&mut self, account_id: &str, error: Option<&str>) -> Result<()> {
        self.db.execute(
            "UPDATE accounts SET error = ?2, synced_at = CASE WHEN ?2 IS NULL THEN ?3 ELSE synced_at END WHERE id = ?1",
            params![account_id, error, crate::now()],
        )?;
        Ok(())
    }
}

/// Removes a wish, unless the user has changed their mind in the meantime.
fn done(db: &Connection, want: &Want) -> Result<()> {
    let (what, value) = want.change.columns();
    db.execute(
        "DELETE FROM wants WHERE message_id = ?1 AND what = ?2 AND value = ?3",
        [&*want.message_id, what, value],
    )?;
    Ok(())
}
