//! Drafts lie at the mail services as well, for the user's other mail programs,
//! and what is begun there can be gone on with here. Of each there is one copy.

use rusqlite::{Row, params};

use super::{
    Actor, By, Store, Write, all,
    drafts::{self, passed_over},
    one, to_json,
};
use crate::{
    Draft, DraftKind, Result,
    body::Document,
    mime::Incoming,
    subject::{self, Prefix},
};

/// How long a draft rests after a change before it is copied, for its author may
/// still be writing. In milliseconds.
const REST: i64 = 10_000;

/// Of a draft `d`, whether it belongs there: it has not left and may still do so.
/// What says to an organizer who comes is a form, and none.
macro_rules! is_shared {
    () => {
        concat!("(d.state IN ('editing', 'waiting', 'failed') AND d.answer IS NULL AND NOT ", passed_over!(), ")")
    };
}

/// A draft as it lies at the mail service.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftCopy {
    id: i64,
    pub draft_id: String,
    /// The version that it is a copy of.
    pub version: String,
    pub rfc_id: String,
    /// `None` until it is seen there.
    pub uid: Option<u32>,
}

fn read(row: &Row) -> rusqlite::Result<DraftCopy> {
    let is_placed = row.get::<_, Option<i64>>("mailbox_id")?.is_some();
    Ok(DraftCopy {
        id: row.get("id")?,
        draft_id: row.get("draft_id")?,
        version: row.get("version")?,
        rfc_id: row.get("rfc_id")?,
        uid: if is_placed { row.get("uid")? } else { None },
    })
}

impl Store {
    /// What is known to lie at the mail service of an account, the oldest first.
    pub fn copies(&self, account_id: &str) -> Result<Vec<DraftCopy>> {
        all(&self.db, "SELECT * FROM copies WHERE account_id = ? ORDER BY id", [account_id], read)
    }

    /// The drafts of an account that are not there as they are now, each with when
    /// they may go there. Those that take large files along rest for longer.
    pub fn uncopied(&self, account_id: &str) -> Result<Vec<(Draft, i64)>> {
        let sql = concat!(
            "SELECT d.*, d.updated_at + ?2 + (ifnull((SELECT sum(value ->> 'size') FROM json_each(d.files)), 0)
                + ifnull((SELECT sum(size) FROM attachments
                    WHERE d.kind = 'forward' AND message_id = d.message_id), 0)) / 256 AS ripe
             FROM drafts d WHERE account_id = ?1 AND ",
            is_shared!(),
            " AND NOT EXISTS (SELECT 1 FROM copies c
                WHERE c.draft_id = d.id AND c.account_id = d.account_id AND c.version = d.version)
              ORDER BY ripe"
        );
        all(&self.db, sql, params![account_id, REST], |r| Ok((drafts::read(r)?, r.get("ripe")?)))
    }

    /// The copies that are to go: of drafts that have left or were thrown away, and
    /// of what a newer one there says.
    pub fn stale_copies(&self, account_id: &str) -> Result<Vec<DraftCopy>> {
        let sql = concat!(
            "SELECT c.* FROM copies c
             LEFT JOIN drafts d ON d.id = c.draft_id AND d.account_id = c.account_id AND ",
            is_shared!(),
            " WHERE c.account_id = ? AND c.mailbox_id IS NOT NULL AND (d.id IS NULL
                OR c.version <> d.version AND EXISTS (SELECT 1 FROM copies n
                  WHERE n.draft_id = d.id AND n.account_id = d.account_id AND n.version = d.version
                    AND n.mailbox_id IS NOT NULL))"
        );
        all(&self.db, sql, [account_id], read)
    }

    /// A draft as the message that goes there. It counts as being there from now
    /// on, for nobody hears whether it arrived if the connection breaks.
    pub fn copy(&mut self, draft: &Draft) -> Result<(DraftCopy, Vec<u8>)> {
        let mail = self.composed(draft, true)?;
        let sql = "INSERT INTO copies (account_id, draft_id, version, rfc_id) VALUES (?1, ?2, ?3, ?4) RETURNING *";
        let values = params![draft.account_id, draft.id, draft.version, mail.rfc_id];
        Ok((self.db.query_row(sql, values, read)?, mail.raw))
    }

    /// Notes in which mailbox a copy is, and its uid there.
    pub fn copy_is_at(&mut self, copy: &DraftCopy, (mailbox, uid): (i64, u32)) -> Result<()> {
        self.db.execute("UPDATE copies SET mailbox_id = ?2, uid = ?3 WHERE id = ?1", params![copy.id, mailbox, uid])?;
        Ok(())
    }

    /// Forgets copies that are not there, or not any more.
    pub fn forget_copies(&mut self, copies: &[DraftCopy]) -> Result<()> {
        self.write(|tx| {
            for copy in copies {
                tx.execute("DELETE FROM copies WHERE id = ?", [copy.id])?;
            }
            Ok(())
        })
    }

    /// Follows what was thrown away or sent somewhere else. A draft that was
    /// changed here since then stays.
    pub fn copies_gone(&mut self, copies: &[DraftCopy]) -> Result<()> {
        self.write(|tx| {
            for copy in copies {
                let sql = concat!("DELETE FROM drafts AS d WHERE id = ? AND version = ? AND ", is_shared!());
                // One that nobody has seen there never arrived.
                if copy.uid.is_some() {
                    tx.execute(sql, [&copy.draft_id, &copy.version])?;
                }
                tx.execute("DELETE FROM copies WHERE id = ?", [copy.id])?;
            }
            Ok(())
        })
    }

    /// The last of these messages that is here.
    pub fn last_of(&self, account_id: &str, rfc_ids: &[String]) -> Result<Option<String>> {
        let sql = "SELECT m.id FROM json_each(?2) r JOIN messages m ON m.account_id = ?1 AND m.rfc_id = r.value
            ORDER BY r.key DESC LIMIT 1";
        one(&self.db, sql, params![account_id, to_json(&rfc_ids)?], |r| r.get(0))
    }

    /// Takes in a draft that another mail program has put at the mail service: as
    /// what has become of the one that lay there as `over` or, if somebody has
    /// changed that here meanwhile, as one more.
    pub fn take_in(
        &mut self,
        account_id: &str,
        (mailbox, uid): (i64, u32),
        mail: &Incoming,
        over: Option<&DraftCopy>,
    ) -> Result<()> {
        let account = self.account(account_id)?;
        let known = over.and_then(|copy| self.draft(&copy.draft_id).ok().filter(|draft| draft.version == copy.version));
        let answered = match &known {
            Some(draft) => draft.message_id.clone(),
            None => self.last_of(account_id, &mail.references)?,
        };
        let answered = answered.map(|id| self.message(&id)).transpose()?;

        let page = mail.html.as_deref().map(Document::from_html).filter(|page| !page.is_empty());
        let mut page = page.unwrap_or_else(|| Document::from_text(&[&*mail.text, &*mail.history].join("\n\n")));
        let shown = page.pictures();
        // The app shows both of them under what is written, and a letter gets them
        // as it goes out. Some programs sign under the quote.
        let picked = known.as_ref().and_then(|draft| draft.signature.clone());
        let usual = picked.as_ref().unwrap_or(&account.signature);
        let mut signatures = self.signatures()?;
        signatures.sort_by_key(|signature| signature.id != *usual);
        let unsign =
            |page: &mut Document| signatures.iter().find(|it| page.unsign(it.document())).map(|it| it.id.clone());
        let above = unsign(&mut page);
        let quotes = answered.as_ref().is_some_and(|message| page.unquote(message));
        let signature = match unsign(&mut page).or(above) {
            Some(id) if id != *usual => Some(id),
            // Somebody has taken it off there.
            None if known.is_some() && signatures.first().is_some_and(|it| it.id == *usual) => Some(String::new()),
            _ => picked,
        };
        let answered = answered.filter(|_| quotes);

        let passes_on = subject::read(&mail.subject).0 == Some(Prefix::Forward)
            || known.as_ref().is_some_and(|draft| draft.kind == DraftKind::Forward);
        let kind = match () {
            _ if passes_on && quotes => DraftKind::Forward,
            _ if !passes_on && (quotes || !mail.references.is_empty()) => DraftKind::Reply,
            _ => DraftKind::New,
        };
        // The pictures in the quote are none of its files.
        let left = page.pictures();
        let is_quoted = |id: &String| shown.contains(id) && !left.contains(id);
        let files = mail.files.iter().filter(|file| !file.content_id.as_ref().is_some_and(is_quoted));
        let files = files.map(|file| Ok((file.content_id.as_deref(), self.take_file(&file.name, &file.data)?)));
        let files = files.collect::<Result<Vec<_>>>()?;
        let named = |id: &str| files.iter().find(|(known, _)| *known == Some(id)).map(|(_, file)| file.id.clone());
        let from = account.addresses().find(|address| **address == mail.from.address).unwrap_or(&account.email);
        let write = Write {
            account_id: account_id.to_owned(),
            kind,
            message_id: answered.as_ref().map(|message| message.id.clone()),
            from: from.clone(),
            to: mail.to.clone(),
            cc: mail.cc.clone(),
            bcc: mail.bcc.clone(),
            subject: mail.subject.clone(),
            body: page.markdown(named),
            files: files.into_iter().map(|(_, file)| file).collect(),
            signature,
            answer: None,
            remind_at: known.as_ref().and_then(|draft| draft.remind_at),
        };
        let by = By { at: mail.date, ..By::now(&Actor::User) };
        self.write(|tx| {
            let draft = drafts::write(tx, &by, known.as_ref().map(|draft| &*draft.version), &write, None)?;
            // With what it answers left among its words, it still belongs to that.
            let refs = if quotes { "[]".to_owned() } else { to_json(&mail.references)? };
            tx.execute(
                "UPDATE drafts SET kind = ?2, message_id = ?3, refs = ?4, thread_id = coalesce(
                   (SELECT thread_id FROM messages WHERE id = ?3),
                   (SELECT r.thread_id FROM json_each(?4) j JOIN refs r ON r.account_id = ?5 AND r.rfc_id = j.value
                    ORDER BY j.key DESC LIMIT 1))
                 WHERE id = ?1",
                params![draft.id, write.kind, write.message_id, refs, account_id],
            )?;
            tx.execute("DELETE FROM copies WHERE id = ?", [over.map(|copy| copy.id)])?;
            tx.execute(
                "INSERT INTO copies (account_id, draft_id, version, rfc_id, mailbox_id, uid)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![account_id, draft.id, draft.version, mail.rfc_id, mailbox, uid],
            )?;
            Ok(())
        })
    }
}
