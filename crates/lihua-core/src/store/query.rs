//! What somebody searches for: words, and Gmail's operators for the rest
//! (`from:mei is:unread has:pdf newer_than:7d`).

use std::slice;

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use rusqlite::types::Value;

use super::{
    ThreadRef,
    index::{spaced, stands_alone, written},
    passage::Sought,
};
use crate::{Error, Result, now};

/// The columns of the index: where a letter says what it is about, and who is
/// on it.
const HEAD: &str = "{subject sender files} : ";
const SENDER: &str = "sender : ";
const RECIPIENTS: &str = "recipients : ";
const PEOPLE: &str = "{sender recipients} : ";
const WHO: [&str; 3] = [SENDER, RECIPIENTS, PEOPLE];

/// Whatever else stands before a colon is text.
const OPERATORS: [&str; 20] = [
    "from",
    "to",
    "cc",
    "with",
    "subject",
    "filename",
    "file",
    "account",
    "folder",
    "label",
    "has",
    "is",
    "in",
    "on",
    "before",
    "until",
    "after",
    "since",
    "older_than",
    "newer_than",
];

/// How many words may stand between those that belong together.
const NEAR: usize = 15;

/// A name this long is looked for inside of domains. Shorter ones are in too many:
/// ups is in groups.example.
const NAME: usize = 4;

/// What a mail service looks for in letters.
#[derive(Clone, Debug, PartialEq)]
pub enum Says {
    /// These words, one after the other. The last may be the beginning of a longer
    /// one if it `begins`.
    This {
        words: String,
        begins: bool,
    },
    All(Vec<Says>),
    Any(Vec<Says>),
}

/// Words that have to stand together in a letter.
#[derive(Clone, Debug, PartialEq)]
struct Term {
    text: String,
    /// The columns they have to be in, as FTS5 reads them, or nothing for any.
    columns: &'static str,
    /// Whether the last may go on: a word is looked for while it is being typed.
    begins: bool,
    /// The ways to take it for several words, for nobody puts spaces between
    /// Chinese ones: 新加坡机票 is 新加坡 and 机票, but it may be 新加 and 坡机票
    /// too, since only the letters tell which of them are words.
    ways: Vec<Vec<String>>,
}

impl Term {
    /// A word matches words that start with it; a phrase or a single letter
    /// matches as it is.
    fn new(columns: &'static str, text: &str) -> Option<Term> {
        let text = text.replace('"', " ").trim().to_owned();
        let begins = text.chars().nth(1).is_some()
            && !text.contains(char::is_whitespace)
            && text.ends_with(|c: char| c.is_alphanumeric() && !stands_alone(c));
        let ways = ways(&text);
        text.contains(char::is_alphanumeric).then_some(Term { text, columns, begins, ways })
    }

    fn is_anywhere(&self) -> bool {
        self.columns.is_empty()
    }

    /// Whether it may be what somebody is called.
    fn is_name(&self) -> bool {
        (self.is_anywhere() || WHO.contains(&self.columns)) && self.text.chars().count() >= NAME
    }

    /// As FTS5 reads it.
    fn matched(&self) -> String {
        format!("{}{}", self.columns, self.words())
    }

    fn words(&self) -> String {
        self.read(|words| format!("NEAR({}, {NEAR})", words.join(" ")))
    }

    /// The same with its words anywhere in a letter.
    fn apart(&self) -> String {
        format!("{}{}", self.columns, self.read(|words| format!("({})", words.join(" AND "))))
    }

    fn read(&self, together: impl Fn(Vec<String>) -> String) -> String {
        let last = if self.begins { "*" } else { "" };
        if self.ways.is_empty() {
            return phrase(&self.text) + last;
        }
        let way = |words: &Vec<String>| {
            let mut words: Vec<_> = words.iter().map(|word| phrase(word)).collect();
            words.last_mut().expect("there are several").push_str(last);
            together(words)
        };
        format!("({})", self.ways.iter().map(way).collect::<Vec<_>>().join(" OR "))
    }

    /// The same for a mail service, which knows words only as they were written.
    fn says(&self) -> Says {
        let one = |words: &str, begins| {
            Says::Any(written(words).into_iter().map(|words| Says::This { words, begins }).collect())
        };
        if self.ways.is_empty() {
            return one(&self.text, self.begins);
        }
        let way = |words: &Vec<String>| {
            let last = words.len() - 1;
            Says::All(words.iter().enumerate().map(|(i, word)| one(word, self.begins && i == last)).collect())
        };
        Says::Any(self.ways.iter().map(way).collect())
    }

    /// What of it is to be shown. Of Chinese words each two characters are, since
    /// nobody knows where one ends.
    fn sought(&self) -> Vec<Sought> {
        if self.ways.is_empty() {
            return vec![Sought::new(&self.text, self.begins)];
        }
        let runs = runs(&self.text);
        let last = runs.len() - 1;
        let shown = runs.iter().enumerate().flat_map(|(i, run)| match run[0] {
            c if stands_alone(c) => run.windows(2).map(|two| Sought::new(&String::from_iter(two), false)).collect(),
            _ => vec![Sought::new(&String::from_iter(run), self.begins && i == last)],
        });
        shown.collect()
    }
}

fn phrase(text: &str) -> String {
    format!("\"{}\"", spaced(text).trim())
}

/// Nothing for what is one word, for a phrase, and for a whole sentence.
fn ways(text: &str) -> Vec<Vec<String>> {
    let runs = runs(text);
    let is_some = |run: &Vec<char>| run.len() > 1 && run.iter().all(|c| c.is_alphanumeric());
    if text.chars().count() > 12 || !runs.iter().all(is_some) {
        return vec![];
    }
    let mut ways = vec![vec![]];
    for run in runs {
        let these = if run.len() > 3 && stands_alone(run[0]) { cuts(&run) } else { vec![vec![run.iter().collect()]] };
        ways = ways.iter().flat_map(|way| these.iter().map(|more| [&way[..], more].concat())).collect();
    }
    ways.retain(|way: &Vec<String>| way.len() > 1);
    ways
}

/// A text cut where characters that stand alone meet others: epic and 收据.
fn runs(text: &str) -> Vec<Vec<char>> {
    let signs: Vec<char> = text.chars().collect();
    signs.chunk_by(|a, b| stands_alone(*a) == stands_alone(*b)).map(Into::into).collect()
}

/// Every way to cut `signs` into pieces of two or three.
fn cuts(signs: &[char]) -> Vec<Vec<String>> {
    if signs.is_empty() {
        return vec![vec![]];
    }
    let piece = |length: usize| {
        let (piece, rest) = signs.split_at_checked(length)?;
        let with = |rest: Vec<String>| std::iter::once(piece.iter().collect()).chain(rest).collect();
        Some(cuts(rest).into_iter().map(with).collect::<Vec<Vec<String>>>())
    };
    [2, 3].into_iter().filter_map(piece).flatten().collect()
}

/// What a conversation, or a message in it, has to be.
#[derive(Clone, Default)]
pub(super) struct Conditions {
    pub sql: Vec<String>,
    pub values: Vec<Value>,
}

impl Conditions {
    pub fn require(&mut self, not: &str, condition: &str, values: impl IntoIterator<Item = Value>) {
        self.sql.push(format!("{not}({condition})"));
        self.values.extend(values);
    }
}

#[derive(Default)]
pub(super) struct Query {
    /// What a message has to say: one of each of these.
    with: Vec<Vec<Term>>,
    /// And what it may not.
    without: Vec<Term>,
    pub thread: Conditions,
    pub message: Conditions,
    pub place_given: bool,
}

impl Query {
    /// `zone` says when a day begins, and `own` which addresses are the user's.
    pub fn parse(text: &str, zone: &TimeZone, own: &[String]) -> Result<Query> {
        let mut query = Query::default();
        let mut or = false;
        for term in terms(text) {
            if term == "OR" && !query.with.is_empty() {
                or = true;
                continue;
            }
            let before = query.with.len();
            query.add(&term, zone, own)?;
            if std::mem::take(&mut or) {
                match query.with.len() - before {
                    1 if before > 0 => {
                        let other = query.with.pop().unwrap_or_default();
                        query.with[before - 1].extend(other);
                    }
                    _ => return Err(Error::Refused(format!("OR can stand before a word, but not before {term}"))),
                }
            }
        }
        Ok(query)
    }

    fn add(&mut self, term: &str, zone: &TimeZone, own: &[String]) -> Result<()> {
        let (not, term) = match term.strip_prefix('-') {
            Some(rest) if !rest.is_empty() => ("NOT ", rest),
            _ => ("", term),
        };
        match term.split_once(':') {
            // Its value is still to come.
            Some((operator, "")) if OPERATORS.contains(&&*operator.to_lowercase()) => {}
            Some((operator, value))
                if !value.is_empty() && self.operator(not, &operator.to_lowercase(), value, zone, own)? => {}
            _ => self.word(not, "", term),
        }
        Ok(())
    }

    fn word(&mut self, not: &str, columns: &'static str, text: &str) {
        let Some(term) = Term::new(columns, text) else { return };
        if not.is_empty() {
            self.with.push(vec![term]);
        } else {
            self.without.push(term);
        }
    }

    /// Whoever wrote it or whom it went to. The user is found by looking at the
    /// letters themselves, since the index leaves them out.
    fn person(&mut self, not: &str, columns: &'static str, who: &str, own: &[String]) {
        let who = who.to_lowercase();
        if !own.iter().any(|address| address.contains(&who)) {
            return self.word(not, columns, &who);
        }
        let like = Value::Text(format!("%{}%", who.replace(['%', '_'], "")));
        let (sender, recipients) = ("lower(m.from_name || ' ' || m.from_address) LIKE ?", "lower(m.recipients) LIKE ?");
        match columns {
            SENDER => self.message.require(not, sender, [like]),
            RECIPIENTS => self.message.require(not, recipients, [like]),
            _ => self.message.require(not, &format!("{sender} OR {recipients}"), [like.clone(), like]),
        }
    }

    /// A file with one of these endings, or of a kind.
    fn file(&mut self, not: &str, kind: &str, endings: &[&str]) {
        let kind = (!kind.is_empty()).then(|| format!("{kind}/%"));
        let ending = endings.iter().map(|ending| format!("%.{ending}"));
        let is: Vec<_> = kind.iter().map(|_| "mime LIKE ?").chain(endings.iter().map(|_| "name LIKE ?")).collect();
        let has = format!("m.id IN (SELECT message_id FROM attachments WHERE NOT inline AND ({}))", is.join(" OR "));
        self.message.require(not, &has, kind.clone().into_iter().chain(ending).map(Value::Text));
    }

    /// Whether `operator` is one; anything else is text with a colon in it.
    fn operator(&mut self, not: &str, operator: &str, value: &str, zone: &TimeZone, own: &[String]) -> Result<bool> {
        match (operator, &*value.to_lowercase()) {
            ("from", "me") => self.message.require(not, "m.outgoing", []),
            ("from", _) => self.person(not, SENDER, value, own),
            ("to" | "cc", "me") => self.message.require(
                not,
                "EXISTS (SELECT 1 FROM own WHERE lower(m.recipients) LIKE '%' || own.address || '%')",
                [],
            ),
            ("to" | "cc", _) => self.person(not, RECIPIENTS, value, own),
            ("with", _) => self.person(not, PEOPLE, value, own),
            ("subject", _) => self.word(not, "subject : ", value),
            ("filename" | "file", _) => self.word(not, "files : ", value),
            ("account", name) => {
                self.thread.require(
                    not,
                    "t.account_id IN (SELECT id FROM accounts WHERE email = ? OR lower(label) = ? OR id = ?)",
                    [Value::Text(name.into()), Value::Text(name.into()), Value::Text(name.into())],
                );
            }
            ("folder" | "label", name) => {
                let name = [Value::Text(value.into()), Value::Text(name.into())];
                let is_in = "EXISTS (SELECT 1 FROM json_each(t.folders) WHERE value = ? OR lower(value) = ?)";
                self.thread.require(not, is_in, name);
            }
            ("has", "attachment" | "attachments" | "file" | "files") => {
                self.thread.require(not, "t.has_attachments", [])
            }
            ("has", "pdf") => self.file(not, "", &["pdf"]),
            ("has", "image" | "images" | "picture" | "photo") => self.file(not, "image", &[]),
            ("has", "video") => self.file(not, "video", &[]),
            ("has", "audio") => self.file(not, "audio", &[]),
            ("has", "document") => self.file(not, "", &["doc", "docx", "odt", "pages", "rtf", "txt", "md"]),
            ("has", "spreadsheet") => self.file(not, "", &["xls", "xlsx", "ods", "numbers", "csv"]),
            ("has", "presentation") => self.file(not, "", &["ppt", "pptx", "odp", "key"]),
            ("has", "note") => self.thread.require(not, "t.note IS NOT NULL", []),
            ("has", "code") => self.message.require(not, "m.code IS NOT NULL", []),
            ("is", "unread") => self.thread.require(not, "t.unread", []),
            ("is", "read") => self.thread.require(not, "NOT t.unread", []),
            ("is", "pinned" | "starred") => self.thread.require(not, "t.pinned", []),
            ("is", "priority") => self.thread.require(not, "t.priority IS NOT NULL", []),
            ("is", "muted") => self.thread.require(not, "t.muted", []),
            ("is", "unanswered") => self.thread.require(not, "t.sent_at IS NULL OR t.sent_at < t.date", []),
            // The conversation that one came back to is what it was.
            ("is", "returned") => self.message.require(not, "m.kind = 'returned'", []),
            ("is", kind @ ("person" | "code" | "notice" | "newsletter" | "invitation")) => {
                self.thread.require(not, "t.kind = ?", [Value::Text(kind.into())]);
            }
            ("in" | "is", place @ ("inbox" | "later" | "done" | "screener" | "spam" | "trash")) => {
                self.place_given = true;
                self.thread.require(not, "t.place = ?", [Value::Text(place.into())]);
            }
            ("in", "sent") => self.message.require(not, "m.outgoing", []),
            ("in", thread) if thread.starts_with("thr_") => {
                self.place_given = true;
                self.thread.require(not, "t.id = ?", [Value::Text(ThreadRef::from(thread).id)]);
            }
            ("in", "anywhere" | "all") => self.place_given = true,
            ("on", day) => {
                let (start, end) = span(day, zone)?;
                self.message.require(not, "m.date >= ? AND m.date < ?", [start, end].map(Value::Integer));
            }
            ("before" | "until", day) => self.message.require(not, "m.date < ?", [Value::Integer(span(day, zone)?.0)]),
            ("after" | "since", day) => self.message.require(not, "m.date >= ?", [Value::Integer(span(day, zone)?.0)]),
            ("older_than", span) => self.message.require(not, "m.date < ?", [Value::Integer(ago(span)?)]),
            ("newer_than", span) => self.message.require(not, "m.date >= ?", [Value::Integer(ago(span)?)]),
            ("in" | "is" | "has", other) => {
                return Err(Error::Refused(format!("cannot search for {operator}:{other}")));
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn is_empty(&self) -> bool {
        self.with.is_empty() && self.without.is_empty() && self.thread.sql.is_empty() && self.message.sql.is_empty()
    }

    /// What a message has to say, as FTS5 reads it.
    pub fn matched(&self) -> Option<String> {
        self.join(Term::matched)
    }

    /// The same with words apart that were written as one, if there are any.
    pub fn apart(&self) -> Option<String> {
        self.with.iter().flatten().any(|term| !term.ways.is_empty()).then(|| self.join(Term::apart)).flatten()
    }

    /// Takes the `domains` of a name, given together with how it is matched by
    /// itself, for other ways to write it, and says whether there are any.
    pub fn widen(&mut self, domains: impl Fn(&str, String) -> Result<Vec<String>>) -> Result<bool> {
        let mut is_wider = false;
        for any in &mut self.with {
            let mut others = vec![];
            for name in any.iter().filter(|term| term.is_name()) {
                let domains = domains(&name.text.to_lowercase(), name.matched())?;
                others.extend(domains.iter().filter_map(|domain| Term::new(name.columns, domain)));
            }
            is_wider |= !others.is_empty();
            any.extend(others);
        }
        Ok(is_wider)
    }

    /// Each thing that a message has to say one of, as FTS5 reads it.
    pub fn each(&self) -> Vec<String> {
        self.with.iter().map(|any| joined(vec![any], Term::matched)).collect()
    }

    /// The same where it says what it is about and who wrote it, for whole words
    /// only if they are to be `whole`. Nothing if there are no words to go by.
    pub fn heading(&self, whole: bool) -> Option<String> {
        let words: Vec<_> = self.with.iter().filter(|any| any.iter().all(Term::is_anywhere)).collect();
        let one = |term: &Term| if whole { phrase(&term.text) } else { term.words() };
        (!words.is_empty()).then(|| format!("{HEAD}({})", joined(words, one)))
    }

    /// What nobody knows here of a letter whose words are not here: whether these
    /// are among them. First come those that it has to have, and then those that it
    /// can do without for something that is known, or must not have. Each has its
    /// number in what is looked for, where what is unwanted comes after `each`.
    pub fn unknown(&self) -> [Vec<(usize, Says)>; 2] {
        let all = self.with.iter().map(Vec::as_slice).chain(self.without.iter().map(slice::from_ref));
        let mut unknown = [vec![], vec![]];
        for (nth, any) in all.enumerate() {
            let says: Vec<_> = any.iter().filter(|term| term.is_anywhere()).map(Term::says).collect();
            let is_needed = nth < self.with.len() && says.len() == any.len();
            if !says.is_empty() {
                unknown[usize::from(!is_needed)].push((nth, Says::Any(says)));
            }
        }
        unknown
    }

    /// What it has to say that is known of such a letter all the same, as FTS5
    /// reads it.
    pub fn known(&self) -> Option<String> {
        let known: Vec<_> = self.with.iter().filter(|any| !any.iter().any(Term::is_anywhere)).collect();
        (!known.is_empty()).then(|| joined(known, Term::matched))
    }

    /// Each word that may stand anywhere, and how it is matched by itself.
    pub fn words(&self) -> impl Iterator<Item = (&str, String)> {
        let anywhere = self.with.iter().flatten().filter(|term| term.is_anywhere());
        anywhere.map(|term| (&*term.text, term.matched()))
    }

    fn join(&self, one: impl Fn(&Term) -> String) -> Option<String> {
        (!self.with.is_empty()).then(|| joined(self.with.iter().collect(), one))
    }

    /// FTS5 has no query of only what may not be there.
    pub fn unwanted(&self) -> Option<String> {
        let all: Vec<_> = self.without.iter().map(Term::matched).collect();
        (!all.is_empty()).then(|| all.join(" OR "))
    }

    /// What is to be shown where it stands. Whoever is on a letter is seen
    /// anyway.
    pub fn sought(&self) -> Vec<Sought> {
        self.with.iter().flatten().filter(|term| !WHO.contains(&term.columns)).flat_map(Term::sought).collect()
    }
}

fn joined(all: Vec<&Vec<Term>>, one: impl Fn(&Term) -> String) -> String {
    let any = |any: &Vec<Term>| format!("({})", any.iter().map(&one).collect::<Vec<_>>().join(" OR "));
    all.into_iter().map(any).collect::<Vec<_>>().join(" AND ")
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

/// When a day begins and ends, or a month or a year: `2026-03-04`, `2026-03`,
/// `2026`, `today` or `yesterday`.
fn span(day: &str, zone: &TimeZone) -> Result<(i64, i64)> {
    let refuse = || Error::Refused(format!("{day:?} is no date; write 2026-03-04, 2026-03, 2026, today or yesterday"));
    let today = Timestamp::now().to_zoned_datetime(zone.clone()).date();
    let numbers = day.split(['-', '/']).map(|part| part.parse().ok()).collect::<Option<Vec<i16>>>();
    let date = |year, month, day| Date::new(year, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok();
    let (start, long) = match (&*day.to_lowercase(), numbers.as_deref()) {
        ("today", _) => (Some(today), 1.day()),
        ("yesterday", _) => (today.yesterday().ok(), 1.day()),
        (_, Some([year, month, day])) => (date(*year, *month, *day), 1.day()),
        (_, Some([year, month])) => (date(*year, *month, 1), 1.month()),
        (_, Some([year])) => (date(*year, 1, 1), 1.year()),
        _ => (None, 1.day()),
    };
    // Nobody writes 26 for a year.
    let start = start.filter(|start| start.year() > 999).ok_or_else(refuse)?;
    let at = |date: Date| Some(date.to_zoned_datetime(zone.clone()).ok()?.timestamp().as_millisecond());
    at(start).zip(start.checked_add(long).ok().and_then(at)).ok_or_else(refuse)
}

fn ago(span: &str) -> Result<i64> {
    let refuse = || Error::Refused(format!("{span:?} is no length of time; write 7d, 2w, 6m or 1y"));
    let (number, unit) = span.split_at_checked(span.len().saturating_sub(1)).ok_or_else(refuse)?;
    let number: u32 = number.parse().map_err(|_| refuse())?;
    let hours = match unit {
        "h" => 1,
        "d" => 24,
        "w" => 7 * 24,
        "m" => 30 * 24,
        "y" => 365 * 24,
        _ => return Err(refuse()),
    };
    Ok(now() - i64::from(number).checked_mul(hours * 3_600_000).ok_or_else(refuse)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Query> {
        Query::parse(text, &TimeZone::UTC, &["hua@letters.example".into()])
    }

    #[test]
    fn terms_keep_quotes_together() {
        assert_eq!(terms("from:\"Mei Lin\" \"see you\"  -draft"), ["from:Mei Lin", "see you", "-draft"]);
    }

    #[test]
    fn unknown_operators_are_text_and_wrong_values_are_errors() {
        let words = parse("re: http://a.example").unwrap().matched().unwrap();
        assert_eq!(words, "(\"re:\") AND (\"http://a.example\"*)");
        for wrong in [
            "is:sunny",
            "has:cats",
            "before:someday",
            "on:2026-13",
            "newer_than:7",
            "newer_than:4000000000y",
            "tea OR is:unread",
        ] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
        assert!(parse("from: has:").unwrap().is_empty(), "what they are for is still to come");
    }

    #[test]
    fn either_of_two_words_is_enough_with_or_between_them() {
        let query = parse("from:mei OR from:tom invoice").unwrap();
        assert_eq!(query.matched().unwrap(), "(sender : \"mei\"* OR sender : \"tom\"*) AND (\"invoice\"*)");
        assert_eq!(query.heading(true).unwrap(), "{subject sender files} : ((\"invoice\"))");
    }

    #[test]
    fn several_chinese_words_may_be_written_as_one() {
        assert_eq!(parse("發票").unwrap().matched().unwrap(), "(\"发  票\")");
        assert_eq!(parse("发票 会议 12月25日 \"新加坡 的机票\"").unwrap().apart(), None);
        let two = "(NEAR(\"新  加\" \"坡  机  票\", 15) OR NEAR(\"新  加  坡\" \"机  票\", 15))";
        assert_eq!(parse("新加坡机票").unwrap().matched().unwrap(), format!("({two})"));
        assert_eq!(parse("subject:收据epic").unwrap().apart().unwrap(), "(subject : ((\"收  据\" AND \"epic\"*)))");
    }

    #[test]
    fn a_mail_service_is_asked_for_what_only_it_knows() {
        let any = |all: &[&str], begins| {
            Says::Any(all.iter().map(|words| Says::This { words: (*words).into(), begins }).collect())
        };
        let query = parse("invoice OR 发票 from:mei tea OR subject:ink -to:tom -\"see you\"").unwrap();
        let invoice = Says::Any(vec![any(&["invoice"], true), any(&["发票", "發票", "髮票"], false)]);
        let [tea, see_you] =
            [("tea", true), ("see you", false)].map(|(it, begins)| Says::Any(vec![any(&[it], begins)]));
        assert_eq!(query.unknown(), [vec![(0, invoice)], vec![(2, tea), (4, see_you)]]);
        assert_eq!(query.known().unwrap(), "(sender : \"mei\"*)");
        assert_eq!(parse("tea").unwrap().known(), None);

        // Nobody knows where one word ends and the other begins, nor who wrote them.
        let ways = [[&["新加"][..], &["坡会議", "坡会议", "坡會議"]], [&["新加坡"], &["会議", "会议", "會議"]]];
        let ways = ways.iter().map(|way| Says::All(way.iter().map(|words| any(words, false)).collect())).collect();
        assert_eq!(parse("新加坡会議").unwrap().unknown(), [vec![(0, Says::Any(vec![Says::Any(ways)]))], vec![]]);
        assert!(written(&"里面的发票".repeat(40)).len() < 20, "a sentence is not written in thousands of ways");
    }

    #[test]
    fn the_user_is_looked_for_in_the_letters() {
        let query = parse("to:letters.example from:mei").unwrap();
        assert_eq!((query.matched().unwrap(), query.message.sql.len()), ("(sender : \"mei\"*)".into(), 1));
    }

    #[test]
    fn a_month_begins_with_its_first_day_and_ends_with_the_next() {
        let span = |text| span(text, &TimeZone::UTC).unwrap();
        assert_eq!(span("2026-03"), (span("2026/3/1").0, span("2026-03-31").1));
        assert_eq!(span("2026"), (span("2026-01").0, span("2026-12").1));
        assert_eq!(span("yesterday").1, span("today").0);
    }
}
