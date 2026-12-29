//! Mail on its way out.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use lihua_core::{Account, Draft, DraftKind, Event, Held, Problem, Server, compose::Outgoing, mime};
use tracing::error;

use crate::{
    Shared,
    download::download,
    microsoft::Client,
    net::{Error, Result},
    smtp::{Failure, Smtp},
};

/// How long a server may take to put a message that went out into Sent. Many
/// do that by themselves, and then Lihua must not do it again.
pub const FILING: Duration = Duration::from_secs(5);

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
        let mut carrier = match Carrier::call(shared, account).await {
            Ok(carrier) => carrier,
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
        match send(shared, &mut carrier, &draft).await {
            Ok(rfc_id) => {
                // That much is certain, whatever becomes of the copy.
                shared.store().draft_went_out(&draft.id, &rfc_id)?;
                to_file |= file(shared, account, draft.id);
                if let Carrier::Smtp(smtp) = carrier {
                    smtp.quit().await;
                }
            }
            Err(failure) => not_sent(shared, draft.id, &failure)?,
        }
    }
    Ok(to_file)
}

/// What takes one letter from here.
enum Carrier<'a> {
    Smtp(Box<Smtp>),
    Microsoft(Client<'a>),
    /// An account without a server is part of the sample mailbox: its mail goes no
    /// further than this machine.
    Nobody,
}

impl<'a> Carrier<'a> {
    async fn call(shared: &'a Shared, account: &'a Account) -> Result<Carrier<'a>> {
        let Some(server) = &account.server else { return Ok(Carrier::Nobody) };
        let password = shared.password(account).await?;
        Ok(match server {
            Server::Hosts(hosts) => Carrier::Smtp(Box::new(Smtp::connect(hosts, &password, &shared.machine).await?)),
            Server::Microsoft { .. } => Carrier::Microsoft(Client::sign_in(password, Some((shared, account))).await?),
        })
    }

    async fn take(&mut self, mail: &Outgoing) -> Result<(), Failure> {
        match self {
            Carrier::Smtp(smtp) => smtp.send(mail).await,
            Carrier::Microsoft(client) => client.deliver(mail).await,
            Carrier::Nobody => Ok(()),
        }
    }
}

/// Fetches the letter that this one answers or forwards, as far as it takes
/// something from it that is not here.
pub async fn take_along(shared: &Shared, draft: &Draft) -> Result<(), Failure> {
    let Some(id) = &draft.message_id else { return Ok(()) };
    let first = shared.store().message(id).map_err(Error::Store)?;
    let goes_on = draft.kind == DraftKind::Forward;
    let is_here = match goes_on {
        true => first.held == Held::Whole && first.attachments.iter().all(|file| file.path.is_some()),
        false => first.held != Held::Nothing,
    };
    if is_here {
        return Ok(());
    }
    match download(shared, vec![first]).await.map_err(Failure::from) {
        // An answer can do without what it quotes.
        Err(Failure::NotSent(_)) if !goes_on => Ok(()),
        fetched => fetched,
    }
}

/// Gives the Message-ID that the letter went out with.
async fn send(shared: &Shared, carrier: &mut Carrier<'_>, draft: &Draft) -> Result<String, Failure> {
    take_along(shared, draft).await?;
    let mail = shared.store().compose(&draft.id).map_err(Error::Store)?;
    // What goes out is what is filed afterwards.
    fs::write(shared.store().letter_of(&draft.id), &mail.raw).map_err(|error| Error::Store(error.into()))?;
    carrier.take(&mail).await?;
    Ok(mail.rfc_id)
}

/// Files a letter that went out: in its conversation, and, if the server
/// leaves that to its clients, for the server's Sent mailbox. Then it is true.
/// What cannot be filed now is tried again when Lihua starts the next time.
fn file(shared: &Shared, account: &Account, draft_id: String) -> bool {
    let ours = account.server.as_ref().is_some_and(|server| !server.keeps_sent());
    let filed = || -> lihua_core::Result<String> {
        let raw = fs::read(shared.store().letter_of(&draft_id))?;
        let mail = mime::read(&raw, lihua_core::now(), Held::Whole)
            .ok_or_else(|| lihua_core::Error::Refused("it cannot be read".into()))?;
        if ours {
            keep(&folder(shared.store().dir(), &account.id), &mail.id(&account.id), &raw)?;
        }
        Ok(shared.store().file_draft(&draft_id, &mail)?.thread_id)
    };
    match filed() {
        Ok(thread_id) => shared.tell(Event::Sent { draft_id, thread_id }),
        Err(error) => error!(draft = draft_id, "a letter that was sent is not filed: {error}"),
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

/// The messages that wait there: their ids, and where they are.
pub fn waiting(dir: &Path, account_id: &str) -> Vec<(String, PathBuf)> {
    let files = fs::read_dir(folder(dir, account_id)).into_iter().flatten().flatten().map(|file| file.path());
    let letters = files.filter(|path| path.extension().is_some_and(|e| e == "eml"));
    letters.filter_map(|path| Some((path.file_stem()?.to_str()?.to_owned(), path))).collect()
}

/// Those whose time has come.
pub fn to_file(dir: &Path, account_id: &str) -> Vec<(String, PathBuf)> {
    let mut files = waiting(dir, account_id);
    files.retain(|(_, path)| {
        let written = path.metadata().and_then(|about| about.modified());
        written.is_ok_and(|at| at.elapsed().is_ok_and(|age| age >= FILING))
    });
    files
}
