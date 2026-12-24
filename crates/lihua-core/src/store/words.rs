//! What messages say, apart from the facts about them: a message can be here
//! without its words, or with the first of them only.

use std::collections::BTreeMap;

use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib};
use rusqlite::{Connection, Row, params, types::Type};
use serde::{Deserialize, Serialize};

use super::{Store, all, one, search};
use crate::{Held, Result};

/// The words of one message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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

    /// The newest messages whose words are not here. One of which there are
    /// none to be had is not among them, once that was noted.
    pub fn without_words(&self, limit: usize) -> Result<Vec<String>> {
        let sql = "SELECT id FROM messages m WHERE NOT EXISTS (SELECT 1 FROM bodies WHERE row = m.row)
            ORDER BY date DESC LIMIT ?";
        all(&self.db, sql, [limit], |r| r.get(0))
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
                if held < Some(words.held) {
                    keep(tx, row, words)?;
                    search::index(tx, row)?;
                }
            }
            Ok(())
        })
    }
}

/// Reads the words that were joined to a message, if there were any.
pub(super) fn read(row: &Row) -> rusqlite::Result<Words> {
    let Some(held) = row.get("held")? else {
        return Ok(Words { held: Held::Nothing, text: String::new(), history: String::new(), html: None });
    };
    Ok(Words {
        held,
        text: row.get("text")?,
        history: row.get("history")?,
        html: row.get::<_, Option<Vec<u8>>>("html")?.map(|packed| unpack(&packed)).transpose()?,
    })
}

/// Keeps the words of the message in `row`, in place of those that were there.
pub(super) fn keep(db: &Connection, row: i64, words: &Words) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO bodies (row, held, text, history, html) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT DO UPDATE SET held = ?2, text = ?3, history = ?4, html = ?5",
    )?
    .execute(params![row, words.held, words.text, words.history, words.html.as_deref().map(pack)])?;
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
