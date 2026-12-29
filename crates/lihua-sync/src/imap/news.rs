//! What has changed in a mailbox, asked for in as few words as will do.

use lihua_core::{
    Role,
    store::{Flags, Mailbox},
};
use tokio::time::Instant;

use super::Imap;
use crate::{
    account::{DAY, Folder, PAGE, ROUND, SOON},
    net::Result,
    service::{Fetched, News, Opened},
};

/// How many of the newest messages to look at for what has changed, before
/// looking at all of them.
const NEWEST: usize = 1_000;

/// What a mailbox has, as far as the server was asked.
struct Look {
    /// Lowest uid first: what is new or has changed, at least.
    mails: Vec<Fetched>,
    /// Known messages from this uid on are gone if they are not among these.
    from: u32,
    /// These are all there are from the first that is known on.
    all: bool,
}

impl Imap {
    /// What has changed in a mailbox that was just opened, of which these messages
    /// are `known`.
    pub(super) async fn look(&mut self, folder: &mut Folder, opened: Opened, known: &[(u32, Flags)]) -> Result<News> {
        let Mailbox { uid_next: next, older, .. } = folder.mailbox;
        let Look { mails, from, all } = self.ask(folder, opened, known).await?;

        // A whole list leaves out no number up to the last. Where it does, the
        // server is behind: QQ Mail counts new mail a minute or two before it
        // hands it over. Such a list says nothing about what is gone.
        let exists = exists(&opened, &mails);
        let first = mails.first().map(|mail| mail.number);
        let missing = match first {
            _ if !all => 0,
            Some(first) => (exists + 1).saturating_sub(first + mails.len() as u32),
            None => exists,
        };
        // What it leaves out may still come. So the next look for new mail
        // starts at the first gap, however old that is.
        let unbroken = mails.iter().zip(first.unwrap_or(0)..).take_while(|(mail, at)| !all || mail.number == *at);
        let end = unbroken.last().map_or(1, |(mail, _)| mail.uid + 1);
        let behind = (missing > 0).then(|| folder.behind.unwrap_or_else(Instant::now));
        folder.behind = behind.filter(|at| at.elapsed() < ROUND);

        let mut news = News::default();
        let mut left_out: Vec<u32> = folder.left_out.iter().copied().filter(|uid| *uid < from).collect();
        for (uid, were) in known {
            match mails.binary_search_by_key(uid, |mail| mail.uid).map(|at| mails[at].flags) {
                Ok(now) if now.deleted => news.gone.push(*uid),
                Ok(now) if now.kept != *were => news.flags.push((*uid, now.kept)),
                Err(_) if *uid < from => {}
                Err(_) if self.tencent => left_out.push(*uid),
                Err(_) if folder.behind.is_none() => news.gone.push(*uid),
                _ => {}
            }
        }
        news.astray = !news.gone.is_empty() || left_out.iter().any(|uid| !folder.leaves_out(*uid));
        folder.left_out = left_out;
        let is_known = |mail: &Fetched| known.binary_search_by_key(&mail.uid, |(uid, _)| *uid).is_ok();
        news.new = mails.iter().filter(|mail| !is_known(mail) && !mail.hidden()).map(|mail| mail.uid).collect();

        let mailbox = &mut folder.mailbox;
        mailbox.uid_next = Some(end.max(next.unwrap_or(1)));
        mailbox.mod_seq = opened.mod_seq;
        mailbox.count = (missing == 0).then_some(exists);
        if all {
            mailbox.listed_at = Some(lihua_core::now());
        }
        // Those below the first that is known were never listed. No more of them
        // turn up later, unless QQ Mail had left them out: what else is found
        // there is marked as deleted.
        let first = first.filter(|_| all);
        let most = if next.is_some() && !self.tencent { older } else { exists };
        mailbox.older = first.map_or(older, |first| first - 1).min(most).min(exists);
        if folder.behind.is_some() {
            folder.due = Instant::now() + SOON;
        }
        Ok(news)
    }

    /// Asks which messages are in it.
    ///
    /// SEARCH and QRESYNC would tell it in fewer words, but what iCloud, QQ Mail
    /// and NetEase answer to them is not to be relied on.
    async fn ask(&mut self, folder: &mut Folder, opened: Opened, known: &[(u32, Flags)]) -> Result<Look> {
        let Folder { hidden_below, ref mailbox, ref left_out, .. } = *folder;
        let Mailbox { uid_next, mod_seq, count, listed_at, .. } = *mailbox;
        if opened.exists == 0 {
            return Ok(Look { mails: vec![], from: hidden_below, all: true });
        }
        let Some(next) = uid_next else {
            let mails = self.page(opened.exists.saturating_sub(PAGE) + 1, opened.exists).await?;
            let from = mails.first().map_or(0, |mail| mail.uid);
            return Ok(Look { mails, from, all: true });
        };
        let new = |mails: &[Fetched]| mails.iter().filter(|mail| mail.uid >= next).count() as u32;
        let first = known.first().map_or(next, |(uid, _)| next.min(*uid));
        if let Some(count) = count {
            // It may be enough to ask what has changed. What is gone shows in
            // the number of messages.
            let since = mod_seq.filter(|_| self.has("CONDSTORE"));
            let mut mails = vec![];
            if since.is_some() {
                mails = self.flags(first, since).await?;
                if count + new(&mails) == exists(&opened, &mails) {
                    return Ok(Look { mails, from: u32::MAX, all: false });
                }
            }
            // Most of what goes is not old. And flags may change unnoticed on
            // older messages, but not for longer than a day.
            let noticed = since.is_some() || listed_at.is_some_and(|at| at > lihua_core::now() - DAY);
            let newest = &known[known.len().saturating_sub(NEWEST)..];
            if noticed && newest.len() < known.len() {
                let from = newest[0].0;
                let listed = self.flags(from, None).await?;
                let is_gone = |uid: &u32| listed.binary_search_by_key(uid, |mail| mail.uid).is_err();
                let gone =
                    newest.iter().filter(|(uid, _)| is_gone(uid) && left_out.binary_search(uid).is_err()).count();
                if count + new(&listed) == exists(&opened, &listed) + gone as u32 {
                    mails.retain(|mail| mail.uid < from);
                    mails.extend(listed);
                    return Ok(Look { mails, from, all: false });
                }
            }
        }
        let mails = self.flags(first, None).await?;
        // What is out of sight in Spam is as good as cleared. In Trash it may be
        // what the user has just deleted, and wants back.
        if let Some(oldest) = mails.first()
            && folder.mailbox.role != Role::Spam
            && self.may_hide_some(opened.exists)
        {
            folder.hidden_below = oldest.uid;
        }
        Ok(Look { mails, from: folder.hidden_below, all: true })
    }
}

/// How many messages a mailbox has. One may have come after it was opened.
fn exists(opened: &Opened, mails: &[Fetched]) -> u32 {
    mails.last().map_or(0, |mail| mail.number).max(opened.exists)
}
