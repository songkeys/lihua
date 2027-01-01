//! Lihua's engine. The app, the `lihua` command and the MCP server are three
//! faces of this crate: they share one SQLite database, and every change goes
//! through [`Store`], which writes the activity log, holds agents to what they
//! may do and queues the work for the mail server.

#[cfg(target_os = "android")]
pub mod android;
pub mod body;
pub mod classify;
pub mod compose;
pub mod ids;
mod meeting;
pub mod mime;
pub mod model;
pub mod notice;
pub mod outside;
pub mod page;
pub mod paper;
pub mod sample;
pub mod store;
pub mod subject;
pub mod when;

pub use model::*;
pub use store::Store;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Refused(String),
    #[error("nothing here is called {0}")]
    NotFound(String),
    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Now, in milliseconds since 1970, as every time in the store is kept.
pub fn now() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}
