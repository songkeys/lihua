//! Files on this machine: `files` has what came with letters, and `drafts`
//! what goes out with them. Everything outside the store names a file by its
//! id.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use super::Store;
use crate::{DraftFile, Error, Result, ids};

/// How long a file that belongs to no draft may still be on its way into one.
const ON_ITS_WAY: Duration = Duration::from_secs(3600);

impl Store {
    /// Copies a file into the store, for a draft to take along. What was
    /// attached is what is sent, whatever becomes of the file meanwhile.
    pub fn attach(&self, path: &Path) -> Result<DraftFile> {
        let refuse = |why: &dyn std::fmt::Display| Error::Refused(format!("cannot attach {}: {why}", path.display()));
        let name = path.file_name().filter(|_| path.is_file()).ok_or_else(|| refuse(&"it is no file"))?;
        let id = ids::fresh("fil");
        let folder = self.dir.join("drafts").join(&id);
        fs::create_dir(&folder)?;
        let size = fs::copy(path, folder.join(name)).map_err(|error| refuse(&error))?;
        Ok(DraftFile { id, name: name.to_string_lossy().into_owned(), size })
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

    /// Where the files of a message are kept, each in a folder with its position.
    pub fn files_of(&self, message_id: &str) -> PathBuf {
        self.dir.join("files").join(message_id)
    }

    /// Where a draft is kept as the bytes that go to the server.
    pub fn letter_of(&self, draft_id: &str) -> PathBuf {
        self.dir.join("drafts").join(format!("{draft_id}.eml"))
    }

    /// Deletes what no letter and no draft has any more.
    pub fn clear_files(&self) -> Result<()> {
        let mut letters = self.db.prepare("SELECT 1 FROM messages WHERE id = ?")?;
        for folder in fs::read_dir(self.dir.join("files")).into_iter().flatten().flatten() {
            if !letters.exists([folder.file_name().to_string_lossy()])? {
                fs::remove_dir_all(folder.path())?;
            }
        }
        let mut drafts = self.db.prepare(
            "SELECT 1 FROM drafts WHERE (state <> 'sent' OR rfc_id IS NULL)
               AND (id = ?1 OR EXISTS (SELECT 1 FROM json_each(files) WHERE value ->> 'id' = ?1))",
        )?;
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
