//! Search over everything on this machine: words, and Gmail's operators for
//! the rest (`from:mei is:unread has:attachment newer_than:7d`).

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use rusqlite::{Connection, params, params_from_iter, types::Value};

use super::{Actor, Store, all, json, threads};
use crate::{Error, Level, Person, Result, Thread};

/// Puts Chinese, Japanese and Korean characters each on their own, since
/// nothing marks where their words end. A query is spaced the same way and
/// its characters looked for next to each other.
fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 5 / 4);
    for c in text.chars() {
        if matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
        {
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

#[derive(Default)]
struct Query {
    words: Vec<String>,
    conditions: Vec<String>,
    values: Vec<Value>,
    place_given: bool,
}

impl Query {
    fn parse(text: &str) -> Result<Query> {
        let mut query = Query::default();
        for term in terms(text) {
            let (not, term) = match term.strip_prefix('-') {
                Some(rest) if !rest.is_empty() => ("NOT ", rest),
                _ => ("", &*term),
            };
            match term.split_once(':') {
                Some((operator, value))
                    if !value.is_empty() && query.operator(not, &operator.to_lowercase(), value)? => {}
                _ => query.word(not, "", term),
            }
        }
        Ok(query)
    }

    /// A word matches words that start with it; a phrase matches as it is.
    fn word(&mut self, not: &str, column: &str, text: &str) {
        let phrase = spaced(&text.replace('"', " "));
        if phrase.trim().is_empty() {
            return;
        }
        let star = if text.contains(char::is_whitespace) || !text.ends_with(|c: char| c.is_ascii_alphanumeric()) {
            ""
        } else {
            "*"
        };
        self.words.push(format!("{not}{column}\"{}\"{star}", phrase.trim()));
    }

    fn require(&mut self, not: &str, condition: &str, values: impl IntoIterator<Item = Value>) {
        self.conditions.push(format!("{not}({condition})"));
        self.values.extend(values);
    }

    /// Whether `operator` is one; anything else is text with a colon in it.
    fn operator(&mut self, not: &str, operator: &str, value: &str) -> Result<bool> {
        let like = |text: &str| Value::Text(format!("%{}%", text.to_lowercase().replace(['%', '_'], "")));
        match (operator, &*value.to_lowercase()) {
            ("from", "me") => self.require(not, "m.outgoing", []),
            ("from", who) => self.require(not, "lower(m.from_name || ' ' || m.from_address) LIKE ?", [like(who)]),
            ("to" | "cc", "me") => self.require(
                not,
                "EXISTS (SELECT 1 FROM own WHERE lower(m.recipients) LIKE '%' || own.address || '%')",
                [],
            ),
            ("to" | "cc", who) => self.require(not, "lower(m.recipients) LIKE ?", [like(who)]),
            ("subject", _) => self.word(not, "subject : ", value),
            ("account", name) => {
                self.require(
                    not,
                    "t.account_id IN (SELECT id FROM accounts WHERE email = ?1 OR lower(label) = ?1 OR id = ?1)"
                        .replace("?1", "?")
                        .as_str(),
                    [Value::Text(name.into()), Value::Text(name.into()), Value::Text(name.into())],
                );
            }
            ("has", "attachment" | "attachments" | "file") => self.require(not, "t.has_attachments", []),
            ("has", "note") => self.require(not, "t.note IS NOT NULL", []),
            ("has", "code") => self.require(not, "m.code IS NOT NULL", []),
            ("is", "unread") => self.require(not, "t.unread", []),
            ("is", "read") => self.require(not, "NOT t.unread", []),
            ("is", "pinned" | "starred") => self.require(not, "t.pinned", []),
            ("is", "muted") => self.require(not, "t.muted", []),
            ("is", "unanswered") => self.require(not, "t.sent_at IS NULL OR t.sent_at < t.date", []),
            ("is", kind @ ("person" | "code" | "notice" | "newsletter")) => {
                self.require(not, "t.kind = ?", [Value::Text(kind.into())]);
            }
            ("in" | "is", "inbox" | "later" | "done" | "screener" | "spam" | "trash") => {
                self.place_given = true;
                self.require(not, "t.place = ?", [Value::Text(value.to_lowercase())]);
            }
            ("in", "sent") => self.require(not, "m.outgoing", []),
            ("in", "anywhere" | "all") => self.place_given = true,
            ("before" | "until", day) => self.require(not, "m.date < ?", [Value::Integer(start_of(day)?)]),
            ("after" | "since", day) => self.require(not, "m.date >= ?", [Value::Integer(start_of(day)?)]),
            ("older_than", span) => self.require(not, "m.date < ?", [Value::Integer(ago(span)?)]),
            ("newer_than", span) => self.require(not, "m.date >= ?", [Value::Integer(ago(span)?)]),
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

fn start_of(day: &str) -> Result<i64> {
    let date: Date =
        day.replace('/', "-").parse().map_err(|_| Error::Refused(format!("{day:?} is no date; write 2026-03-04")))?;
    date.to_zoned_datetime(TimeZone::system())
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

impl Store {
    /// Conversations with a message that matches, newest first. Spam and
    /// trash are left out unless asked for with `in:`.
    pub fn search(&self, actor: &Actor, text: &str, account_id: Option<&str>, limit: u32) -> Result<Vec<Thread>> {
        self.check(actor, Level::Read, account_id)?;
        let mut query = Query::parse(text)?;
        if query.words.is_empty() && query.conditions.is_empty() {
            return Ok(vec![]);
        }
        if !query.place_given {
            query.require("", "t.place NOT IN ('spam', 'trash')", []);
        }
        if let Some(id) = account_id {
            query.require("", "t.account_id = ?", [Value::Text(id.into())]);
        }
        if actor.agent().is_some() {
            query.require("", threads::OPEN_TO_AGENTS, []);
        }
        // FTS5 has no query of only negatives.
        let (without, with): (Vec<_>, Vec<_>) = query.words.into_iter().partition(|w| w.starts_with("NOT "));
        for (words, not) in [(with.join(" AND "), ""), (without.join(" OR ").replace("NOT ", ""), "NOT ")] {
            if !words.is_empty() {
                query.conditions.push(format!("m.row {not}IN (SELECT rowid FROM search WHERE search MATCH ?)"));
                query.values.push(Value::Text(words));
            }
        }
        query.values.push(Value::Integer(limit.into()));
        all(
            &self.db,
            &format!(
                "SELECT {} FROM threads t WHERE t.id IN
                   (SELECT m.thread_id FROM messages m JOIN threads t ON t.id = m.thread_id WHERE {})
                 ORDER BY t.date DESC LIMIT ?",
                threads::COLUMNS,
                query.conditions.join(" AND ")
            ),
            params_from_iter(query.values),
            threads::read,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_keep_quotes_together() {
        assert_eq!(terms("from:\"Mei Lin\" \"see you\"  -draft"), ["from:Mei Lin", "see you", "-draft"]);
        assert_eq!(spaced("明天 at 3").split_whitespace().collect::<Vec<_>>(), ["明", "天", "at", "3"]);
    }

    #[test]
    fn unknown_operators_are_text_and_wrong_values_are_errors() {
        assert_eq!(Query::parse("re: http://a.example").unwrap().words, ["\"re:\"", "\"http://a.example\"*"]);
        assert!(Query::parse("is:sunny").is_err());
        assert!(Query::parse("before:someday").is_err());
    }
}
