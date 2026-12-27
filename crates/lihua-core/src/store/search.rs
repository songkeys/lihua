//! Search over everything on this machine: words, and Gmail's operators for
//! the rest (`from:mei is:unread has:attachment newer_than:7d`).

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use rusqlite::{Connection, params, params_from_iter, types::Value};

use super::{
    Actor, Store, all, json, one,
    passage::{self, Sought},
    threads,
};
use crate::{Error, Found, Level, Person, Result, Thread};

/// Puts Chinese, Japanese and Korean characters each on their own, since
/// nothing marks where their words end. A query is spaced the same way and
/// its characters looked for next to each other.
fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 5 / 4);
    for c in text.chars() {
        if passage::stands_alone(c) {
            out.push(' ');
            out.push(c);
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// Has the message in `row` found by what is here of it now: who it is from and
/// to, its subject, its words and the names of its files.
pub(super) fn index(db: &Connection, row: i64) -> Result<()> {
    let (subject, who, body) = db
        .prepare_cached(
            "SELECT m.subject, m.from_name, m.from_address, m.recipients, ifnull(b.text, '') AS text,
               (SELECT ifnull(group_concat(name, ' '), '') FROM attachments WHERE message_id = m.id AND NOT inline) AS files
             FROM messages m LEFT JOIN bodies b ON b.row = m.row WHERE m.row = ?",
        )?
        .query_row([row], |r| {
            let from = Person::new(r.get::<_, String>("from_name")?, r.get::<_, String>("from_address")?);
            let recipients: threads::Recipients = json(r, "recipients")?;
            let people = std::iter::once(&from).chain(&recipients.to).chain(&recipients.cc);
            let who: Vec<_> = people.map(ToString::to_string).collect();
            let body = format!("{} {}", r.get::<_, String>("text")?, r.get::<_, String>("files")?);
            Ok((r.get::<_, String>("subject")?, who.join(" "), body))
        })?;
    db.prepare_cached("DELETE FROM search WHERE rowid = ?")?.execute([row])?;
    db.prepare_cached("INSERT INTO search (rowid, subject, who, body) VALUES (?1, ?2, ?3, ?4)")?.execute(params![
        row,
        spaced(&subject),
        spaced(&who),
        spaced(&body)
    ])?;
    Ok(())
}

/// What a conversation, or a message in it, has to be.
#[derive(Default)]
struct Conditions {
    sql: Vec<String>,
    values: Vec<Value>,
}

impl Conditions {
    fn require(&mut self, not: &str, condition: &str, values: impl IntoIterator<Item = Value>) {
        self.sql.push(format!("{not}({condition})"));
        self.values.extend(values);
    }
}

#[derive(Default)]
struct Query {
    /// What has to be in a message, and what may not, as FTS5 reads it.
    with: Vec<String>,
    without: Vec<String>,
    /// The first of these again, to be shown where they stand.
    sought: Vec<Sought>,
    thread: Conditions,
    message: Conditions,
    place_given: bool,
}

impl Query {
    /// `zone` says when a day begins.
    fn parse(text: &str, zone: &TimeZone) -> Result<Query> {
        let mut query = Query::default();
        for term in terms(text) {
            let (not, term) = match term.strip_prefix('-') {
                Some(rest) if !rest.is_empty() => ("NOT ", rest),
                _ => ("", &*term),
            };
            match term.split_once(':') {
                Some((operator, value))
                    if !value.is_empty() && query.operator(not, &operator.to_lowercase(), value, zone)? => {}
                _ => query.word(not, "", term),
            }
        }
        Ok(query)
    }

    /// A word matches words that start with it; a phrase or a single letter
    /// matches as it is.
    fn word(&mut self, not: &str, column: &str, text: &str) {
        let phrase = spaced(&text.replace('"', " "));
        if phrase.trim().is_empty() {
            return;
        }
        let begins = text.len() > 1
            && !text.contains(char::is_whitespace)
            && text.ends_with(|c: char| c.is_ascii_alphanumeric());
        let term = format!("{column}\"{}\"{}", phrase.trim(), if begins { "*" } else { "" });
        if not.is_empty() {
            self.with.push(term);
            self.sought.push(Sought::new(text, begins));
        } else {
            self.without.push(term);
        }
    }

    /// Whether `operator` is one; anything else is text with a colon in it.
    fn operator(&mut self, not: &str, operator: &str, value: &str, zone: &TimeZone) -> Result<bool> {
        let like = |text: &str| Value::Text(format!("%{}%", text.to_lowercase().replace(['%', '_'], "")));
        match (operator, &*value.to_lowercase()) {
            ("from", "me") => self.message.require(not, "m.outgoing", []),
            ("from", who) => {
                self.message.require(not, "lower(m.from_name || ' ' || m.from_address) LIKE ?", [like(who)])
            }
            ("to" | "cc", "me") => self.message.require(
                not,
                "EXISTS (SELECT 1 FROM own WHERE lower(m.recipients) LIKE '%' || own.address || '%')",
                [],
            ),
            ("to" | "cc", who) => self.message.require(not, "lower(m.recipients) LIKE ?", [like(who)]),
            ("subject", _) => self.word(not, "subject : ", value),
            ("account", name) => {
                self.thread.require(
                    not,
                    "t.account_id IN (SELECT id FROM accounts WHERE email = ?1 OR lower(label) = ?1 OR id = ?1)"
                        .replace("?1", "?")
                        .as_str(),
                    [Value::Text(name.into()), Value::Text(name.into()), Value::Text(name.into())],
                );
            }
            ("folder" | "label", name) => {
                let name = [Value::Text(value.into()), Value::Text(name.into())];
                let is_in = "EXISTS (SELECT 1 FROM json_each(t.folders) WHERE value = ? OR lower(value) = ?)";
                self.thread.require(not, is_in, name);
            }
            ("has", "attachment" | "attachments" | "file") => self.thread.require(not, "t.has_attachments", []),
            ("has", "note") => self.thread.require(not, "t.note IS NOT NULL", []),
            ("has", "code") => self.message.require(not, "m.code IS NOT NULL", []),
            ("is", "unread") => self.thread.require(not, "t.unread", []),
            ("is", "read") => self.thread.require(not, "NOT t.unread", []),
            ("is", "pinned" | "starred") => self.thread.require(not, "t.pinned", []),
            ("is", "muted") => self.thread.require(not, "t.muted", []),
            ("is", "unanswered") => self.thread.require(not, "t.sent_at IS NULL OR t.sent_at < t.date", []),
            ("is", kind @ ("person" | "code" | "notice" | "newsletter" | "returned" | "invitation")) => {
                self.thread.require(not, "t.kind = ?", [Value::Text(kind.into())]);
            }
            ("in" | "is", "inbox" | "later" | "done" | "screener" | "spam" | "trash") => {
                self.place_given = true;
                self.thread.require(not, "t.place = ?", [Value::Text(value.to_lowercase())]);
            }
            ("in", "sent") => self.message.require(not, "m.outgoing", []),
            ("in", "anywhere" | "all") => self.place_given = true,
            ("before" | "until", day) => {
                self.message.require(not, "m.date < ?", [Value::Integer(start_of(day, zone)?)])
            }
            ("after" | "since", day) => {
                self.message.require(not, "m.date >= ?", [Value::Integer(start_of(day, zone)?)])
            }
            ("older_than", span) => self.message.require(not, "m.date < ?", [Value::Integer(ago(span)?)]),
            ("newer_than", span) => self.message.require(not, "m.date >= ?", [Value::Integer(ago(span)?)]),
            ("in" | "is" | "has", other) => {
                return Err(Error::Refused(format!("cannot search for {operator}:{other}")));
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// Splits at spaces, keeping `"quoted text"` and `from:"Mei Lin"` whole.
fn terms(text: &str) -> Vec<String> {
    let mut terms = vec![String::new()];
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' | '“' | '”' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => terms.push(String::new()),
            c => terms.last_mut().expect("never empty").push(c),
        }
    }
    terms.retain(|t| !t.is_empty());
    terms
}

fn start_of(day: &str, zone: &TimeZone) -> Result<i64> {
    let date: Date =
        day.replace('/', "-").parse().map_err(|_| Error::Refused(format!("{day:?} is no date; write 2026-03-04")))?;
    date.to_zoned_datetime(zone.clone())
        .map(|at| at.timestamp().as_millisecond())
        .map_err(|e| Error::Refused(e.to_string()))
}

fn ago(span: &str) -> Result<i64> {
    let refuse = || Error::Refused(format!("{span:?} is no length of time; write 7d, 2w, 6m or 1y"));
    let (number, unit) = span.split_at_checked(span.len().saturating_sub(1)).ok_or_else(refuse)?;
    let number: i64 = number.parse().map_err(|_| refuse())?;
    let days = number
        * match unit {
            "h" => 0,
            "d" => 1,
            "w" => 7,
            "m" => 30,
            "y" => 365,
            _ => return Err(refuse()),
        };
    let hours = if unit == "h" { number } else { days * 24 };
    Ok(Timestamp::now().checked_sub(hours.hours()).map_err(|_| refuse())?.as_millisecond())
}

/// With more messages than this to look at, going through the conversations from
/// the newest finds enough of them sooner than looking at every message would.
const MANY: usize = 2_000;

impl Store {
    /// Conversations with a message that matches, newest first. Spam and
    /// trash are left out unless asked for with `in:`.
    pub fn search(&self, actor: &Actor, text: &str, account_id: Option<&str>, limit: u32) -> Result<Vec<Thread>> {
        self.check(actor, Level::Read, account_id)?;
        self.find(actor, text, account_id, limit, MANY)
    }

    fn find(
        &self,
        actor: &Actor,
        text: &str,
        account_id: Option<&str>,
        limit: u32,
        many: usize,
    ) -> Result<Vec<Thread>> {
        let zone = self.zone()?;
        let Query { with, without, sought, mut thread, mut message, place_given } = Query::parse(text, &zone)?;
        if [&with, &without, &thread.sql, &message.sql].iter().all(|asked| asked.is_empty()) {
            return Ok(vec![]);
        }
        if !place_given {
            thread.require("", "t.place NOT IN ('spam', 'trash')", []);
        }
        if let Some(id) = account_id {
            thread.require("", "t.account_id = ?", [Value::Text(id.into())]);
        }
        if actor.agent().is_some() {
            thread.require("", threads::OPEN_TO_AGENTS, []);
        }
        // FTS5 has no query of only negatives.
        if !without.is_empty() {
            let words = Value::Text(without.join(" OR "));
            message.require("NOT ", "m.row IN (SELECT rowid FROM search WHERE search MATCH ?)", [words]);
        }
        let mut few = false;
        if !with.is_empty() {
            // Written down, since they are needed more than once.
            self.db.execute_batch(
                "CREATE TEMP TABLE IF NOT EXISTS matching (row INTEGER PRIMARY KEY); DELETE FROM matching",
            )?;
            let matching = "INSERT INTO matching SELECT rowid FROM search WHERE search MATCH ?";
            few = self.db.execute(matching, [with.join(" AND ")])? <= many;
            message.require("", "m.row IN matching", []);
        }
        // The newest of its messages that match is the one to look at.
        let mut found_in = "NULL".to_owned();
        let mut values = vec![];
        if !message.sql.is_empty() {
            let matches = message.sql.join(" AND ");
            let has_one = if few {
                format!("t.id IN (SELECT m.thread_id FROM messages m WHERE {matches})")
            } else {
                format!("EXISTS (SELECT 1 FROM messages m WHERE m.thread_id = t.id AND {matches})")
            };
            found_in = format!(
                "(SELECT m.id FROM messages m WHERE m.thread_id = t.id AND {matches} ORDER BY m.date DESC LIMIT 1)"
            );
            values.clone_from(&message.values);
            thread.require("", &has_one, message.values);
        }
        values.append(&mut thread.values);
        values.push(Value::Integer(limit.into()));
        let threads = all(
            &self.db,
            &format!(
                "SELECT t.*, {found_in} AS found_in
                 FROM (SELECT {} FROM threads t WHERE {} ORDER BY t.date DESC LIMIT ?) t ORDER BY t.date DESC",
                threads::COLUMNS,
                thread.sql.join(" AND ")
            ),
            params_from_iter(values),
            |r| Ok((threads::read(r, &zone)?, r.get::<_, Option<String>>("found_in")?)),
        )?;
        let shown = threads.into_iter().map(|(thread, message)| {
            let found = message.map(|id| self.found(&thread, id, &sought)).transpose()?;
            Ok(Thread { found, ..thread })
        });
        shown.collect()
    }

    /// Where in a conversation it is that was looked for.
    fn found(&self, thread: &Thread, message_id: String, sought: &[Sought]) -> Result<Found> {
        let sql = "SELECT ifnull(b.text, ''),
              (SELECT ifnull(group_concat(name, ', '), '') FROM attachments WHERE message_id = m.id AND NOT inline)
            FROM messages m LEFT JOIN bodies b ON b.row = m.row WHERE m.id = ?";
        let (text, files): (String, String) =
            one(&self.db, sql, [&message_id], |r| Ok((r.get(0)?, r.get(1)?)))?.unwrap_or_default();
        let in_text = passage::passage(&text, sought);
        Ok(Found {
            message_id,
            subject: passage::marked(&thread.subject, sought),
            text: if in_text.is_empty() { passage::passage(&files, sought) } else { in_text },
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn terms_keep_quotes_together() {
        assert_eq!(terms("from:\"Mei Lin\" \"see you\"  -draft"), ["from:Mei Lin", "see you", "-draft"]);
        assert_eq!(spaced("明天 at 3").split_whitespace().collect::<Vec<_>>(), ["明", "天", "at", "3"]);
    }

    #[test]
    fn many_matches_are_found_as_few_are() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        crate::sample::fill(&mut store, false, None).unwrap();
        for text in
            ["the", "th -friday", "-the", "is:unread", "has:file the", "in:sent the", "newer_than:7d in:anywhere a"]
        {
            // Threads of the same moment come in any order.
            let found = |many| {
                let threads = store.find(&Actor::User, text, None, 1000, many).unwrap();
                assert!(threads.is_sorted_by_key(|t| -t.date), "{text}");
                threads.into_iter().map(|t| (t.date, t.subject)).collect::<BTreeSet<_>>()
            };
            assert_eq!(found(0), found(MANY), "{text}");
            assert!(!found(0).is_empty(), "{text}");
        }
    }

    #[test]
    fn unknown_operators_are_text_and_wrong_values_are_errors() {
        let parse = |text| Query::parse(text, &TimeZone::UTC);
        assert_eq!(parse("re: http://a.example").unwrap().with, ["\"re:\"", "\"http://a.example\"*"]);
        assert!(parse("is:sunny").is_err());
        assert!(parse("before:someday").is_err());
    }
}
