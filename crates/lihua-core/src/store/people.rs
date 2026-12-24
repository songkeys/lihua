use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

use super::{Actor, By, Outcome, Store, activity::Batch, agents, all, one, threads};
use crate::{Error, Kind, Level, Message, Person, Place, Result, Verb};

/// How the user stands with a sender.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    /// Has never been let in or turned away.
    New,
    Known,
    /// Their mail goes straight to Done.
    Blocked,
}

impl Standing {
    fn as_str(self) -> &'static str {
        match self {
            Standing::New => "new",
            Standing::Known => "known",
            Standing::Blocked => "blocked",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub address: String,
    pub name: String,
    /// How many messages came from them, and how many went to them.
    pub received: u32,
    pub sent: u32,
    pub standing: Standing,
    /// What the user says they are, over what their mail looks like.
    pub kind: Option<Kind>,
}

fn read(row: &Row) -> rusqlite::Result<Contact> {
    Ok(Contact {
        address: row.get("address")?,
        name: row.get("name")?,
        received: row.get("received")?,
        sent: row.get("sent")?,
        standing: match &*row.get::<_, String>("standing")? {
            "known" => Standing::Known,
            "blocked" => Standing::Blocked,
            _ => Standing::New,
        },
        kind: row.get("kind")?,
    })
}

pub(super) fn find(db: &Connection, address: &str) -> Result<Option<Contact>> {
    one(db, "SELECT * FROM people WHERE address = ?", [address], read)
}

/// Whether an address is one of the user's own.
pub(super) fn is_user(db: &Connection, address: &str) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM own WHERE address = ?)";
    Ok(db.prepare_cached(sql)?.query_row([address], |r| r.get(0))?)
}

/// Someone wrote. Whoever did before Lihua was here is `known`.
pub(super) fn heard_from(db: &Connection, person: &Person, date: i64, known: bool) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO people (address, name, received, last_at, standing) VALUES (?1, ?2, 1, ?3, iif(?4, 'known', 'new'))
         ON CONFLICT DO UPDATE SET received = received + 1, last_at = max(last_at, ?3),
           name = CASE WHEN ?2 <> '' AND ?3 >= last_at THEN ?2 ELSE name END,
           standing = iif(?4 AND standing = 'new', 'known', standing)",
    )?
    .execute(params![person.address, person.name, date, known])?;
    Ok(())
}

/// The user wrote to these people from an account, which lets them in.
pub(super) fn wrote_to<'a>(
    db: &Connection,
    account_id: &str,
    people: impl Iterator<Item = &'a Person>,
    date: i64,
) -> Result<()> {
    let mut wrote = db.prepare_cached(
        "INSERT INTO people (address, name, sent, last_at, standing) SELECT ?1, ?2, 1, ?3, 'known'
           WHERE NOT EXISTS (SELECT 1 FROM own WHERE address = ?1)
         ON CONFLICT DO UPDATE SET sent = sent + 1, last_at = max(last_at, ?3), name = iif(name = '', ?2, name),
           standing = iif(standing = 'new', 'known', standing)",
    )?;
    let mut from_there = db.prepare_cached("INSERT OR IGNORE INTO written_to (account_id, address) VALUES (?1, ?2)")?;
    for person in people {
        wrote.execute(params![person.address, person.name, date])?;
        from_there.execute([account_id, &person.address])?;
    }
    Ok(())
}

pub(super) fn set(db: &Connection, address: &str, standing: Standing, kind: Option<Kind>) -> Result<()> {
    db.execute(
        "INSERT INTO people (address, standing, kind) VALUES (?1, ?2, ?3)
         ON CONFLICT DO UPDATE SET standing = ?2, kind = ?3",
        params![address, standing.as_str(), kind],
    )?;
    Ok(())
}

/// Whether `actor` may say what becomes of a sender's mail: it counts in every
/// account they write to.
pub(super) fn check(db: &Connection, actor: &Actor, address: &str) -> Result<()> {
    agents::check(db, actor, Level::Triage, None)?;
    let accounts: Vec<String> =
        all(db, "SELECT DISTINCT account_id FROM messages WHERE from_address = ?", [address], |r| r.get(0))?;
    accounts.iter().try_for_each(|account| agents::check(db, actor, Level::Triage, Some(account)))
}

impl Store {
    pub fn contact(&self, address: &str) -> Result<Option<Contact>> {
        find(&self.db, address)
    }

    /// People whose name or address has a word starting with `text`: those
    /// the user writes to most first, senders that are machines last.
    pub fn contacts(&self, text: &str, limit: u32) -> Result<Vec<Contact>> {
        let start = format!("{}%", text.trim().replace(['%', '_'], ""));
        all(
            &self.db,
            "SELECT * FROM people
             WHERE (address LIKE ?1 OR name LIKE ?1 OR name LIKE '% ' || ?1 OR address LIKE '%@' || ?1)
               AND standing <> 'blocked' AND (kind IS NULL OR kind = 'person')
               AND address NOT IN (SELECT address FROM own)
             ORDER BY sent DESC,
               EXISTS (SELECT 1 FROM threads t WHERE t.address = people.address AND t.kind <> 'person'),
               received DESC, last_at DESC
             LIMIT ?2",
            params![start, limit],
            read,
        )
    }

    /// Writes down that a mailing list was asked to stop.
    pub fn unsubscribed(&mut self, actor: &Actor, message: &Message, reason: Option<&str>) -> Result<()> {
        Batch::new(&By::now(actor), reason).log_message(&self.db, Verb::Unsubscribe, message)
    }
}

pub(super) fn welcome(db: &Connection, by: &By, address: &str) -> Result<Outcome> {
    judge(db, by, address, Verb::Welcome, Standing::Known, Place::Inbox, &[Place::Screener])
}

pub(super) fn block(db: &Connection, by: &By, address: &str) -> Result<Outcome> {
    let from = [Place::Screener, Place::Inbox, Place::Later];
    judge(db, by, address, Verb::Block, Standing::Blocked, Place::Done, &from)
}

fn judge(
    db: &Connection,
    by: &By,
    address: &str,
    verb: Verb,
    standing: Standing,
    to: Place,
    from: &[Place],
) -> Result<Outcome> {
    let person = judged(db, by, address)?;
    let batch = Batch::new(by, None);
    set(db, &person.address, standing, person.kind)?;
    batch.log_person(db, verb, &person, &Contact { standing, ..person.clone() })?;
    let ids: Vec<(String, Place)> =
        all(db, "SELECT id, place FROM threads WHERE address = ?", [&person.address], |r| Ok((r.get(0)?, r.get(1)?)))?;
    for (id, place) in ids {
        if from.contains(&place) {
            threads::change(db, &batch, verb, &id, |state| {
                (state.place, state.later_until) = (to, None);
                if to == Place::Done {
                    state.unread.clear();
                }
            })?;
        }
    }
    Ok(batch.outcome())
}

pub(super) fn sort(db: &Connection, by: &By, address: &str, kind: Kind) -> Result<Outcome> {
    let person = judged(db, by, address)?;
    let batch = Batch::new(by, None);
    set(db, &person.address, person.standing, Some(kind))?;
    batch.log_person(db, Verb::Sort, &person, &Contact { kind: Some(kind), ..person.clone() })?;
    threads::refresh_from(db, &person.address)?;
    Ok(batch.outcome())
}

/// The sender somebody has something to say about, if they may.
fn judged(db: &Connection, by: &By, address: &str) -> Result<Contact> {
    let address = address.trim().to_lowercase();
    check(db, &by.actor, &address)?;
    find(db, &address)?.ok_or(Error::NotFound(address))
}
