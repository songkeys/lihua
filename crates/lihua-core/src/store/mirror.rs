//! What a server and its devices both have: all that the app shows, but for
//! words and files. It goes from one to the other row by row, as JSON.

use rusqlite::{Connection, params_from_iter, types::Value as Cell};
use serde_json::{Map, Value};

use super::one;
use crate::Result;

pub type Row = Map<String, Value>;

/// A sort of row that is mirrored.
pub(super) struct Kind {
    pub name: &'static str,
    pub table: &'static str,
    /// The column with the id it goes by.
    pub key: &'static str,
    /// What a device gets to know. There is a `*` after what is JSON already.
    columns: &'static str,
}

pub(super) const KINDS: [Kind; 10] = [
    Kind { name: "setting", table: "settings", key: "key", columns: "key value*" },
    Kind { name: "signature", table: "signatures", key: "id", columns: "id made_at body html files*" },
    Kind {
        name: "account",
        table: "accounts",
        key: "id",
        columns: "id position email name label color signature aliases* agent_level notify signs_in server* \
                  synced_at error* older_spam older_trash folders* labels refused*",
    },
    Kind { name: "agent", table: "agents", key: "name", columns: "name level first_seen last_seen" },
    Kind {
        name: "thread",
        table: "threads",
        key: "id",
        columns: "id account_id place gone later_until woken_at pinned folders* muted note* kind senders* \
                  recipients* address subject snippet date sort_at sent_at count unread has_attachments code \
                  meeting* priority",
    },
    Kind {
        name: "message",
        table: "messages",
        key: "id",
        columns: "id thread_id account_id from_name from_address recipients* subject date kind code snippet \
                  unsubscribe* meeting* unread pinned folders* outgoing news",
    },
    Kind {
        name: "attachment",
        table: "attachments",
        key: "id",
        columns: "id message_id position name mime size inline content_id",
    },
    Kind {
        name: "draft",
        table: "drafts",
        key: "id",
        columns: "id version account_id kind thread_id message_id from_address recipients* subject body files* \
                  signature answer state send_at remind_at agent reason feedback error* updated_at",
    },
    Kind {
        name: "person",
        table: "people",
        key: "address",
        columns: "address name received sent last_at standing kind",
    },
    Kind {
        name: "activity",
        table: "activity",
        key: "id",
        columns: "id batch at agent verb thread_id draft_id draft_kind address folder subject who reason before* \
                  after* undone",
    },
];

/// The kind called `name`. A newer server may tell of one nobody here knows.
pub(super) fn kind(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.name == name)
}

impl Kind {
    /// Its columns, each with whether it holds JSON.
    pub fn columns(&self) -> impl Iterator<Item = (&'static str, bool)> {
        self.columns.split_whitespace().map(|c| c.strip_suffix('*').map_or((c, false), |c| (c, true)))
    }

    /// SQL that makes JSON of a row. `of` stands before each column, such as
    /// `old.` in a trigger.
    pub fn json(&self, of: &str) -> String {
        let fields = self.columns().map(|(column, json)| {
            if json { format!("'{column}', json({of}{column})") } else { format!("'{column}', {of}{column}") }
        });
        format!("json_object({})", fields.collect::<Vec<_>>().join(", "))
    }

    /// What it is read from.
    pub fn source(&self) -> &'static str {
        if self.table == "accounts" { "accounts_now" } else { self.table }
    }
}

pub(super) fn find(db: &Connection, kind: &Kind, id: &str) -> Result<Option<Row>> {
    let sql = format!("SELECT {} FROM {} WHERE {} = ?", kind.json(""), kind.source(), kind.key);
    let row: Option<String> = one(db, &sql, [id], |r| r.get(0))?;
    Ok(row.map(|row| serde_json::from_str(&row)).transpose()?)
}

/// Makes a row what it is somewhere else, or deletes it if it is gone there.
/// What only this machine knows about it stays.
pub(super) fn put(db: &Connection, kind: &Kind, id: &str, now: Option<&Row>) -> Result<()> {
    let Kind { table, key, .. } = kind;
    let Some(now) = now else {
        db.prepare_cached(&format!("DELETE FROM {table} WHERE {key} = ?"))?.execute([id])?;
        return Ok(());
    };
    // An older server does not know all of the columns.
    let (columns, cells): (Vec<_>, Vec<_>) =
        kind.columns().filter_map(|(column, _)| Some((column, cell(now.get(column)?)))).unzip();
    let marks = vec!["?"; columns.len()].join(", ");
    let changes: Vec<_> = columns.iter().map(|column| format!("{column} = excluded.{column}")).collect();
    let sql = format!(
        "INSERT INTO {table} ({}) VALUES ({marks}) ON CONFLICT ({key}) DO UPDATE SET {}",
        columns.join(", "),
        changes.join(", ")
    );
    db.prepare_cached(&sql)?.execute(params_from_iter(cells))?;
    Ok(())
}

pub(super) fn cell(value: &Value) -> Cell {
    match value {
        Value::Null => Cell::Null,
        Value::Bool(yes) => Cell::Integer((*yes).into()),
        Value::Number(n) => n.as_i64().map(Cell::Integer).or_else(|| n.as_f64().map(Cell::Real)).unwrap_or(Cell::Null),
        Value::String(text) => Cell::Text(text.clone()),
        json => Cell::Text(json.to_string()),
    }
}
