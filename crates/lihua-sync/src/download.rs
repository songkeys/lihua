//! Fetches messages of which not everything is here, each with its files.

use std::collections::BTreeMap;

use lihua_core::{
    Held, Message, mime,
    store::{Location, Mailbox},
};

use crate::{
    Shared,
    imap::Imap,
    net::{Error, Result},
};

const PART: u32 = 1 << 20;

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
    let gone = || lihua_core::Error::Refused("this message is no longer on the server".into());
    let account = shared.store().account(account_id)?;
    let server = account.server.as_ref().ok_or_else(gone)?;
    let mailboxes = shared.store().mailboxes(account_id)?;
    let mut imap = Imap::connect(server, &shared.password(&account).await?, &shared.machine).await?;
    let mut result = Ok(());
    for Message { id, .. } in messages {
        let locations = shared.store().locations(&id)?;
        let raw = match read(&mut imap, &mailboxes, &locations).await {
            Err(error @ Error::Refused(..)) => Err(error),
            raw => Ok(raw?),
        };
        let kept = raw.and_then(|raw| {
            let mail = raw.and_then(|raw| mime::read(&raw, 0, Held::Whole)).ok_or_else(gone)?;
            Ok(shared.store().fill(&[(id, Some(mail))], true)?)
        });
        result = result.and(kept);
    }
    imap.logout().await;
    result
}

/// All of a message, from the first of these places where it still is.
async fn read(imap: &mut Imap, mailboxes: &[Mailbox], locations: &[Location]) -> Result<Option<Vec<u8>>> {
    for at in locations {
        let Some(mailbox) = mailboxes.iter().find(|m| m.id == at.mailbox_id) else { continue };
        if imap.opened.as_ref() != Some(&mailbox.name) {
            let opened = imap.open(&mailbox.name).await?;
            if mailbox.uid_validity != Some(opened.uid_validity) {
                // What was known in it has other numbers by now.
                imap.opened = None;
                continue;
            }
        }
        let mut raw = vec![];
        loop {
            let part = imap.bodies(&[at.uid], Some((raw.len() as u32, PART))).await?.pop();
            let part = part.and_then(|mail| mail.text).unwrap_or_default();
            raw.extend_from_slice(&part);
            if part.len() < PART as usize {
                break;
            }
        }
        if !raw.is_empty() {
            return Ok(Some(raw));
        }
    }
    Ok(None)
}
