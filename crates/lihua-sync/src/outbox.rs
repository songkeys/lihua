//! Mail on its way out.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use lihua_core::{Account, Problem, Server, compose::Outgoing};
use tokio::time::sleep;

use crate::{
    Event, Shared,
    account::password,
    net::{Error, Result},
    smtp::{Failure, Smtp},
};

/// How long a server may take to put a message that went out into Sent. Many
/// do that by themselves, and then Lihua must not do it again.
pub const FILING: Duration = Duration::from_secs(5);

/// Sends an account's drafts whose time has come, one after the other. True
/// when there is something to put into the server's Sent mailbox.
pub async fn send_due(shared: &Shared, account: &Account) -> Result<bool> {
    let mut to_file = false;
    loop {
        let due = shared.store().due_drafts(lihua_core::now())?;
        let Some(draft) = due.into_iter().find(|draft| draft.account_id == account.id) else { return Ok(to_file) };
        if !shared.store().take_draft(&draft.id)? {
            continue;
        }
        match send(shared, account, &draft.id).await {
            Ok(mail) => {
                let arrived = shared.store().draft_sent(&draft.id, &mail.raw)?;
                if account.server.as_ref().is_some_and(|server| !server.keeps_sent) {
                    let folder = folder(shared.store().dir(), &account.id);
                    keep(&folder, &arrived.message_id, &mail.raw).map_err(lihua_core::Error::Io)?;
                    to_file = true;
                }
                shared.tell(Event::Sent { draft_id: draft.id, thread_id: arrived.thread_id });
            }
            Err(failure) => {
                let error = match &failure {
                    Failure::NotSent(error) | Failure::Unsure(error) => Problem::from(error),
                };
                match failure {
                    Failure::NotSent(_) => shared.store().draft_failed(&draft.id, &error)?,
                    Failure::Unsure(_) => shared.store().draft_unsure(&draft.id, &error)?,
                }
                shared.tell(Event::NotSent { draft_id: draft.id, error });
            }
        }
        shared.tell(Event::Changed);
    }
}

async fn send(shared: &Shared, account: &Account, draft_id: &str) -> Result<Outgoing, Failure> {
    let mail = shared.store().compose(draft_id).map_err(|e| Failure::NotSent(e.into()))?;
    // An account without a server is part of the sample mailbox: its mail
    // goes no further than this machine.
    if let Some(server) = &account.server {
        let password = password(&account.id).await.map_err(Failure::NotSent)?;
        let smtp = connect(server, &password).await.map_err(Failure::NotSent)?;
        smtp.send(&mail).await?;
    }
    Ok(mail)
}

/// Connects, with some patience: a machine that has just woken up, often to
/// send what was planned for the morning, takes a while to be online.
async fn connect(server: &Server, password: &str) -> Result<Smtp> {
    for pause in [3, 10] {
        match Smtp::connect(server, password).await {
            Err(Error::Unknown(_) | Error::Unreachable(..) | Error::Lost(..)) => {
                sleep(Duration::from_secs(pause)).await
            }
            other => return other,
        }
    }
    Smtp::connect(server, password).await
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
