//! What messages say, apart from the facts about them: a message can be here
//! without its words, or with the first of them only.

use std::collections::BTreeMap;

use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib};
use rusqlite::{Connection, Row, params, types::Type};
use serde::{Deserialize, Serialize};

use super::{Store, all, one, search};
use crate::{Held, Result};

/// The words of one message. The default are none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Words {
    pub held: Held,
    pub text: String,
    /// The earlier mail quoted under it.
    pub history: String,
    /// The same as its sender laid it out.
    pub html: Option<String>,
}

impl Store {
    /// What is here of a message's words, if there is anything.
    pub fn words(&self, message_id: &str) -> Result<Option<Words>> {
        let sql = "SELECT b.* FROM messages m JOIN bodies b ON b.row = m.row WHERE m.id = ?";
        one(&self.db, sql, [message_id], read)
    }

    /// The newest messages of an account whose words are not here. One of which
    /// there are none to be had is not among them, once that was noted.
    pub fn without_words(&self, account_id: &str, limit: usize) -> Result<Vec<String>> {
        let sql = "SELECT id FROM messages WHERE account_id = ? AND lacking ORDER BY date DESC LIMIT ?";
        all(&self.db, sql, params![account_id, limit], |r| r.get(0))
    }

    /// Whether the words of a message are not here, but may be had.
    pub fn is_without_words(&self, message_id: &str) -> Result<bool> {
        Ok(self.db.prepare_cached("SELECT 1 FROM messages WHERE id = ? AND lacking")?.exists([message_id])?)
    }

    /// Keeps the words that a server had of these messages, for them to be read
    /// and found here.
    pub fn keep_words(&mut self, words: &BTreeMap<String, Words>) -> Result<()> {
        self.write(|tx| {
            for (id, words) in words {
                let sql = "SELECT m.row, b.held FROM messages m LEFT JOIN bodies b ON b.row = m.row WHERE m.id = ?";
                let known = one(tx, sql, [id], |r| Ok((r.get(0)?, r.get::<_, Option<Held>>(1)?)))?;
                // It may be gone meanwhile, or somebody has fetched more of it.
                let Some((row, held)) = known else { continue };
                if held.unwrap_or_default() < words.held {
                    keep(tx, row, words)?;
                    search::index(tx, row)?;
                } else if held.is_none() {
                    keep(tx, row, words)?;
                }
            }
            Ok(())
        })
    }
}

/// Reads the words that were joined to a message, if there were any.
pub(super) fn read(row: &Row) -> rusqlite::Result<Words> {
    let Some(held) = row.get("held")? else { return Ok(Words::default()) };
    Ok(Words {
        held,
        text: row.get("text")?,
        history: row.get("history")?,
        html: row.get::<_, Option<Vec<u8>>>("html")?.map(|packed| unpack(&packed)).transpose()?,
    })
}

/// Keeps the words of the message in `row`, in place of those that were there.
/// Nothing is what it has when there are none to be had.
pub(super) fn keep(db: &Connection, row: i64, words: &Words) -> Result<()> {
    if words.held > Held::Nothing {
        db.prepare_cached(
            "INSERT INTO bodies (row, held, text, history, html) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT DO UPDATE SET held = ?2, text = ?3, history = ?4, html = ?5",
        )?
        .execute(params![row, words.held, words.text, words.history, words.html.as_deref().map(pack)])?;
    }
    db.prepare_cached("UPDATE messages SET lacking = 0 WHERE row = ? AND lacking")?.execute([row])?;
    Ok(())
}

/// There may be words to be had now for a message that has none here.
pub(super) fn look_again(db: &Connection, message_id: &str) -> Result<()> {
    let sql = "UPDATE messages SET lacking = 1 WHERE id = ? AND NOT EXISTS (SELECT 1 FROM bodies b WHERE b.row = messages.row)";
    db.prepare_cached(sql)?.execute([message_id])?;
    Ok(())
}

/// Mail repeats the same tags and styles over and over: this leaves a fifth.
fn pack(html: &str) -> Vec<u8> {
    compress_to_vec_zlib(html.as_bytes(), 6)
}

fn unpack(packed: &[u8]) -> rusqlite::Result<String> {
    let damaged = |error| rusqlite::Error::FromSqlConversionFailure(0, Type::Blob, error);
    let html = decompress_to_vec_zlib(packed).map_err(|e| damaged(e.to_string().into()))?;
    String::from_utf8(html).map_err(|e| damaged(e.into()))
}
