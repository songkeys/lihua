//! What the user ends their letters with. A signature goes from one machine to
//! another with its pictures in it, and on each of them they are files like
//! those of a draft.

use std::fs;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{Actor, By, Command, Store, all, json, to_json};
use crate::{Account, Draft, DraftFile, Error, Result, Signature, ids};

/// How large its pictures may be together, in bytes: every letter carries them.
const MOST: u64 = 1 << 20;

/// A picture of a signature, with what is in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carried {
    #[serde(flatten)]
    file: DraftFile,
    /// As base 64.
    data: String,
}

impl Store {
    /// The user's signatures, the oldest first. Their pictures are here then.
    pub fn signatures(&self) -> Result<Vec<Signature>> {
        let sql = "SELECT * FROM signatures ORDER BY made_at, id";
        let found: Vec<(Signature, Vec<Carried>)> = all(&self.db, sql, [], |r| {
            let pictures: Vec<Carried> = json(r, "files")?;
            let files = pictures.iter().map(|it| it.file.clone()).collect();
            Ok((Signature { id: r.get("id")?, body: r.get("body")?, html: r.get("html")?, files }, pictures))
        })?;
        for Carried { file, data } in found.iter().flat_map(|(_, pictures)| pictures) {
            if self.file(&file.id).is_err() {
                self.put_file(&file.id, &file.name, &STANDARD.decode(data).unwrap_or_default())?;
            }
        }
        Ok(found.into_iter().map(|(signature, _)| signature).collect())
    }

    /// What a draft ends with: what was picked for it, or what its account has.
    pub(super) fn signature_of(&self, draft: &Draft, account: &Account) -> Result<Option<Signature>> {
        let id = draft.signature.as_ref().unwrap_or(&account.signature);
        Ok(self.signatures()?.into_iter().find(|signature| signature.id == *id))
    }

    /// Writes a new signature, or over the one with this `id`, as Markdown or as
    /// the user's own `html`. It takes those of the `files` along that it shows.
    /// Gives its id.
    pub fn sign_with(&mut self, id: Option<String>, body: &str, html: bool, files: Vec<DraftFile>) -> Result<String> {
        let (body, mut files) = if html { self.apart(body, files)? } else { (body.to_owned(), files) };
        files.retain(|file| body.contains(&file.id));
        if files.iter().filter_map(|file| file.size).sum::<u64>() > MOST {
            let why = "every letter carries the pictures of a signature, so they may have 1 MB together at most";
            return Err(Error::Refused(why.into()));
        }
        let with_data = |file: DraftFile| Ok(Carried { data: STANDARD.encode(fs::read(self.file(&file.id)?)?), file });
        let files = files.into_iter().map(with_data).collect::<Result<_>>()?;
        self.order(&Actor::User, Command::WriteSignature { id, body, html, files })
    }

    /// A page and its files, with the pictures that are written into it among
    /// those. Few mail programs show one there, and nobody finds their way in a
    /// page that is full of them.
    fn apart(&self, page: &str, mut files: Vec<DraftFile>) -> Result<(String, Vec<DraftFile>)> {
        const WRITTEN: &str = "data:image/";
        let mut parts = page.split(WRITTEN);
        let mut page = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let (picture, rest) = part.split_at(part.find(['"', '\'', ')', '>']).unwrap_or(part.len()));
            let read = picture.split_once(";base64,").and_then(|(kind, data)| {
                let data: String = data.split_whitespace().collect();
                Some((kind.split([';', '+']).next()?, STANDARD.decode(data).ok()?))
            });
            if let Some((kind, data)) = read {
                let file = self.take_file(&format!("picture.{kind}"), &data)?;
                page.extend(["cid:", &file.id, rest]);
                files.push(file);
            } else {
                page.extend([WRITTEN, part]);
            }
        }
        Ok((page, files))
    }
}

/// Writes one, and gives its id. As long as there is no other, all accounts have
/// it from now on.
pub(super) fn write(
    db: &Connection,
    by: &By,
    id: Option<&str>,
    body: &str,
    html: bool,
    files: &[Carried],
) -> Result<String> {
    if body.trim().is_empty() {
        return Err(Error::Refused("this signature is empty".into()));
    }
    let id = id.map_or_else(|| ids::derived("sig", &[&by.id]), str::to_owned);
    let is_first = !db.prepare("SELECT 1 FROM signatures")?.exists([])?;
    db.execute(
        "INSERT INTO signatures (id, made_at, body, html, files) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (id) DO UPDATE SET body = ?3, html = ?4, files = ?5",
        params![id, by.at, body.trim(), html, to_json(&files)?],
    )?;
    if is_first {
        db.execute("UPDATE accounts SET signature = ?", [&id])?;
    }
    Ok(id)
}

/// Deletes one. What was to end with it ends with none.
pub(super) fn remove(db: &Connection, id: &str) -> Result<()> {
    db.execute("DELETE FROM signatures WHERE id = ?", [id])?;
    Ok(())
}
