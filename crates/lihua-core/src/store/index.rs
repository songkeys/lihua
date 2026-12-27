//! What a letter is found by: the words one sees in it, who else is on it and
//! what its files are called.

use std::{collections::HashMap, sync::LazyLock};

use rusqlite::{Connection, params};

use super::{all, json, threads};
use crate::{Person, Result, body};

/// Traditional Chinese characters, each before the simplified one that stands
/// for it. From OpenCC, under the Apache License 2.0.
static SIMPLIFIED: LazyLock<HashMap<char, char>> = LazyLock::new(|| {
    let mut signs = include_str!("simplified.txt").chars();
    std::iter::from_fn(|| signs.next().zip(signs.next())).collect()
});

/// Whether a character is a word of its own: nothing marks where words end in
/// Chinese, Japanese and Korean.
pub(super) fn stands_alone(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
}

/// The one way in which a character is looked for that is written in several:
/// 發票 is found as 发票, and ＡＢＣ as ABC.
pub(super) fn usual(c: char) -> char {
    match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        '\u{3400}'..='\u{9fff}' => SIMPLIFIED.get(&c).copied().unwrap_or(c),
        _ => c,
    }
}

/// Puts the characters that stand alone each on their own. A query is spaced the
/// same way and its characters looked for next to each other.
pub(super) fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 5 / 4);
    for c in text.chars().map(usual) {
        if stands_alone(c) {
            out.push(' ');
            out.push(c);
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// Has the message in `row` found by what is here of it now. The user is on every
/// letter, so that they are says nothing: whoever looks for "song" does not want
/// all there is.
pub(super) fn index(db: &Connection, row: i64) -> Result<()> {
    let own: Vec<String> = all(db, "SELECT address FROM own", [], |r| r.get(0))?;
    let others = |people: Vec<Person>| -> String {
        let is_own = |person: &Person| own.iter().any(|address| address.eq_ignore_ascii_case(&person.address));
        let others = people.into_iter().filter(|person| !is_own(person));
        others.map(|person| spaced(&person.to_string())).collect::<Vec<_>>().join(" ")
    };
    let (subject, from, recipients, files, text) = db
        .prepare_cached(
            "SELECT m.subject, m.from_name, m.from_address, m.recipients, ifnull(b.text, '') AS text,
               (SELECT ifnull(group_concat(name, ' '), '') FROM attachments WHERE message_id = m.id AND NOT inline) AS files
             FROM messages m LEFT JOIN bodies b ON b.row = m.row WHERE m.row = ?",
        )?
        .query_row([row], |r| {
            Ok((
                r.get::<_, String>("subject")?,
                Person::new(r.get::<_, String>("from_name")?, r.get::<_, String>("from_address")?),
                json::<threads::Recipients>(r, "recipients")?,
                r.get::<_, String>("files")?,
                r.get::<_, String>("text")?,
            ))
        })?;
    db.prepare_cached("DELETE FROM search WHERE rowid = ?")?.execute([row])?;
    db.prepare_cached(
        "INSERT INTO search (rowid, subject, sender, recipients, files, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?
    .execute(params![
        row,
        spaced(&subject),
        others(vec![from]),
        others([recipients.to, recipients.cc, recipients.bcc].concat()),
        spaced(&files),
        spaced(&body::seen(&text)),
    ])?;
    Ok(())
}
