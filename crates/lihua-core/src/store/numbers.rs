//! Microsoft knows its messages by names and gives them no uids. So Lihua does,
//! and everything else in the store goes by those.

use std::collections::HashMap;

use rusqlite::{Connection, params};

use super::{Flags, Store, all, one, to_json};
use crate::Result;

/// The uid of a message that came `at` some time. One that has none gets the
/// second it came in, or the next one that is free.
fn number(db: &Connection, account_id: &str, name: &str, at: i64) -> Result<u32> {
    let known = one(db, "SELECT uid FROM numbers WHERE account_id = ? AND name = ?", [account_id, name], |r| r.get(0))?;
    if let Some(uid) = known {
        return Ok(uid);
    }
    let second = u32::try_from(at / 1000).unwrap_or_default().max(1);
    let sql = "INSERT INTO numbers (account_id, name, uid) VALUES (?1, ?2, ifnull(
        (SELECT uid + 1 FROM numbers AS n WHERE account_id = ?1 AND uid >= ?3
           AND EXISTS (SELECT 1 FROM numbers WHERE account_id = ?1 AND uid = ?3)
           AND NOT EXISTS (SELECT 1 FROM numbers WHERE account_id = ?1 AND uid = n.uid + 1)
         ORDER BY uid LIMIT 1), ?3)) RETURNING uid";
    Ok(db.prepare_cached(sql)?.query_row(params![account_id, name, second], |r| r.get(0))?)
}

impl Store {
    /// The uids of messages that the service calls by these names, each with when
    /// it came.
    pub fn number(&mut self, account_id: &str, messages: &[(&str, i64)]) -> Result<Vec<u32>> {
        self.write(|tx| messages.iter().map(|(name, at)| number(tx, account_id, name, *at)).collect())
    }

    /// What the service calls the messages with these uids.
    pub fn names(&self, account_id: &str, uids: &[u32]) -> Result<HashMap<u32, String>> {
        let sql = "SELECT uid, name FROM numbers WHERE account_id = ? AND uid IN (SELECT value FROM json_each(?))";
        let names = all(&self.db, sql, params![account_id, to_json(&uids)?], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(names.into_iter().collect())
    }

    /// The messages of a mailbox by their names, or those `among` these.
    pub fn by_name(&self, mailbox_id: i64, among: Option<&[&str]>) -> Result<HashMap<String, (u32, Flags)>> {
        let sql = "SELECT n.name, l.uid, l.seen, l.flagged FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
            JOIN numbers n ON n.account_id = b.account_id AND n.uid = l.uid WHERE b.id = ?1 AND";
        let (sql, among) = match among {
            None => (format!("{sql} ?2 IS NULL"), None),
            Some(names) => (format!("{sql} n.name IN (SELECT value FROM json_each(?2))"), Some(to_json(&names)?)),
        };
        let known = all(&self.db, &sql, params![mailbox_id, among], |r| {
            Ok((r.get(0)?, (r.get(1)?, Flags { seen: r.get(2)?, flagged: r.get(3)? })))
        })?;
        Ok(known.into_iter().collect())
    }

    /// Forgets the numbers of an account that nothing here goes by. Some may belong
    /// to what whoever asked for them has yet to read.
    pub fn forget_numbers(&self, account_id: &str) -> Result<()> {
        let sql = "DELETE FROM numbers WHERE account_id = ?1 AND uid NOT IN (
            SELECT l.uid FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id WHERE b.account_id = ?1
            UNION ALL SELECT uid FROM copies WHERE account_id = ?1 AND uid IS NOT NULL)";
        self.db.execute(sql, [account_id])?;
        Ok(())
    }
}
