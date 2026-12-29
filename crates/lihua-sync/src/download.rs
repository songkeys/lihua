//! Fetches messages of which not everything is here, each with its files.

use std::collections::BTreeMap;

use lihua_core::{
    Held, Message, Server, mime,
    store::{Location, Mailbox},
};

use crate::{
    Shared,
    imap::Imap,
    microsoft::Graph,
    net::{Error, Result},
    service::Service,
};

/// Fetches these messages. One that cannot be had does not keep the others from
/// coming. The error is the first there was.
pub async fn download(shared: &Shared, messages: Vec<Message>) -> Result<()> {
    let mut accounts: BTreeMap<String, Vec<Message>> = BTreeMap::new();
    for message in messages {
        accounts.entry(message.account_id.clone()).or_default().push(message);
    }
    let mut result = Ok(());
    for (account_id, messages) in accounts {
        result = result.and(from_account(shared, &account_id, messages).await);
    }
    result
}

async fn from_account(shared: &Shared, account_id: &str, messages: Vec<Message>) -> Result<()> {
    let account = shared.store().account(account_id)?;
    let server = account.server.as_ref().ok_or(Error::Gone)?;
    match server {
        Server::Hosts(hosts) => {
            let imap = Imap::connect(hosts, &shared.password(&account).await?, &shared.machine).await?;
            over(imap, shared, account_id, messages).await
        }
        Server::Microsoft { .. } => over(Graph::connect(shared, &account).await?, shared, account_id, messages).await,
    }
}

async fn over(mut service: impl Service, shared: &Shared, account_id: &str, messages: Vec<Message>) -> Result<()> {
    let mut mailboxes = shared.store().mailboxes(account_id)?;
    let mut result = Ok(());
    for Message { id, .. } in messages {
        let locations = shared.store().locations(&id)?;
        let raw = match read(&mut service, &mut mailboxes, &locations).await {
            Err(error @ Error::Refused(..)) => Err(error),
            raw => Ok(raw?),
        };
        let kept = raw.and_then(|raw| {
            let mail = raw.and_then(|raw| mime::read(&raw, 0, Held::Whole)).ok_or(Error::Gone)?;
            Ok(shared.store().fill(&[(id, Some(mail))], true)?)
        });
        result = result.and(kept);
    }
    service.leave().await;
    result
}

/// All of a message, from the first of these places where it still is.
async fn read(
    service: &mut impl Service,
    mailboxes: &mut Vec<Mailbox>,
    locations: &[Location],
) -> Result<Option<Vec<u8>>> {
    for at in locations {
        let Some(i) = mailboxes.iter().position(|m| m.id == at.mailbox_id) else { continue };
        let Mailbox { name, uid_validity, .. } = &mailboxes[i];
        if service.opened() != Some(name) && *uid_validity != Some(service.open(name).await?.uid_validity) {
            // What was known in it has other numbers by now.
            mailboxes.remove(i);
            continue;
        }
        if let Some(raw) = service.whole(at.uid).await? {
            return Ok(Some(raw));
        }
    }
    Ok(None)
}
