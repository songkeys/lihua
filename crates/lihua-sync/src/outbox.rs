//! Mail on its way out.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use lihua_core::{Account, Problem, mime};

use crate::{
    Event, Shared,
    account::password,
    net::{Error, Result},
    smtp::{Failure, Smtp},
};

/// How long a server may take to put a message that went out into Sent. Many
/// do that by themselves, and then Lihua must not do it again.
pub const FILING: Duration = Duration::from_secs(5);

/// What a letter goes out as. It stays with the draft's files until it is
/// filed.
const LETTER: &str = "letter.eml";

/// Goes on where an earlier run stopped. Call it when no other process sends.
pub fn recover(shared: &Shared) -> lihua_core::Result<()> {
    shared.store().recover_drafts()?;
    let unfiled = shared.store().unfiled_drafts()?;
    for draft in unfiled {
        let account = shared.store().account(&draft.account_id)?;
        file(shared, &account, draft.id);
    }
    Ok(())
}

/// Sends an account's drafts whose time has come, one after the other. True
/// when there is something to put into the server's Sent mailbox.
pub async fn send_due(shared: &Shared, account: &Account) -> Result<bool> {
    let is_due = || -> Result<bool> {
        let due = shared.store().due_drafts(lihua_core::now())?;
        Ok(due.iter().any(|draft| draft.account_id == account.id))
    };
    let take = || shared.store().take_draft(&account.id, lihua_core::now());
    let mut to_file = false;
    while is_due()? {
        // Until there is a connection they stay in the queue, where the user
        // can take them back.
        let mut smtp = match connect(account).await {
            Ok(smtp) => smtp,
            Err(error) => {
                // What keeps one from leaving keeps them all. A server may
                // lock an account after many wrong passwords.
                let failure = Failure::from(error);
                while let Some(draft) = take()? {
                    not_sent(shared, draft.id, &failure)?;
                }
                break;
            }
        };
        let Some(draft) = take()? else { break };
        match send(shared, smtp.as_mut(), &draft.id).await {
            Ok(()) => {
                // That much is certain, whatever becomes of the copy.
                shared.store().draft_sent(&draft.id)?;
                to_file |= file(shared, account, draft.id);
                if let Some(smtp) = smtp {
                    smtp.quit().await;
                }
            }
            Err(failure) => not_sent(shared, draft.id, &failure)?,
        }
    }
    Ok(to_file)
}

/// The connection for one letter. An account without a server is part of the
/// sample mailbox: its mail goes no further than this machine.
async fn connect(account: &Account) -> Result<Option<Smtp>> {
    let Some(server) = &account.server else { return Ok(None) };
    Ok(Some(Smtp::connect(server, &password(&account.id).await?).await?))
}

async fn send(shared: &Shared, smtp: Option<&mut Smtp>, draft_id: &str) -> Result<(), Failure> {
    let mail = shared.store().compose(draft_id).map_err(Error::Store)?;
    let files = shared.store().files_of(draft_id);
    let kept = fs::create_dir_all(&files).and_then(|()| fs::write(files.join(LETTER), &mail.raw));
    kept.map_err(|error| Error::Store(error.into()))?;
    if let Some(smtp) = smtp {
        smtp.send(&mail).await?;
    }
    Ok(())
}

/// Files a letter that went out: in its conversation, and, if the server
/// leaves that to its clients, for the server's Sent mailbox. Then it is true.
/// What cannot be filed now is tried again when Lihua starts the next time.
fn file(shared: &Shared, account: &Account, draft_id: String) -> bool {
    let ours = account.server.as_ref().is_some_and(|server| !server.keeps_sent);
    let filed = || -> lihua_core::Result<String> {
        let raw = fs::read(shared.store().files_of(&draft_id).join(LETTER))?;
        let mail = mime::read(&raw, lihua_core::now(), false)
            .ok_or_else(|| lihua_core::Error::Refused("it cannot be read".into()))?;
        if ours {
            keep(&folder(shared.store().dir(), &account.id), &mail.id(&account.id), &raw)?;
        }
        Ok(shared.store().file_draft(&draft_id, &mail)?.thread_id)
    };
    match filed() {
        Ok(thread_id) => shared.tell(Event::Sent { draft_id, thread_id }),
        Err(error) => eprintln!("lihua-sync: a letter that was sent is not filed: {error}"),
    }
    shared.tell(Event::Changed);
    ours
}

/// Notes why a letter did not go out.
fn not_sent(shared: &Shared, draft_id: String, failure: &Failure) -> Result<()> {
    let (Failure::Waits(error) | Failure::NotSent(error) | Failure::Unsure(error)) = failure;
    let error = Problem::from(error);
    match failure {
        Failure::Waits(_) => shared.store().draft_waits(&draft_id, &error)?,
        Failure::NotSent(_) => shared.store().draft_failed(&draft_id, &error)?,
        Failure::Unsure(_) => shared.store().draft_unsure(&draft_id, &error)?,
    }
    // One that waits needs nobody to see to it.
    if !matches!(failure, Failure::Waits(_)) {
        shared.tell(Event::NotSent { draft_id, error });
    }
    shared.tell(Event::Changed);
    Ok(())
}

/// Where sent mail waits until it is in the server's Sent mailbox.
pub fn folder(dir: &Path, account_id: &str) -> PathBuf {
    dir.join("outbox").join(account_id)
}

fn keep(folder: &Path, message_id: &str, raw: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    // Under another name until it is whole.
    let part = folder.join(format!("{message_id}.part"));
    fs::write(&part, raw)?;
    fs::rename(part, folder.join(format!("{message_id}.eml")))
}

/// The sent messages whose time has come to be filed: their ids, and where
/// they are.
pub fn to_file(dir: &Path, account_id: &str) -> Vec<(String, PathBuf)> {
    let Ok(files) = fs::read_dir(folder(dir, account_id)) else { return vec![] };
    let ripe = files.flatten().filter(|file| {
        let written = file.metadata().and_then(|about| about.modified());
        written.is_ok_and(|at| at.elapsed().is_ok_and(|age| age >= FILING))
    });
    let files = ripe.map(|file| file.path()).filter(|path| path.extension().is_some_and(|e| e == "eml"));
    files.filter_map(|path| Some((path.file_stem()?.to_str()?.to_owned(), path))).collect()
}
