//! A computer that had its mail to itself moves it to a server. The server gets
//! all it takes to go on where the computer stopped, row by row, and the
//! computer is a device of it from then on. Letters go without what they say:
//! the server fetches as much of that as it keeps.

use std::path::PathBuf;

use rusqlite::{Connection, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Link, SCHEMA, Store, all, device, files::stays_inside, index, mirror, one};
use crate::{Error, Result, ids};

/// What goes along, each table after those that it points at.
pub(super) const TABLES: [&str; 17] = [
    "settings",
    "signatures",
    "agents",
    "people",
    "accounts",
    "written_to",
    "mailboxes",
    "threads",
    "messages",
    "refs",
    "locations",
    "numbers",
    "wants",
    "attachments",
    "drafts",
    "copies",
    "activity",
];

/// What does not: the numbers that a store gives by itself, what is about one
/// machine only, and what came with the passwords.
const STAYS: [(&str, &str); 6] = [
    ("accounts", "server"),
    ("accounts", "sealed"),
    ("messages", "row"),
    ("attachments", "here"),
    ("copies", "id"),
    ("activity", "row"),
];

/// About how much goes in one part, in bytes.
const PART: usize = 2 << 20;

/// Some rows of a table on their way.
#[derive(Debug, Deserialize, Serialize)]
pub struct Rows {
    pub table: String,
    /// What is in each, in the order of the columns' names.
    pub rows: Vec<Vec<Value>>,
}

/// A store that is moving. Nobody writes to it meanwhile, and until it has
/// [arrived](Moving::arrived) nothing has changed.
pub struct Moving {
    store: Store,
    /// The table that is next, and how many of its rows have gone.
    next: (usize, usize),
    gone: usize,
    all: usize,
}

impl Store {
    /// The version of the tables. Only stores with the same can take rows from
    /// each other.
    pub const SCHEMA: i64 = SCHEMA;

    /// Whether there is anything that could move: a copy is on a server already.
    pub fn may_move(&self) -> Result<()> {
        if self.follows {
            return Err(Error::Refused("the mail of this computer is on a server already".into()));
        }
        Ok(())
    }

    pub fn moving(self) -> Result<Moving> {
        self.may_move()?;
        self.db.execute_batch("BEGIN IMMEDIATE")?;
        let count = |table: &&str| self.db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0));
        let counts = TABLES.iter().map(count).collect::<rusqlite::Result<Vec<usize>>>()?;
        Ok(Moving { store: self, next: (0, 0), gone: 0, all: counts.iter().sum() })
    }

    /// Takes a part of what a computer had. They have to come in their order,
    /// into a store that nobody works with yet, and one that comes twice does
    /// no harm.
    pub fn take_rows(&mut self, Rows { table, rows }: &Rows) -> Result<()> {
        let foreign = || Error::Refused(format!("these are no rows of {table:?}, or of another version of Lihua"));
        let table = *TABLES.iter().find(|known| *known == table).ok_or_else(foreign)?;
        self.write(|tx| {
            let columns = columns(tx, table)?;
            let place = |name: &str| columns.iter().position(|column| column == name);
            let id = if table == "mailboxes" { None } else { place("id") };
            // An account is here already, since somebody has signed in to it.
            let known = if table == "accounts" {
                let changes: Vec<_> = columns.iter().map(|column| format!("{column} = excluded.{column}")).collect();
                format!("DO UPDATE SET {}", changes.join(", "))
            } else {
                "DO NOTHING".into()
            };
            let marks = vec!["?"; columns.len()].join(", ");
            let names = columns.join(", ");
            let sql = format!("INSERT INTO {table} ({names}) VALUES ({marks}) ON CONFLICT {known}");
            let mut insert = tx.prepare_cached(&sql)?;
            for row in rows {
                let text = |column: &str| row.get(place(column)?)?.as_str();
                // Files lie in folders that are called like this.
                if row.len() != columns.len() || id.is_some_and(|id| !row[id].as_str().is_some_and(ids::is_id)) {
                    return Err(foreign());
                }
                if table == "attachments" && !stays_inside(text) {
                    continue;
                }
                let is_new = insert.execute(params_from_iter(row.iter().map(mirror::cell)))? > 0;
                let message = match table {
                    "messages" if is_new => Some(tx.last_insert_rowid()),
                    "attachments" => {
                        one(tx, "SELECT row FROM messages WHERE id = ?", [text("message_id")], |r| r.get(0))?
                    }
                    _ => None,
                };
                message.map_or(Ok(()), |message| index::index(tx, message))?;
            }
            Ok(())
        })
    }
}

impl Moving {
    /// The next part for the server.
    pub fn part(&mut self) -> Result<Option<Rows>> {
        let (table, start) = &mut self.next;
        while let Some(name) = TABLES.get(*table) {
            let mut statement = self.store.db.prepare_cached(&every_row(&self.store.db, name)?)?;
            let mut found = statement.query([*start])?;
            let (mut rows, mut size) = (vec![], 0);
            while size < PART
                && let Some(row) = found.next()?
            {
                let row: String = row.get(0)?;
                size += row.len();
                rows.push(serde_json::from_str(&row)?);
            }
            if !rows.is_empty() {
                *start += rows.len();
                self.gone += rows.len();
                return Ok(Some(Rows { table: (*name).to_owned(), rows }));
            }
            (*table, *start) = (*table + 1, 0);
        }
        Ok(None)
    }

    /// Leaves it to the server to file a letter that went out, because the
    /// mail service does not have it in Sent yet. For that the server needs the
    /// letter, as the draft that it was. `None` if there is no such draft any
    /// more.
    pub fn unfile(&self, message_id: &str) -> Result<Option<String>> {
        let sql = "UPDATE drafts SET state = 'sending' FROM messages m
            WHERE m.id = ? AND m.account_id = drafts.account_id AND m.rfc_id = drafts.rfc_id RETURNING drafts.id";
        one(&self.store.db, sql, [message_id], |r| r.get(0))
    }

    /// The files that go out with drafts, as far as they are here.
    pub fn files(&self) -> Result<Vec<(String, PathBuf)>> {
        let sql = "SELECT value ->> 'id' FROM drafts, json_each(files) WHERE state <> 'sent'";
        let ids: Vec<String> = all(&self.store.db, sql, [], |r| r.get(0))?;
        let attached = ids.into_iter().filter(|id| id.starts_with("fil_"));
        Ok(attached.filter_map(|id| self.store.file(&id).ok().map(|path| (id, path))).collect())
    }

    /// How much of it all has gone, up to 1.
    pub fn share(&self) -> f64 {
        self.gone as f64 / self.all.max(1) as f64
    }

    /// Makes the store the copy of what the server has now.
    pub fn arrived(self, link: &Link) -> Result<Store> {
        let Moving { mut store, .. } = self;
        // Only who talks to the mail services has these. The mailboxes take
        // along what is known of where each message is.
        for table in ["wants", "refs", "written_to", "copies", "mailboxes", "numbers"] {
            store.db.execute(&format!("DELETE FROM {table}"), [])?;
        }
        device::begin(&store.db, link)?;
        device::doubt(&store.db)?;
        store.db.execute_batch("COMMIT")?;
        store.follows = true;
        store.expect_foreign_keys()?;
        Ok(store)
    }
}

/// The columns of a table that go along, in an order that is the same in every
/// store: some have got a column later than others.
fn columns(db: &Connection, table: &str) -> Result<Vec<String>> {
    let columns: Vec<String> = all(db, "SELECT name FROM pragma_table_info(?) ORDER BY name", [table], |r| r.get(0))?;
    Ok(columns.into_iter().filter(|column| !STAYS.contains(&(table, column))).collect())
}

/// SQL for the rows of a table after so many.
pub(super) fn every_row(db: &Connection, table: &str) -> Result<String> {
    let cells = columns(db, table)?.into_iter().map(|column| match (table, &*column) {
        // As they go, what they say is with the mail service only.
        ("messages", "lacking") => "EXISTS (SELECT 1 FROM locations WHERE message_id = messages.id)".into(),
        _ => column,
    });
    let order = if STAYS.contains(&(table, "row")) { "ORDER BY row" } else { "" };
    let cells = cells.collect::<Vec<_>>().join(", ");
    Ok(format!("SELECT json_array({cells}) FROM {table} {order} LIMIT -1 OFFSET ?"))
}
