//! Files on this machine: `files` has what came with letters, and `drafts`
//! what goes out with them. Everything outside the store names a file by its
//! id.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::Row;
use serde_json::Value;
use tempfile::{NamedTempFile, TempPath};

use super::{Store, mirror, one};
use crate::{DraftFile, Error, Result, ids, mime, now};

/// The largest file that a server takes from a device, in bytes. Few mail
/// services take larger ones.
pub const LARGEST_FILE: u64 = 50 << 20;
/// How long a file that belongs to no draft may still be on its way into one.
const ON_ITS_WAY: Duration = Duration::from_secs(3600);
/// How long a device may be away and still hear what its commands were
/// answered: 30 days, in milliseconds.
const REMEMBERED: i64 = 30 * 24 * 3_600_000;

impl Store {
    /// Copies a file into the store, for a draft to take along. What was
    /// attached is what is sent, whatever becomes of the file meanwhile.
    pub fn attach(&self, path: &Path) -> Result<DraftFile> {
        let refuse = |why: &dyn std::fmt::Display| Error::Refused(format!("cannot attach {}: {why}", path.display()));
        let name = path.file_name().filter(|_| path.is_file()).ok_or_else(|| refuse(&"it is no file"))?;
        // Now, and not once it is in a letter that the server refuses.
        if self.follows && path.metadata()?.len() > LARGEST_FILE {
            return Err(refuse(&"it is larger than the server takes, which is 50 MB"));
        }
        let id = ids::fresh("fil");
        let folder = self.dir.join("drafts").join(&id);
        fs::create_dir(&folder)?;
        let size = fs::copy(path, folder.join(name)).map_err(|error| refuse(&error))?;
        Ok(DraftFile { id, name: name.to_string_lossy().into_owned(), size: Some(size) })
    }

    /// Where a file is: one that came with a letter (`att_…`), or one that goes
    /// out with a draft (`fil_…`).
    pub fn file(&self, id: &str) -> Result<PathBuf> {
        let path = if id.starts_with("fil_") && ids::is_id(id) {
            let kept = fs::read_dir(self.dir.join("drafts").join(id)).ok();
            kept.and_then(|mut files| Some(files.next()?.ok()?.path()))
        } else {
            self.attachment(id)?.path.map(PathBuf::from)
        };
        path.filter(|path| path.is_file())
            .ok_or_else(|| Error::Refused(format!("the file {id} is not on this machine")))
    }

    /// An empty file, for what comes from another machine on its way to
    /// [`Store::keep_file`]. It is gone when nobody keeps it.
    pub fn blank_file(&self) -> Result<NamedTempFile> {
        Ok(NamedTempFile::new_in(self.dir.join("drafts"))?)
    }

    /// Keeps what came from another machine as the file with this id: one of a
    /// letter, whose name is known here, or one that goes out with a draft,
    /// which is called `name`.
    pub fn keep_file(&self, id: &str, name: &str, content: TempPath) -> Result<PathBuf> {
        let goes_out = id.starts_with("fil_") && ids::is_id(id);
        let path = if goes_out {
            let name = Some(mime::file_name(name)).filter(|name| !name.is_empty());
            self.dir.join("drafts").join(id).join(name.as_deref().unwrap_or("attachment"))
        } else {
            let sql = "SELECT message_id, position, name FROM attachments WHERE id = ?";
            let place = |r: &Row| Ok(self.place(&r.get::<_, String>(0)?, r.get(1)?, &r.get::<_, String>(2)?));
            one(&self.db, sql, [id], place)?.ok_or_else(|| Error::NotFound(id.to_owned()))?
        };
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        content.persist(&path).map_err(|failed| failed.error)?;
        if !goes_out {
            mark_received(&path);
            self.db.execute("UPDATE attachments SET here = 1 WHERE id = ?", [id])?;
        }
        Ok(path)
    }

    /// What a file is called that came with a letter or goes out with a draft.
    pub fn file_name(&self, id: &str) -> Result<String> {
        let sql = "SELECT name FROM attachments WHERE id = ?1
            UNION ALL SELECT value ->> 'name' FROM drafts, json_each(files) WHERE value ->> 'id' = ?1";
        one(&self.db, sql, [id], |r| r.get(0))?.ok_or_else(|| Error::NotFound(id.to_owned()))
    }

    /// Where the file of a letter is, or would be if it were here. Each has a
    /// folder of its own: two may have one name.
    pub(super) fn place(&self, message_id: &str, position: usize, name: &str) -> PathBuf {
        self.files_of(message_id).join(position.to_string()).join(name)
    }

    /// Where the files of a message are kept.
    pub(super) fn files_of(&self, message_id: &str) -> PathBuf {
        self.dir.join("files").join(message_id)
    }

    /// Where a draft is kept as the bytes that go to the server.
    pub fn letter_of(&self, draft_id: &str) -> PathBuf {
        self.dir.join("drafts").join(format!("{draft_id}.eml"))
    }

    /// Deletes the store and everything in it. Whoever else has it open has to
    /// let go of it first: Windows deletes no file that is open.
    pub fn erase(self) -> Result<()> {
        let dir = self.dir.clone();
        drop(self);
        for name in ["lihua.db", "lihua.db-wal", "lihua.db-shm", "drafts", "faces", "files", "outbox"] {
            let path = dir.join(name);
            let gone = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
            gone.or_else(|error| if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(error) })?;
        }
        Ok(())
    }

    /// Deletes what nobody needs any more, and what was written before
    /// `keeps_since` where that is not to stay.
    pub fn tidy(&mut self, keeps_since: Option<i64>) -> Result<()> {
        if self.db.table_exists(None, "carried")? {
            // The answers repeat what was written.
            let remembers = keeps_since.unwrap_or_default().max(now() - REMEMBERED);
            self.db.execute("DELETE FROM carried WHERE at < ?", [remembers])?;
        }
        if let Some(before) = keeps_since {
            self.forget_words(before)?;
        }
        self.clear_files()
    }

    /// Deletes the files that no letter and no draft has any more.
    pub(super) fn clear_files(&self) -> Result<()> {
        let mut letters = self.db.prepare("SELECT 1 FROM messages WHERE id = ?")?;
        for folder in fs::read_dir(self.dir.join("files")).into_iter().flatten().flatten() {
            if !letters.exists([folder.file_name().to_string_lossy()])? {
                fs::remove_dir_all(folder.path())?;
            }
        }
        // On a device an order may still have to take them along.
        let (sent, queued) = if self.follows {
            ("state = 'sent'", "UNION ALL SELECT 1 FROM queue WHERE instr(command, ?1)")
        } else {
            ("state = 'sent' AND rfc_id IS NOT NULL", "")
        };
        let mut drafts = self.db.prepare(&format!(
            "SELECT 1 FROM drafts WHERE NOT ({sent})
               AND (id = ?1 OR EXISTS (SELECT 1 FROM json_each(files) WHERE value ->> 'id' = ?1)) {queued}"
        ))?;
        for file in fs::read_dir(self.dir.join("drafts")).into_iter().flatten().flatten() {
            let path = file.path();
            let on_its_way = file.metadata()?.modified()?.elapsed().is_ok_and(|age| age < ON_ITS_WAY);
            if on_its_way || drafts.exists([path.file_stem().unwrap_or_default().to_string_lossy()])? {
                continue;
            }
            if path.is_dir() { fs::remove_dir_all(path)? } else { fs::remove_file(path)? }
        }
        Ok(())
    }
}

/// Whether a file that a server tells of stays among the files here. A server
/// may be anybody's, and its word is no way to the rest of this machine.
pub(super) fn stays_inside(attachment: &mirror::Row) -> bool {
    let text = |field: &str| attachment.get(field).and_then(Value::as_str);
    text("message_id").is_some_and(ids::is_id) && text("name").is_some_and(|name| mime::file_name(name) == name)
}

/// Tells the system where the file came from, so that it asks before running a
/// program that came by mail, as it does with a download.
pub(super) fn mark_received(path: &Path) {
    #[cfg(target_os = "macos")]
    let _ = xattr::set(path, "com.apple.quarantine", format!("0081;{:x};Lihua;", now() / 1000).as_bytes());
    #[cfg(windows)]
    let _ = fs::write(format!("{}:Zone.Identifier", path.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = path;
}
