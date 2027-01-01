use std::collections::HashMap;

use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

use super::{Actor, By, Outcome, Store, activity::Batch, agents, all, index::stands_alone, one, threads};
use crate::{Error, Kind, Level, Message, Person, Place, Result, Verb, classify};

/// How the user stands with a sender.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    /// Has never been let in or turned away.
    New,
    Known,
    /// What they write comes before all other mail.
    Priority,
    /// Their mail is spam.
    Blocked,
}

impl Standing {
    fn as_str(self) -> &'static str {
        match self {
            Standing::New => "new",
            Standing::Known => "known",
            Standing::Priority => "priority",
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

/// The domain somebody writes from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Company {
    pub domain: String,
    /// Whether everybody there is.
    pub blocked: bool,
}

/// Whose letters somebody may look for.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Correspondent {
    /// If `domain` is there it is everybody who writes from that, and this is
    /// who does so most.
    #[serde(flatten)]
    pub contact: Contact,
    pub domain: Option<String>,
}

fn read(row: &Row) -> rusqlite::Result<Contact> {
    Ok(Contact {
        address: row.get("address")?,
        name: row.get("name")?,
        received: row.get("received")?,
        sent: row.get("sent")?,
        standing: match &*row.get::<_, String>("standing")? {
            "known" => Standing::Known,
            "priority" => Standing::Priority,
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

/// Someone wrote. Whoever did before Lihua was here is `known`, unless everybody
/// where they are is blocked.
pub(super) fn heard_from(db: &Connection, person: &Person, date: i64, known: bool) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO people (address, name, received, last_at, standing)
           VALUES (?1, ?2, 1, ?3, CASE WHEN EXISTS (SELECT 1 FROM people WHERE address = '@' || ?5) THEN 'blocked'
                                       WHEN ?4 THEN 'known' ELSE 'new' END)
         ON CONFLICT DO UPDATE SET received = received + 1, last_at = max(last_at, ?3),
           name = CASE WHEN ?2 <> '' AND ?3 >= last_at THEN ?2 ELSE name END,
           standing = iif(?4 AND standing = 'new', 'known', standing)",
    )?
    .execute(params![person.address, person.name, date, known, classify::company(&person.address)])?;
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
         ON CONFLICT DO UPDATE SET sent = sent + 1, last_at = max(last_at, ?3), name = iif(name = '', ?2, name)",
    )?;
    let mut from_there = db.prepare_cached("INSERT OR IGNORE INTO written_to (account_id, address) VALUES (?1, ?2)")?;
    for person in people {
        wrote.execute(params![person.address, person.name, date])?;
        from_there.execute([account_id, &person.address])?;
        admit(db, &person.address)?;
    }
    Ok(())
}

/// Lets a stranger in without asking the user, and what waits from them in the
/// screener.
pub(super) fn admit(db: &Connection, address: &str) -> Result<()> {
    db.prepare_cached("UPDATE people SET standing = 'known' WHERE address = ? AND standing = 'new'")?
        .execute([address])?;
    db.prepare_cached("UPDATE threads SET place = 'inbox' WHERE address = ? AND place = 'screener'")?
        .execute([address])?;
    Ok(())
}

/// Whether nobody wrote in a conversation but the user and those they turned away.
pub(super) fn is_unwanted(db: &Connection, thread_id: &str) -> Result<bool> {
    let wanted = "SELECT 1 FROM messages m LEFT JOIN people p ON p.address = m.from_address
        WHERE m.thread_id = ? AND NOT m.outgoing AND ifnull(p.standing, 'new') <> 'blocked'";
    Ok(!db.prepare_cached(wanted)?.exists([thread_id])?)
}

pub(super) fn set(db: &Connection, address: &str, standing: Standing, kind: Option<Kind>) -> Result<()> {
    // Nothing else is kept of a whole domain than that it is blocked.
    if let Some(domain) = address.strip_prefix('@').filter(|_| standing != Standing::Blocked) {
        db.execute("DELETE FROM people WHERE address = ?", [address])?;
        return release(db, domain);
    }
    db.execute(
        "INSERT INTO people (address, standing, kind) VALUES (?1, ?2, ?3)
         ON CONFLICT DO UPDATE SET standing = ?2, kind = ?3",
        params![address, standing.as_str(), kind],
    )?;
    Ok(())
}

/// Makes strangers again of those who were blocked for writing from a domain,
/// and whom nobody has blocked by their own address.
fn release(db: &Connection, domain: &str) -> Result<()> {
    let sql = "SELECT address FROM people WHERE standing = 'blocked' AND address NOT IN (
        SELECT address FROM activity WHERE verb = ? AND NOT undone AND address IS NOT NULL)";
    let them: Vec<String> = all(db, sql, [Verb::Block], |r| r.get(0))?;
    for one in them.iter().filter(|one| classify::company(one) == Some(domain)) {
        db.execute("UPDATE people SET standing = 'new' WHERE address = ?", [one])?;
    }
    Ok(())
}

/// Whether `actor` may say what becomes of the mail from an address: it counts
/// in every account they write to. Who writes from a whole domain later may do
/// so to any.
pub(super) fn check(db: &Connection, actor: &Actor, address: &str) -> Result<()> {
    agents::check(db, actor, Level::Triage, None)?;
    // To look through all letters takes a while, and the user may say anything.
    if *actor == Actor::User {
        return Ok(());
    }
    let sql = "SELECT id FROM accounts
        WHERE ?1 LIKE '@%' OR id IN (SELECT account_id FROM messages WHERE from_address = ?1)";
    let accounts: Vec<String> = all(db, sql, [address], |r| r.get(0))?;
    accounts.iter().try_for_each(|account| agents::check(db, actor, Level::Triage, Some(account)))
}

impl Store {
    /// Who has an address, and what they are: as the user says, or else as their
    /// last mail looks.
    pub fn contact(&self, address: &str) -> Result<Option<Contact>> {
        let Some(mut contact) = find(&self.db, address)? else { return Ok(None) };
        if contact.kind.is_none() {
            let last = "SELECT kind FROM threads WHERE address = ? ORDER BY date DESC LIMIT 1";
            contact.kind = one(&self.db, last, [address], |r| r.get(0))?;
        }
        Ok(Some(contact))
    }

    /// People whose name or address has a word starting with `text`: those
    /// the user writes to most first, senders that are machines last. In a
    /// Chinese name any character may begin one.
    pub fn contacts(&self, text: &str, limit: u32) -> Result<Vec<Contact>> {
        let text = text.trim().replace(['%', '_'], "");
        let before = if text.starts_with(stands_alone) { "%" } else { "% " };
        all(
            &self.db,
            "SELECT * FROM people
             WHERE (address LIKE ?1 || '%' OR name LIKE ?1 || '%' OR name LIKE ?2 || ?1 || '%'
                 OR address LIKE '%@' || ?1 || '%')
               AND standing <> 'blocked' AND (kind IS NULL OR kind = 'person')
               AND address NOT IN (SELECT address FROM own)
             ORDER BY sent DESC,
               EXISTS (SELECT 1 FROM threads t WHERE t.address = people.address AND t.kind NOT IN ('person', 'invitation')),
               received DESC, last_at DESC
             LIMIT ?3",
            params![text, before, limit],
            read,
        )
    }

    /// Whose letters somebody may look for who types `text`: those of the people
    /// that `contacts` has, and of a company whose domain begins with it, since
    /// its machines write from many addresses.
    pub fn correspondents(&self, text: &str, limit: u32) -> Result<Vec<Correspondent>> {
        let people = self.contacts(text, limit)?.into_iter();
        let mut found: Vec<_> = people.map(|contact| Correspondent { contact, domain: None }).collect();
        let text = text.trim().to_lowercase().replace(['%', '_'], "");
        if text.len() < 2 {
            return Ok(found);
        }
        let there: Vec<Contact> = all(
            &self.db,
            "SELECT * FROM people WHERE (address LIKE '%@' || ?1 || '%' OR address LIKE '%.' || ?1 || '%')
               AND standing <> 'blocked' AND address NOT IN (SELECT address FROM own)",
            [&text],
            read,
        )?;
        let mut companies: HashMap<&str, Vec<&Contact>> = HashMap::new();
        for one in &there {
            if let Some(domain) = classify::company(&one.address).filter(|domain| domain.starts_with(&text)) {
                companies.entry(domain).or_default().push(one);
            }
        }
        let received = |them: &[&Contact]| them.iter().map(|one| one.received).sum::<u32>();
        let most = companies.into_iter().filter(|(_, them)| them.len() > 1).max_by_key(|(_, them)| received(them));
        if let Some((domain, them)) = most
            && let Some(contact) = them.into_iter().max_by_key(|one| one.received).cloned()
        {
            // Whom the user writes to more than once or twice is meant sooner.
            let at = found.partition_point(|one| one.contact.sent > 2);
            found.insert(at, Correspondent { contact, domain: Some(domain.to_owned()) });
            found.truncate(limit as usize);
        }
        Ok(found)
    }

    /// The senders the user stands like this with, the last one heard from first.
    /// Before them are the domains where everybody is blocked, and nobody who is
    /// there is named as well.
    pub fn senders(&self, standing: Standing) -> Result<Vec<Contact>> {
        let sql = "SELECT * FROM people WHERE standing = ? ORDER BY last_at DESC, address";
        let them: Vec<Contact> = all(&self.db, sql, [standing.as_str()], read)?;
        let (domains, mut others): (Vec<_>, Vec<_>) = them.into_iter().partition(|one| one.address.starts_with('@'));
        others.retain(|one| !domains.iter().any(|all| classify::company(&one.address) == Some(&all.address[1..])));
        Ok([domains, others].concat())
    }

    /// Where somebody writes from, if everybody there can be blocked at once. At
    /// a mail service anybody may have an address, and at the user's own domain
    /// are their colleagues.
    pub fn company(&self, address: &str) -> Result<Option<Company>> {
        let Some(domain) = company(&self.db, address)? else { return Ok(None) };
        let blocked = find(&self.db, &format!("@{domain}"))?.is_some();
        Ok(Some(Company { domain, blocked }))
    }

    /// Whether the user has let an address in, or has mail from it on the desk.
    /// What is spam or waits in the screener says nothing, and the sample,
    /// where no account has a server, is nobody's mail.
    pub fn deals_with(&self, address: &str) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM accounts WHERE server IS NOT NULL)
            AND CASE (SELECT standing FROM people WHERE address = ?1)
              WHEN 'known' THEN 1 WHEN 'priority' THEN 1 WHEN 'blocked' THEN 0
              ELSE EXISTS (SELECT 1 FROM threads WHERE address = ?1 AND place IN ('inbox', 'later', 'done')) END";
        Ok(self.db.prepare_cached(sql)?.query_row([address], |r| r.get(0))?)
    }

    /// The account and the address of the user's that somebody knows them by:
    /// what the user last wrote to them from, or else what they wrote to.
    pub fn known_to(&self, address: &str) -> Result<Option<(String, String)>> {
        let address = address.trim().to_lowercase();
        let written_from = "SELECT m.from_address FROM threads t CROSS JOIN messages m ON m.thread_id = t.id
            WHERE EXISTS (SELECT 1 FROM people WHERE address = ?1 AND sent > 0) AND t.sent_at IS NOT NULL
              AND m.outgoing AND instr(m.recipients, '\"address\":\"' || ?1 || '\"')
              AND m.from_address IN (SELECT address FROM own)
            ORDER BY t.sent_at DESC, m.date DESC LIMIT 1";
        if let Some(from) = one(&self.db, written_from, [&address], |r| r.get::<_, String>(0))? {
            // Its account may be another one than that it was sent through.
            return Ok(Some((self.account(&from)?.id, from)));
        }
        let wrote = "SELECT m.id FROM threads t JOIN messages m ON m.thread_id = t.id
            WHERE t.address = ?1 AND m.from_address = ?1 AND NOT m.outgoing ORDER BY m.date DESC LIMIT 1";
        let Some(id) = one(&self.db, wrote, [&address], |r| r.get::<_, String>(0))? else { return Ok(None) };
        let message = self.message(&id)?;
        Ok(Some((message.account_id.clone(), self.met_at(&message)?)))
    }

    /// Writes down that a mailing list was asked to stop.
    pub fn unsubscribed(&mut self, actor: &Actor, message: &Message, reason: Option<&str>) -> Result<()> {
        Batch::new(&By::now(actor), reason).log_message(&self.db, Verb::Unsubscribe, message)
    }
}

/// Lets somebody in, or with `@example.com` all who are blocked at a domain.
/// Whoever writes from there first later is a stranger like any other.
pub(super) fn welcome(db: &Connection, by: &By, address: &str) -> Result<Outcome> {
    let them = match address.trim().strip_prefix('@') {
        Some(domain) => {
            let mut them = everybody(db, by, domain)?;
            if them[0].standing != Standing::Blocked {
                return Err(Error::Refused(format!("{domain} is not blocked")));
            }
            them.retain(|one| one.standing == Standing::Blocked);
            them
        }
        None => vec![judged(db, by, address)?],
    };
    // Whoever comes first was let in already.
    let standing = if them[0].standing == Standing::Priority { Standing::Priority } else { Standing::Known };
    judge(db, by, &them, Verb::Welcome, standing, Place::Inbox, &[Place::Screener])
}

/// Turns somebody away, or with `@example.com` everybody at a domain: all who
/// have written from there, and whoever does so first from now on.
pub(super) fn block(db: &Connection, by: &By, address: &str) -> Result<Outcome> {
    let them = match address.trim().strip_prefix('@') {
        Some(domain) => everybody(db, by, domain)?,
        None => vec![judged(db, by, address)?],
    };
    judge(db, by, &them, Verb::Block, Standing::Blocked, Place::Spam, &[Place::Screener, Place::Inbox, Place::Later])
}

pub(super) fn prioritize(db: &Connection, by: &By, address: &str) -> Result<Outcome> {
    let person = judged(db, by, address)?;
    judge(db, by, &[person], Verb::Prioritize, Standing::Priority, Place::Inbox, &[Place::Screener])
}

pub(super) fn deprioritize(db: &Connection, by: &By, address: &str) -> Result<Outcome> {
    let person = judged(db, by, address)?;
    if person.standing != Standing::Priority {
        return Err(Error::Refused(format!("{} is no priority sender", person.address)));
    }
    judge(db, by, &[person], Verb::Deprioritize, Standing::Known, Place::Inbox, &[])
}

/// Whoever is a stranger is let in as a letter of theirs is taken out of Spam or
/// Trash, and out of Spam also whoever was turned away.
pub(super) fn pardon(db: &Connection, batch: &Batch, thread_id: &str) -> Result<()> {
    let of = "SELECT address, place FROM threads WHERE id = ? AND place IN ('spam', 'trash')";
    let row = |r: &Row| Ok((r.get::<_, String>(0)?, r.get::<_, Place>(1)?));
    let Some((address, place)) = one(db, of, [thread_id], row)? else { return Ok(()) };
    let Some(person) = sender(db, &address)? else { return Ok(()) };
    let turned_away = person.standing == Standing::Blocked && place == Place::Spam;
    if person.standing != Standing::New && !turned_away {
        return Ok(());
    }
    let standing = Standing::Known;
    set(db, &person.address, standing, person.kind)?;
    batch.log_person(db, Verb::Welcome, &person, &Contact { standing, ..person.clone() })?;
    take_along(db, batch, Verb::Welcome, &person.address, Place::Inbox, &[Place::Screener])
}

fn judge(
    db: &Connection,
    by: &By,
    them: &[Contact],
    verb: Verb,
    standing: Standing,
    to: Place,
    from: &[Place],
) -> Result<Outcome> {
    let batch = Batch::new(by, None);
    // All of them before any letter: what two of them wrote in goes along too.
    for person in them {
        set(db, &person.address, standing, person.kind)?;
        batch.log_person(db, verb, person, &Contact { standing, ..person.clone() })?;
        if (person.standing == Standing::Priority) != (standing == Standing::Priority) {
            threads::rank(db, &person.address)?;
        }
    }
    for person in them {
        take_along(db, &batch, verb, &person.address, to, from)?;
    }
    Ok(batch.outcome())
}

/// Moves what a sender wrote out of these places, with what was decided on them.
fn take_along(db: &Connection, batch: &Batch, verb: Verb, address: &str, to: Place, from: &[Place]) -> Result<()> {
    let ids: Vec<(String, Place)> =
        all(db, "SELECT id, place FROM threads WHERE address = ?", [address], |r| Ok((r.get(0)?, r.get(1)?)))?;
    for (id, place) in ids {
        if from.contains(&place) && (to != Place::Spam || is_unwanted(db, &id)?) {
            threads::change(db, batch, verb, &id, |state| {
                (state.place, state.later_until) = (to, None);
                if to == Place::Spam {
                    state.unread.clear();
                }
            })?;
        }
    }
    Ok(())
}

pub(super) fn sort(db: &Connection, by: &By, address: &str, kind: Kind) -> Result<Outcome> {
    let person = judged(db, by, address)?;
    let batch = Batch::new(by, None);
    // Whoever writes in person, as the user says, is no stranger to them.
    let known = kind == Kind::Person && person.standing == Standing::New;
    let standing = if known { Standing::Known } else { person.standing };
    set(db, &person.address, standing, Some(kind))?;
    batch.log_person(db, Verb::Sort, &person, &Contact { standing, kind: Some(kind), ..person.clone() })?;
    threads::refresh_from(db, &person.address)?;
    if known {
        take_along(db, &batch, Verb::Sort, &person.address, Place::Inbox, &[Place::Screener])?;
    }
    Ok(batch.outcome())
}

/// The sender somebody has something to say about, if they may.
fn judged(db: &Connection, by: &By, address: &str) -> Result<Contact> {
    let address = address.trim().to_lowercase();
    if address.starts_with('@') {
        return Err(Error::Refused("this can only be said of one address, not of a whole domain".into()));
    }
    check(db, &by.actor, &address)?;
    sender(db, &address)?.ok_or(Error::NotFound(address))
}

/// What stands for everybody at a domain, and then all who have written from
/// there, if somebody may say what becomes of their mail.
fn everybody(db: &Connection, by: &By, domain: &str) -> Result<Vec<Contact>> {
    let domain = domain.to_lowercase();
    let all_there = format!("@{domain}");
    check(db, &by.actor, &all_there)?;
    let mut there: Vec<String> =
        all(db, "SELECT address FROM people UNION SELECT address FROM threads", [], |r| r.get(0))?;
    there.retain(|one| !one.starts_with('@') && classify::company(one) == Some(&domain));
    let blocked = find(db, &all_there)?;
    match company(db, &all_there)? {
        // Whoever got an address there since can still let them in.
        _ if blocked.is_some() => {}
        Some(whole) if whole != domain => {
            return Err(Error::Refused(format!("this can only be said of all of @{whole}")));
        }
        None => {
            let theirs = classify::company(&all_there).is_some();
            let why = if theirs { "the user has an address there" } else { "anybody can have an address there" };
            return Err(Error::Refused(format!("{domain} cannot be blocked as a whole: {why}. Name one sender")));
        }
        _ if there.is_empty() => return Err(Error::NotFound(all_there)),
        _ => {}
    }
    let nothing =
        |address| Contact { address, name: String::new(), received: 0, sent: 0, standing: Standing::New, kind: None };
    let mut them = vec![blocked.unwrap_or_else(|| nothing(all_there))];
    for address in &there {
        them.extend(sender(db, address)?);
    }
    Ok(them)
}

fn company(db: &Connection, address: &str) -> Result<Option<String>> {
    let own: Vec<String> = all(db, "SELECT address FROM own", [], |r| r.get(0))?;
    let company = classify::company(address);
    Ok(company.filter(|_| own.iter().all(|own| classify::company(own) != company)).map(str::to_owned))
}

/// Whoever has written from an address, but for the user, in whose name anybody
/// can write. Letters that were found in Spam or Trash make nobody heard of,
/// until there is something to say about them.
fn sender(db: &Connection, address: &str) -> Result<Option<Contact>> {
    if is_user(db, address)? {
        return Ok(None);
    }
    let newest = "SELECT m.from_name, m.date FROM threads t JOIN messages m ON m.thread_id = t.id
        WHERE t.address = ?1 AND m.from_address = ?1 ORDER BY m.date DESC LIMIT 1";
    if find(db, address)?.is_none()
        && let Some((name, date)) = one(db, newest, [address], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))?
    {
        heard_from(db, &Person::new(name, address), date, false)?;
    }
    find(db, address)
}
