//! Fetches a message of which not everything is here.

use lihua_core::{Message, mime};

use crate::{
    Shared,
    imap::Imap,
    net::{Error, Result},
};

const PART: u32 = 1 << 20;

pub async fn download(shared: &Shared, message: Message) -> Result<()> {
    let gone = || lihua_core::Error::Refused("this message is no longer on the server".into());
    let account = shared.store().account(&message.account_id)?;
    let at = shared.store().locations(&message.id)?.into_iter().next().ok_or_else(gone)?;
    let mut mailboxes = shared.store().mailboxes(&account.id)?.into_iter();
    let mailbox = mailboxes.find(|m| m.id == at.mailbox_id).ok_or_else(gone)?;
    let server = account.server.as_ref().ok_or_else(gone)?;

    let mut imap = Imap::connect(server, &shared.password(&account).await?, &shared.machine).await?;
    let opened = imap.open(&mailbox.name).await?;
    let mut raw = vec![];
    while mailbox.uid_validity == Some(opened.uid_validity) {
        let part = imap.bodies(&[at.uid], Some((raw.len() as u32, PART))).await?.pop();
        let part = part.and_then(|mail| mail.text).unwrap_or_default();
        raw.extend_from_slice(&part);
        if part.len() < PART as usize {
            break;
        }
    }
    imap.logout().await;
    let mut mail = Some(&raw).filter(|raw| !raw.is_empty()).and_then(|raw| mime::read(raw, message.date, false));
    let mail = mail.as_mut().ok_or_else(gone)?;
    // One without a Message-ID was given one made from the part that is here.
    mail.rfc_id = message.rfc_id;
    shared.store().arrive(&account.id, at.role, None, !message.unread, false, mail).map_err(Error::Store)?;
    Ok(())
}
