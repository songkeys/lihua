//! Files on this machine: `files` has what came with letters, `drafts` what goes
//! out with them, and `pictures` what letters have from the web and somebody
//! looked at. Everything outside the store names a file by its id.

use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Cursor, ErrorKind, Read, Seek, Write as _},
    iter,
    path::{Path, PathBuf},
    time::Duration,
};

use exif::{In, Tag};
use rusqlite::Row;
use tempfile::{NamedTempFile, TempPath};

use super::{Store, one};
use crate::{DraftFile, Error, Result, ids, mime, now};

/// The largest file that a server takes from a device, in bytes. Few mail
/// services take larger ones.
pub const LARGEST_FILE: u64 = 50 << 20;
/// The widest and the highest that a picture is at first in the text of a letter:
/// about as wide as its lines.
const AT_FIRST: f64 = 560.0;
/// How long a file that belongs to no draft may still be on its way into one.
const ON_ITS_WAY: Duration = Duration::from_secs(3600);
/// How long a picture from the web stays that somebody looked at.
const LOOKED_AT: Duration = Duration::from_secs(24 * 3600);
/// How long a device may be away and still hear what its commands were
/// answered: 30 days, in milliseconds.
const REMEMBERED: i64 = 30 * 24 * 3_600_000;

/// Copies a file into a folder, under its own name or the next one that is free
/// there, and says where it is. The system goes on knowing that it came by mail.
pub fn copy_into(folder: &Path, file: &Path) -> Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let folder = fs::canonicalize(folder)?;
    let (name, stem, end) = (file.file_name(), file.file_stem(), file.extension());
    let end = end.map(|end| format!(".{}", end.display())).unwrap_or_default();
    let others = (2..).map(|n| folder.join(format!("{} {n}{end}", stem.unwrap_or_default().display())));
    let mut places = iter::once(folder.join(name.unwrap_or_default())).chain(others);
    // Whoever makes the file there has the name. Agents save several at once.
    let place = loop {
        let place = places.next().expect("numbers do not run out");
        match File::create_new(&place) {
            Ok(_) => break place,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    };
    fs::copy(file, &place)?;
    Ok(place)
}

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
        let copy = folder.join(name);
        let size = fs::copy(path, &copy).map_err(|error| refuse(&error))?;
        let picture = drawn_at_first(BufReader::new(File::open(copy)?));
        Ok(DraftFile { id, name: name.to_string_lossy().into_owned(), size: Some(size), picture })
    }

    /// Keeps what is in a file, for a draft to take it along.
    pub(super) fn take_file(&self, name: &str, data: &[u8]) -> Result<DraftFile> {
        let id = ids::fresh("fil");
        self.put_file(&id, name, data)?;
        Ok(DraftFile {
            id,
            name: name.to_owned(),
            size: Some(data.len() as u64),
            picture: drawn_at_first(Cursor::new(data)),
        })
    }

    pub(super) fn put_file(&self, id: &str, name: &str, data: &[u8]) -> Result<()> {
        let mut blank = self.blank_file()?;
        blank.write_all(data)?;
        self.keep_file(id, name, blank.into_temp_path())?;
        Ok(())
    }

    /// Where a file is: one that came with a letter (`att_…`), one that goes out
    /// with a draft (`fil_…`), or a picture from the web (`pic_…`).
    pub fn file(&self, id: &str) -> Result<PathBuf> {
        let only = |folder: &str| Some(fs::read_dir(self.dir.join(folder).join(id)).ok()?.next()?.ok()?.path());
        let path = match id.split_once('_') {
            Some(("fil", _)) if ids::is_id(id) => only("drafts"),
            Some(("pic", _)) if ids::is_id(id) => only("pictures"),
            _ => self.attachment(id)?.path.map(PathBuf::from),
        };
        path.filter(|path| path.is_file())
            .ok_or_else(|| Error::Refused(format!("the file {id} is not on this machine")))
    }

    /// An empty file, for what comes from another machine on its way to
    /// [`Store::keep_file`]. It is gone when nobody keeps it.
    pub fn blank_file(&self) -> Result<NamedTempFile> {
        Ok(NamedTempFile::new_in(self.dir.join("drafts"))?)
    }

    /// Takes a part of a file from another machine: one that goes out with a
    /// draft, or the letter that a draft (`drf_…`) went out as. The part is what
    /// comes after its first `from` bytes. Says how many of them all are here
    /// then, and the next part begins there. The last one completes it.
    pub fn take_part(&self, id: &str, name: &str, from: u64, size: u64, part: &[u8]) -> Result<u64> {
        let (is_file, is_letter) = (id.starts_with("fil_"), id.starts_with("drf_"));
        if !ids::is_id(id) || !is_file && !is_letter {
            return Err(Error::Refused(format!("{id:?} is not the id of a file")));
        }
        if is_file && size > LARGEST_FILE {
            return Err(Error::Refused(format!("{name} is larger than the server takes, which is 50 MB")));
        }
        if is_file && self.file(id).is_ok() || is_letter && self.letter_of(id).exists() {
            return Ok(size);
        }
        let path = self.dir.join("drafts").join(format!("{id}.part"));
        let mut file = File::options().create(true).append(true).open(&path)?;
        let here = file.metadata()?.len();
        if from != here {
            return Ok(here);
        }
        file.write_all(part)?;
        let here = here + part.len() as u64;
        if here >= size {
            file.sync_all()?;
            drop(file);
            if is_letter {
                fs::rename(path, self.letter_of(id))?;
            } else {
                self.keep_file(id, name, TempPath::try_from_path(path)?)?;
            }
        }
        Ok(here)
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

    /// The picture that a letter has from an address on the web, if somebody
    /// looked at it lately.
    pub fn picture(&self, address: &str) -> Option<DraftFile> {
        let id = ids::derived("pic", &[address]);
        let path = self.file(&id).ok()?;
        Some(DraftFile { id, name: path.file_name()?.to_string_lossy().into_owned(), size: None, picture: None })
    }

    /// Keeps such a picture for a while. It is called `name`.
    pub fn keep_picture(&self, address: &str, name: &str, picture: &[u8]) -> Result<DraftFile> {
        let id = ids::derived("pic", &[address]);
        let name = mime::file_name(name);
        let path = self.dir.join("pictures").join(&id).join(&name);
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        // Whole or not at all, since somebody may look for it meanwhile.
        let mut file = self.blank_file()?;
        file.write_all(picture)?;
        file.persist(&path).map_err(|failed| failed.error)?;
        mark_received(&path);
        Ok(DraftFile { id, name, size: None, picture: None })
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
        let folders = ["drafts", "faces", "files", "outbox", "pictures"];
        for name in ["lihua.db", "lihua.db-wal", "lihua.db-shm", "reminders.json"].into_iter().chain(folders) {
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
        if !self.follows {
            self.forget_readings()?;
        }
        self.clear_files()
    }

    /// Deletes the files that no letter, no draft and no signature has any more.
    pub(super) fn clear_files(&self) -> Result<()> {
        let mut letters = self.db.prepare("SELECT 1 FROM messages WHERE id = ?")?;
        for folder in fs::read_dir(self.dir.join("files")).into_iter().flatten().flatten() {
            if !letters.exists([folder.file_name().to_string_lossy()])? {
                fs::remove_dir_all(folder.path())?;
            }
        }
        // On a device an order may still have to take them along.
        let queued = if self.follows { "UNION ALL SELECT 1 FROM queue WHERE instr(command, ?1)" } else { "" };
        let mut drafts = self.db.prepare(&format!(
            "SELECT 1 FROM drafts WHERE state <> 'sent'
               AND (id = ?1 OR EXISTS (SELECT 1 FROM json_each(files) WHERE value ->> 'id' = ?1))
             UNION ALL SELECT 1 FROM signatures, json_each(files) WHERE value ->> 'id' = ?1 {queued}"
        ))?;
        for file in fs::read_dir(self.dir.join("drafts")).into_iter().flatten().flatten() {
            let path = file.path();
            let on_its_way = file.metadata()?.modified()?.elapsed().is_ok_and(|age| age < ON_ITS_WAY);
            if on_its_way || drafts.exists([path.file_stem().unwrap_or_default().to_string_lossy()])? {
                continue;
            }
            if path.is_dir() { fs::remove_dir_all(path)? } else { fs::remove_file(path)? }
        }
        for folder in fs::read_dir(self.dir.join("pictures")).into_iter().flatten().flatten() {
            if folder.metadata()?.modified()?.elapsed().is_ok_and(|age| age > LOOKED_AT) {
                fs::remove_dir_all(folder.path())?;
            }
        }
        Ok(())
    }
}

/// How wide and how high a letter shows a picture at first, if mail programs
/// show such files.
fn drawn_at_first(mut picture: impl BufRead + Seek) -> Option<(u32, u32)> {
    let size = imagesize::reader_size(&mut picture).ok()?;
    let (mut width, mut height) = (size.width as f64, size.height as f64);
    let (sharp, turned) = (is_sharp(&mut picture).ok()?, is_turned(&mut picture).ok()?);
    if turned {
        std::mem::swap(&mut width, &mut height);
    }
    let scale = (AT_FIRST / width.max(height)).min(if sharp { 0.5 } else { 1.0 });
    let drawn = |side: f64| (side * scale).round().max(1.0) as u32;
    Some((drawn(width), drawn(height)))
}

/// Whether a picture has two pixels to a point. A Mac with such a screen writes
/// into those that are taken of it how many there are to a metre.
fn is_sharp(mut picture: impl Read + Seek) -> io::Result<bool> {
    let mut head = vec![];
    picture.rewind()?;
    picture.take(64 << 10).read_to_end(&mut head)?;
    let density = head.windows(8).find_map(|bytes| bytes.strip_prefix(b"pHYs"));
    Ok(density.is_some_and(|density| u32::from_be_bytes(density.try_into().unwrap()) > 5600))
}

/// Whether a picture lies on its side in its file, as those of a phone that was
/// held upright do, and says so.
fn is_turned(mut picture: impl BufRead + Seek) -> io::Result<bool> {
    picture.rewind()?;
    let about = exif::Reader::new().read_from_container(&mut picture).ok();
    let way = about.and_then(|it| it.get_field(Tag::Orientation, In::PRIMARY)?.value.get_uint(0));
    Ok(way.is_some_and(|way| way > 4))
}

/// Whether a file that a server tells of stays among the files here. A server
/// may be anybody's, and its word is no way to the rest of this machine.
pub(super) fn stays_inside<'a>(attachment: impl Fn(&str) -> Option<&'a str>) -> bool {
    let named = |name: &str| mime::file_name(name) == name;
    attachment("message_id").is_some_and(ids::is_id) && attachment("name").is_some_and(named)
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
