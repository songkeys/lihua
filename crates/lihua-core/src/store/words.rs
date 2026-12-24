//! What messages say, apart from the facts about them: a message can be here
//! without its words, or with the first of them only.

use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib};
use rusqlite::{Connection, Row, params, types::Type};

use crate::{Held, Result};

/// The words of one message.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Words {
    pub held: Held,
    pub text: String,
    pub history: String,
    pub html: Option<String>,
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
