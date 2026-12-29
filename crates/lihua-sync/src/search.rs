//! Has mail services look through letters whose words are not here.

use std::{rc::Rc, time::Duration};

use lihua_core::{
    Account, Hosts, Server,
    store::{Named, Question, Says},
};
use tokio::{task::spawn_local, time::timeout};

use crate::{
    Shared,
    imap::Imap,
    microsoft::Graph,
    net::{Error, Result},
    service::Service,
};

/// How long whoever searches waits for one of them.
const PATIENCE: Duration = Duration::from_secs(20);

/// The mail service of an account was asked, and may have been of no use.
pub struct Asked {
    pub account_id: String,
    pub trouble: Option<String>,
}

/// Asks them all at once. Gives what they have found, and what came of each.
pub async fn ask(shared: &Rc<Shared>, questions: Vec<Question>) -> (Vec<Named>, Vec<Asked>) {
    let asked = questions.into_iter().map(|question| {
        let shared = shared.clone();
        spawn_local(async move {
            let mut found = vec![];
            let trouble = match timeout(PATIENCE, look(&shared, &question, &mut found)).await {
                Ok(looked) => looked.err().map(|error| error.to_string()),
                Err(_) => Some("it took too long".into()),
            };
            (found, Asked { account_id: question.account_id, trouble })
        })
    });
    let (mut named, mut all) = (vec![], vec![]);
    for asked in asked.collect::<Vec<_>>() {
        if let Ok((found, asked)) = asked.await {
            named.extend(found);
            all.push(asked);
        }
    }
    (named, all)
}

async fn look(shared: &Shared, question: &Question, found: &mut Vec<Named>) -> Result<()> {
    let account = shared.store().account(&question.account_id)?;
    match account.server.as_ref().ok_or(Error::Gone)? {
        Server::Hosts(hosts) => look_over_imap(shared, &account, hosts, question, found).await,
        Server::Microsoft { .. } => Graph::connect(shared, &account).await?.search(question, found).await,
    }
}

async fn look_over_imap(
    shared: &Shared,
    account: &Account,
    hosts: &Hosts,
    question: &Question,
    found: &mut Vec<Named>,
) -> Result<()> {
    let mailboxes = shared.store().mailboxes(&account.id)?;
    let mut imap = Imap::greet(&hosts.imap, &shared.machine).await?;
    // These are Tencent and NetEase. By what others report the one names every
    // letter whatever it is asked, and the other none. Tencent also limits how
    // often one may sign in, so nobody does for this.
    if imap.may_hide_old {
        return Err(Error::Blind(imap.host));
    }
    imap.login(hosts, &shared.password(account).await?).await?;
    let mut looks_at_words = imap.is_gmail();
    for (id, first, last) in &question.mailboxes {
        let Some(mailbox) = mailboxes.iter().find(|mailbox| mailbox.id == *id) else { continue };
        if mailbox.uid_validity != Some(imap.look_into(&mailbox.name).await?.uid_validity) {
            return Err(Error::Renumbered(imap.host));
        }
        for (number, says) in question.all.iter().chain(&question.others) {
            let uids = imap.search(*first, *last, says).await?;
            // Some others name every letter as well. Such a one finds in this letter
            // also what is nowhere.
            if !looks_at_words && let Some(uid) = uids.first() {
                let nowhere = Says::This { words: "qzxvkjwq".into(), begins: false };
                looks_at_words = imap.search(*uid, *uid, &nowhere).await?.is_empty();
                if !looks_at_words {
                    return Err(Error::Blind(imap.host));
                }
            }
            found.push(Named { number: *number, mailbox_id: *id, uids });
        }
    }
    imap.leave().await;
    Ok(())
}
