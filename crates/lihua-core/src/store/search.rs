//! Search over everything on this machine, and what mail services have to be
//! asked where that is not enough.

use std::collections::HashSet;

use rusqlite::{Row, params, params_from_iter, types::Value};
use strsim::osa_distance;

use super::{
    Actor, Store, all, one,
    passage::{self, Sought},
    query::{Conditions, Query, Says},
    threads, to_json,
};
use crate::{Found, Kind, Level, Result, Results, Thread, body, now};

/// What to search for, and where.
#[derive(Clone, Copy, Default)]
pub struct Search<'a> {
    pub text: &'a str,
    pub account_id: Option<&'a str>,
    /// Whether to look in spam and trash instead of all other mail, as long as
    /// the text does not say where.
    pub deleted: bool,
    pub limit: u32,
    /// What mail services have answered, if they were asked.
    pub named: &'a [Named],
}

/// What a mail service is asked: which letters have these words. They are old
/// ones, whose words are not here.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub account_id: String,
    /// What a letter has to say, all of it. Each has a number, to be answered for
    /// itself.
    pub all: Vec<(usize, Says)>,
    /// The same of what it may say or must not.
    pub others: Vec<(usize, Says)>,
    /// Where to look, each with the first uid and the last. The mailbox with most
    /// of the letters comes first.
    pub mailboxes: Vec<(i64, u32, u32)>,
}

/// The letters in a mailbox that have the words with this number.
#[derive(Clone, Debug)]
pub struct Named {
    pub number: usize,
    pub mailbox_id: i64,
    pub uids: Vec<u32>,
}

const DELETED: &str = "t.place IN ('spam', 'trash')";
const OTHER: &str = "t.place NOT IN ('spam', 'trash')";

/// What a message says, as FTS5 reads it.
const SAYS: &str = "m.row IN (SELECT rowid FROM search WHERE search MATCH ?)";

/// With more messages than this to look at, going through the conversations from
/// the newest finds enough of them sooner than looking at every message would.
const MANY: usize = 2_000;

/// So many are seen through at a glance. Of more, up to three that are most
/// likely meant come first, unless they are at the top already.
const GLANCE: usize = 10;
const BEST: usize = 3;
const TOP: usize = 5;

/// How many are counted where one does not look, and are weighed at most.
const COUNTED: u32 = 1_000;

/// Which conversations are looked for.
struct Which {
    thread: Conditions,
    message: Conditions,
    few: bool,
    /// Where one looks, and where one does not.
    here: Option<&'static str>,
    there: Option<&'static str>,
}

impl Which {
    /// All but what they have to say.
    fn of(query: &Query, actor: &Actor, search: &Search) -> Which {
        let (here, there) = match (query.place_given, search.deleted) {
            (true, _) => (None, None),
            (false, true) => (Some(DELETED), Some(OTHER)),
            (false, false) => (Some(OTHER), Some(DELETED)),
        };
        let mut which = Which { thread: query.thread.clone(), message: query.message.clone(), few: false, here, there };
        which.thread.require("", "NOT t.gone", []);
        if let Some(id) = search.account_id {
            which.thread.require("", "t.account_id = ?", [Value::Text(id.into())]);
        }
        if actor.agent().is_some() {
            which.thread.require("", threads::OPEN_TO_AGENTS, []);
        }
        if let Some(words) = query.unwanted() {
            which.message.require("NOT ", SAYS, [Value::Text(words)]);
        }
        if !search.named.is_empty() {
            let unwanted = "m.row IN (SELECT row FROM named WHERE number >= ?)";
            which.message.require("NOT ", unwanted, [Value::Integer(query.each().len() as i64)]);
        }
        which
    }

    fn messages(&self) -> Option<String> {
        (!self.message.sql.is_empty()).then(|| self.message.sql.join(" AND "))
    }

    /// The same for each message together with its conversation.
    fn both(&self) -> Conditions {
        let mut both = self.message.clone();
        both.sql.extend(self.thread.sql.iter().cloned().chain(self.here.map(Into::into)));
        both.values.extend(self.thread.values.iter().cloned());
        both
    }

    fn at(&self, place: Option<&str>) -> Conditions {
        let mut all = self.thread.clone();
        all.sql.extend(place.map(Into::into));
        if let Some(matches) = self.messages() {
            let has_one = if self.few {
                format!("t.id IN (SELECT m.thread_id FROM messages m WHERE {matches})")
            } else {
                format!("EXISTS (SELECT 1 FROM messages m WHERE m.thread_id = t.id AND {matches})")
            };
            all.require("", &has_one, self.message.values.clone());
        }
        all
    }
}

impl Store {
    /// Finds conversations with a message that matches.
    pub fn search(&self, actor: &Actor, search: Search) -> Result<Results> {
        self.check(actor, Level::Read, search.account_id)?;
        self.find(actor, search, MANY)
    }

    /// What the mail services have to be asked for a search to find all there is:
    /// letters it may be about are here without their words.
    pub fn questions(&self, actor: &Actor, search: Search) -> Result<Vec<Question>> {
        self.check(actor, Level::Read, search.account_id)?;
        let query = self.query(search.text)?;
        let [needed, others] = query.unknown();
        if needed.is_empty() && others.is_empty() {
            return Ok(vec![]);
        }
        let mut which = Which::of(&query, actor, &search);
        which.message.require("", "m.lacking", []);
        if let Some(known) = query.known() {
            which.message.require("", SAYS, [Value::Text(known)]);
        }
        let Conditions { sql, values } = which.both();
        // Each is looked for in the largest mailbox that has it, so that few have to
        // be asked: on Gmail that is All Mail, unless it is hidden from apps.
        let sql = format!(
            "SELECT account_id, mailbox_id, min(uid), max(uid) FROM (
               SELECT m.account_id, l.mailbox_id, l.uid, max(size) FROM messages m
                 JOIN threads t ON t.id = m.thread_id JOIN locations l ON l.message_id = m.id
                 JOIN (SELECT mailbox_id, count(*) AS size FROM locations GROUP BY mailbox_id) USING (mailbox_id)
               WHERE {} GROUP BY m.row)
             GROUP BY mailbox_id ORDER BY account_id, count(*) DESC",
            sql.join(" AND ")
        );
        let read = |r: &Row| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?)));
        let mailboxes = all(&self.db, &sql, params_from_iter(values), read)?;
        let question = |mailboxes: &[(String, _)]| Question {
            account_id: mailboxes[0].0.clone(),
            all: needed.clone(),
            others: others.clone(),
            mailboxes: mailboxes.iter().map(|(_, mailbox)| *mailbox).collect(),
        };
        Ok(mailboxes.chunk_by(|a, b| a.0 == b.0).map(question).collect())
    }

    fn query(&self, text: &str) -> Result<Query> {
        let own: Vec<String> = all(&self.db, "SELECT lower(address) FROM own", [], |r| r.get(0))?;
        Query::parse(text, &self.zone()?, &own)
    }

    fn find(&self, actor: &Actor, search: Search, many: usize) -> Result<Results> {
        let mut query = self.query(search.text)?;
        if query.is_empty() {
            return Ok(Results::default());
        }
        let mut instead = None;
        let mut matching = self.look(&mut query, search.named)?;
        // An agent spells right, and must not learn which words there are in
        // mail that is closed to it.
        if matching == Some(0) && actor.agent().is_none() {
            instead = self.respelled(&query, search.text)?;
            if let Some(text) = &instead {
                query = self.query(text)?;
                matching = self.matching(query.matched())?;
            }
        }
        if matching == Some(0) {
            return Ok(Results::default());
        }

        let mut which = Which::of(&query, actor, &search);
        if let Some(count) = matching {
            which.few = count <= many;
            which.message.require("", "m.row IN matching", []);
        }
        let sought = query.sought();
        let mut threads = self.newest(&which, &sought, search.limit)?;
        let mut best = if threads.len() > GLANCE { self.best(&query, &which)? } else { vec![] };
        if best.iter().all(|(id, _)| threads.iter().take(TOP).any(|thread| thread.id == *id)) {
            best.clear();
        }
        threads.retain(|thread| best.iter().all(|(id, _)| thread.id != *id));
        let best = best.into_iter().map(|(id, message)| {
            let thread = self.thread(&id)?;
            Ok(Thread { found: Some(self.found(&thread, message, &sought)?), ..thread })
        });
        Ok(Results {
            best: best.collect::<Result<_>>()?,
            threads,
            elsewhere: which.there.map_or(Ok(0), |place| self.count(&which, place))?,
            instead,
        })
    }

    /// The messages from others that came in after `row`, oldest first, as soon as
    /// it is known what they say: all that a search for `text` finds, or without
    /// any those that wait for the user. Mail that was there before Lihua did not
    /// come in, and mail an agent may not read is left out for one.
    pub fn arrived_after(&self, actor: &Actor, row: i64, text: &str) -> Result<Vec<String>> {
        let mut query = self.query(text)?;
        let matching = self.look(&mut query, &[])?;
        let mut which = Which::of(&query, actor, &Search::default());
        let came = "m.row > ? AND m.news AND NOT m.outgoing AND NOT m.lacking";
        which.message.require("", came, [Value::Integer(row)]);
        if matching.is_some() {
            which.message.require("", "m.row IN matching", []);
        }
        if text.trim().is_empty() {
            which.thread.require("", "m.unread AND t.place IN ('inbox', 'screener')", []);
        }
        let Conditions { sql, values } = which.both();
        // It goes through what came in, which is little, and not through the inbox.
        let sql = format!(
            "SELECT m.id FROM messages m CROSS JOIN threads t ON t.id = m.thread_id WHERE {} ORDER BY m.row",
            sql.join(" AND ")
        );
        all(&self.db, &sql, params_from_iter(values), |r| r.get(0))
    }

    /// Writes down which messages say what is looked for. If none does, other ways
    /// to write it are tried, and the query has the one that there is from then on.
    fn look(&self, query: &mut Query, named: &[Named]) -> Result<Option<usize>> {
        let mut matching = self.matching(query.matched())?;
        if !named.is_empty() {
            self.keep(named)?;
            if let Some(count) = &mut matching {
                *count += self.named(query)?;
            }
        }
        if matching == Some(0) && query.apart().is_some() {
            matching = self.matching(query.apart())?;
        }
        if matching == Some(0) && query.widen(|name, matched| self.domains(name, matched))? {
            matching = self.matching(query.matched())?;
        }
        Ok(matching)
    }

    /// Writes down which messages say this, since they are needed more than
    /// once, and gives how many there are. `None` if any will do.
    fn matching(&self, words: Option<String>) -> Result<Option<usize>> {
        let Some(words) = words else { return Ok(None) };
        self.db.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS matching (row INTEGER PRIMARY KEY); DELETE FROM matching",
        )?;
        let matching = "INSERT INTO matching SELECT rowid FROM search WHERE search MATCH ?";
        Ok(Some(self.db.prepare_cached(matching)?.execute([words])?))
    }

    /// Writes down which messages mail services have named. Those whose words are
    /// here have been looked through already, and better.
    fn keep(&self, named: &[Named]) -> Result<()> {
        self.db.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS named (number INTEGER, row INTEGER, PRIMARY KEY (number, row)) WITHOUT ROWID;
             DELETE FROM named",
        )?;
        let mut keep = self.db.prepare_cached(
            "INSERT OR IGNORE INTO named SELECT ?, m.row FROM locations l JOIN messages m ON m.id = l.message_id
             WHERE l.mailbox_id = ? AND l.uid IN (SELECT value FROM json_each(?)) AND m.lacking",
        )?;
        for Named { number, mailbox_id, uids } in named {
            keep.execute(params![number, mailbox_id, to_json(uids)?])?;
        }
        Ok(())
    }

    /// Adds the messages that have each of the words either by what is known here
    /// or by what mail services have said, and gives how many there are.
    fn named(&self, query: &Query) -> Result<usize> {
        let each = query.each();
        let has = "SELECT * FROM (SELECT rowid FROM search WHERE search MATCH ? UNION SELECT row FROM named WHERE number = ?)";
        let sql = format!("INSERT OR IGNORE INTO matching {}", vec![has; each.len()].join(" INTERSECT "));
        let values = each.into_iter().zip(0..).flat_map(|(words, number)| [Value::Text(words), Value::Integer(number)]);
        Ok(self.db.prepare_cached(&sql)?.execute(params_from_iter(values))?)
    }

    /// The newest conversations, each with the newest of its messages that match.
    fn newest(&self, which: &Which, sought: &[Sought], limit: u32) -> Result<Vec<Thread>> {
        let found_in = which.messages().map_or("NULL".into(), |matches| {
            format!("(SELECT m.id FROM messages m WHERE m.thread_id = t.id AND {matches} ORDER BY m.date DESC LIMIT 1)")
        });
        let Conditions { sql, values } = which.at(which.here);
        let values = which.message.values.iter().cloned().chain(values).chain([Value::Integer(limit.into())]);
        let zone = self.zone()?;
        let threads = all(
            &self.db,
            &format!(
                "SELECT t.*, {found_in} AS found_in
                 FROM (SELECT {} FROM threads t WHERE {} ORDER BY t.date DESC LIMIT ?) t ORDER BY t.date DESC",
                threads::COLUMNS,
                sql.join(" AND ")
            ),
            params_from_iter(values),
            |r| Ok((threads::read(r, &zone)?, r.get::<_, Option<String>>("found_in")?)),
        )?;
        let shown = threads.into_iter().map(|(thread, message)| {
            let found = message.map(|id| self.found(&thread, id, sought)).transpose()?;
            Ok(Thread { found, ..thread })
        });
        shown.collect()
    }

    fn count(&self, which: &Which, place: &str) -> Result<u32> {
        let Conditions { sql, values } = which.at(Some(place));
        let sql = format!("SELECT count(*) FROM (SELECT 1 FROM threads t WHERE {} LIMIT {COUNTED})", sql.join(" AND "));
        Ok(self.db.prepare_cached(&sql)?.query_row(params_from_iter(values), |r| r.get(0))?)
    }

    /// The letters that are about what is looked for, and do not only mention
    /// it: first those from people, and new ones. Of several with the same
    /// subject, one. Gives a conversation and the letter in it for each.
    fn best(&self, query: &Query, which: &Which) -> Result<Vec<(String, String)>> {
        let (Some(words), Some(whole)) = (query.heading(false), query.heading(true)) else { return Ok(vec![]) };
        let conditions = which.both();
        let sql = format!(
            "SELECT t.id, m.id, m.date, m.kind, t.sent_at IS NOT NULL, t.pinned,
               m.row IN (SELECT rowid FROM search WHERE search MATCH ?), t.subject
             FROM (SELECT rowid AS row FROM search WHERE search MATCH ?) s
               CROSS JOIN messages m ON m.row = s.row JOIN threads t ON t.id = m.thread_id
             WHERE {} ORDER BY m.date DESC LIMIT {COUNTED}",
            conditions.sql.join(" AND ")
        );
        let values = [Value::Text(whole), Value::Text(words)].into_iter().chain(conditions.values);
        let now = now();
        let mut letters = all(&self.db, &sql, params_from_iter(values), |r| {
            let years = (now - r.get::<_, i64>(2)?) as f64 / (365.0 * 86_400_000.0);
            let by_hand = matches!(r.get(3)?, Kind::Person | Kind::Invitation);
            let is = |at: usize| r.get::<_, bool>(at).map(f64::from);
            let weight = 2.0 * is(6)? + f64::from(by_hand) + 0.5 * is(4)? + 0.5 * is(5)? + 2.0 * (-2.0 * years).exp2();
            Ok((weight, r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(7)?))
        })?;
        letters.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut seen = HashSet::new();
        letters.retain(|(_, thread, _, subject)| seen.insert(thread.clone()) && seen.insert(subject.clone()));
        Ok(letters.into_iter().take(BEST).map(|(_, thread, message, _)| (thread, message)).collect())
    }

    fn is_anywhere(&self, matched: String) -> Result<bool> {
        Ok(one(&self.db, "SELECT 1 FROM search WHERE search MATCH ? LIMIT 1", [matched], |_| Ok(()))?.is_some())
    }

    /// The domains that have a name in them that stands nowhere by itself: acme may
    /// write from getacme.example, which is one word to the index.
    fn domains(&self, name: &str, matched: String) -> Result<Vec<String>> {
        if self.is_anywhere(matched)? {
            return Ok(vec![]);
        }
        let sql =
            "SELECT DISTINCT substr(address, instr(address, '@') + 1) AS domain FROM people WHERE instr(domain, ?)";
        all(&self.db, sql, [name], |r| r.get(0))
    }

    /// The text with another word for each that stands nowhere: the one that is
    /// written most like it.
    fn respelled(&self, query: &Query, text: &str) -> Result<Option<String>> {
        let mut better = text.to_owned();
        for (word, matched) in query.words() {
            if self.is_anywhere(matched)? {
                continue;
            }
            let Some(like) = self.like(word)? else { return Ok(None) };
            better = better.replacen(word, &like, 1);
        }
        Ok((better != text).then_some(better))
    }

    /// The word in all letters that is written most like this one, and of
    /// several the one that is in most of them. Its first letter has to be right.
    fn like(&self, word: &str) -> Result<Option<String>> {
        let word = word.to_lowercase();
        let wrong = match word.len() {
            ..4 => return Ok(None),
            4..8 => 1,
            _ => 2,
        };
        let Some(first) = word.chars().next().filter(char::is_ascii_lowercase) else { return Ok(None) };
        self.db.execute_batch("CREATE VIRTUAL TABLE IF NOT EXISTS temp.words USING fts5vocab (main, search, row)")?;
        let there = all(
            &self.db,
            "SELECT term, doc FROM temp.words WHERE term >= ?1 AND term < ?2 AND length(term) BETWEEN ?3 AND ?4",
            params![first.to_string(), ((first as u8 + 1) as char).to_string(), word.len() - wrong, word.len() + wrong],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )?;
        let near = there.into_iter().map(|(like, count)| (osa_distance(&word, &like), -count, like));
        Ok(near.filter(|(distance, ..)| *distance <= wrong).min().map(|(_, _, like)| like))
    }

    /// Where in a conversation it is that was looked for.
    fn found(&self, thread: &Thread, message_id: String, sought: &[Sought]) -> Result<Found> {
        let sql = "SELECT m.from_name || ' ' || m.from_address, ifnull(b.text, ''),
              (SELECT ifnull(group_concat(name, ', '), '') FROM attachments WHERE message_id = m.id AND NOT inline)
            FROM messages m LEFT JOIN bodies b ON b.row = m.row WHERE m.id = ?";
        let (sender, text, files): (String, String, String) =
            one(&self.db, sql, [&message_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.unwrap_or_default();
        // People sign what they write: that their name stands in there as well says nothing more.
        let others: Vec<_> = sought.iter().filter(|one| !one.is_in(&sender)).cloned().collect();
        let in_text = passage::passage(&body::seen(&text), &others);
        Ok(Found {
            message_id,
            subject: passage::marked(&thread.subject, sought),
            text: if in_text.is_empty() { passage::passage(&files, &others) } else { in_text },
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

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
                let search = Search { text, limit: 1000, ..Search::default() };
                let Results { best, threads, elsewhere, .. } = store.find(&Actor::User, search, many).unwrap();
                assert!(threads.is_sorted_by_key(|t| -t.date), "{text}");
                let all = best.into_iter().chain(threads).map(|t| (t.date, t.subject)).collect::<BTreeSet<_>>();
                (all, elsewhere)
            };
            assert_eq!(found(0), found(MANY), "{text}");
            assert!(!found(0).0.is_empty(), "{text}");
        }
    }
}
