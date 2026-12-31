//! What messages say, apart from the facts about them: a message can be here
//! without its words, or with the first of them only.

use std::{collections::BTreeMap, fs, io::ErrorKind};

use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib};
use rusqlite::{Connection, Row, params, types::Type};
use serde::{Deserialize, Serialize};

use super::{Changed, Store, all, files::stays_inside, index, mirror, one};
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

    /// Has the words of these messages fetched from the mail server, however old
    /// they are. Gives those that are still to come.
    pub fn wait_for_words(&mut self, message_ids: &[String]) -> Result<Vec<String>> {
        self.write(|tx| {
            let mut wait = tx.prepare_cached("UPDATE messages SET lacking = 2 WHERE id = ? AND lacking")?;
            let waits = message_ids.iter().map(|id| Ok((wait.execute([id])? > 0).then(|| id.clone())));
            waits.filter_map(Result::transpose).collect()
        })
    }

    /// Deletes what messages from before then say, and their files. Who wrote
    /// them, when and about what stays here, and the mail server has the rest.
    ///
    /// Words leave the search index only when that is written anew, all of it.
    /// So nothing happens until the oldest message is a day past its time.
    pub(super) fn forget_words(&mut self, before: i64) -> Result<()> {
        const DAY: i64 = 24 * 60 * 60 * 1000;
        // A draft that went out has become a message.
        self.db.execute("DELETE FROM drafts WHERE state = 'sent' AND updated_at < ?", [before])?;
        let sql = "SELECT m.row, m.id FROM messages m JOIN bodies b ON b.row = m.row
            WHERE NOT m.lacking AND m.date < ? ORDER BY m.date LIMIT 500";
        // One that is nowhere on the mail server has no words any more.
        let lacks = "UPDATE messages SET lacking = EXISTS (SELECT 1 FROM locations l WHERE l.message_id = messages.id)
            WHERE row = ?";
        if !self.db.prepare(sql)?.exists([before - DAY])? {
            return Ok(());
        }
        loop {
            let old = all(&self.db, sql, [before], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            if old.is_empty() {
                break;
            }
            for (_, id) in &old {
                let gone = fs::remove_dir_all(self.files_of(id));
                gone.or_else(|error| if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(error) })?;
            }
            self.write(|tx| {
                for (row, id) in &old {
                    tx.prepare_cached("DELETE FROM bodies WHERE row = ?")?.execute([row])?;
                    tx.prepare_cached("UPDATE attachments SET here = 0 WHERE message_id = ? AND here")?
                        .execute([id])?;
                    tx.prepare_cached(lacks)?.execute([row])?;
                    index::index(tx, *row)?;
                }
                Ok(())
            })?;
        }
        self.db.execute("INSERT INTO search (search) VALUES ('optimize')", [])?;
        // The log still has the pages as they were.
        Ok(self.db.pragma_update(None, "wal_checkpoint", "TRUNCATE")?)
    }

    /// Keeps the words that a server had of these messages, for them to be read
    /// and found here, and what it tells of their `files`.
    pub fn keep_words(&mut self, words: &BTreeMap<String, Words>, files: &[Changed]) -> Result<()> {
        let attachment = mirror::kind("attachment").expect("a mirrored kind");
        self.write(|tx| {
            for (id, words) in words {
                let sql = "SELECT m.row, b.held FROM messages m LEFT JOIN bodies b ON b.row = m.row WHERE m.id = ?";
                let known = one(tx, sql, [id], |r| Ok((r.get(0)?, r.get::<_, Option<Held>>(1)?)))?;
                // It may be gone meanwhile, or somebody has fetched more of it.
                let Some((row, held)) = known else { continue };
                for Changed { id: file, now, .. } in files {
                    let field = |name: &str| now.as_ref()?.get(name)?.as_str();
                    if field("message_id") == Some(id) && stays_inside(field) {
                        mirror::put(tx, attachment, file, now.as_ref())?;
                    }
                }
                if held.unwrap_or_default() < words.held {
                    keep(tx, row, words)?;
                    index::index(tx, row)?;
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
    let sql = "UPDATE messages SET lacking = 1 WHERE id = ? AND NOT lacking
        AND NOT EXISTS (SELECT 1 FROM bodies b WHERE b.row = messages.row)";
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
