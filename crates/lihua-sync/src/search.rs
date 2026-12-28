//! Has mail services look through letters whose words are not here.

use std::{rc::Rc, time::Duration};

use lihua_core::{Role, store::Question};
use tokio::{task::spawn_local, time::timeout};

use crate::{
    Shared,
    imap::Imap,
    net::{Error, Result},
};

/// How long whoever searches waits for one of them.
const PATIENCE: Duration = Duration::from_secs(20);

/// The mail service of an account was asked, and may have been of no use.
pub struct Asked {
    pub account_id: String,
    pub trouble: Option<String>,
}

/// The uids of letters in a mailbox.
type Named = (i64, Vec<u32>);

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
    let server = account.server.as_ref().ok_or(Error::Gone)?;
    let mailboxes = shared.store().mailboxes(&account.id)?;
    let mut imap = Imap::greet(&server.imap, &shared.machine).await?;
    // These are Tencent and NetEase. By what others report the one names every
    // letter whatever it is asked, and the other none. Tencent also limits how
    // often one may sign in, so nobody does for this.
    if imap.may_hide_old {
        return Err(Error::Blind(imap.host, "words in letters"));
    }
    imap.login(server, &shared.password(&account).await?).await?;
    // On Gmail whatever is not thrown away is in All Mail too, if apps may see that.
    let all_mail = imap.is_gmail() && mailboxes.iter().any(|mailbox| mailbox.role == Role::Archive);
    for (id, first, last) in &question.mailboxes {
        let Some(mailbox) = mailboxes.iter().find(|mailbox| mailbox.id == *id) else { continue };
        if all_mail && mailbox.role != Role::Archive && !mailbox.role.is_thrown() {
            continue;
        }
        if mailbox.uid_validity == Some(imap.look_into(&mailbox.name).await?.uid_validity) {
            found.push((*id, imap.search(*first, *last, &question.says).await?));
        }
    }
    imap.logout().await;
    Ok(())
}
