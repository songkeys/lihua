//! What has changed in a folder, as Microsoft tells whoever asks where it has left
//! off. There is an answer to that only after going through all of the folder once.

use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use lihua_core::store::Flags;
use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use super::{
    Graph,
    client::{Fault, HOST, Page},
    letters::{Said, end_of},
};
use crate::{
    account::{Folder, PAGE, SOON},
    net::{Error, Result},
    service::News,
};

/// The most messages that Microsoft names in one part of what has changed.
const MOST: usize = 512;
/// For how long to go through a folder before others have their turn.
const STEP: Duration = Duration::from_secs(3);

/// How far a folder is known. The store keeps this.
#[derive(Default, Deserialize, Serialize)]
struct Cursor {
    /// Where to ask what has changed. `None` before all of it was gone through.
    link: Option<String>,
    /// What came after this second is listed. `None` when everything is.
    back: Option<i64>,
}

/// On the way through a folder.
pub(super) struct Pass {
    next: String,
    /// What was known when it began, and has not turned up yet.
    left: HashSet<String>,
}

impl Graph<'_> {
    pub(super) async fn look(&mut self, folder: &mut Folder, exists: u32) -> Result<News> {
        let is_new = folder.mailbox.cursor.is_none();
        let cursor = folder.mailbox.cursor.as_deref().map(serde_json::from_str);
        let mut cursor: Cursor = cursor.and_then(Result::ok).unwrap_or_default();
        let said = match &cursor.link {
            Some(link) => self.since(link).await?,
            None => None,
        };
        let news = match said {
            Some((said, link)) => {
                cursor.link = Some(link);
                let names: Vec<&str> = said.iter().map(|message| &*message.id).collect();
                let known = self.shared.store().by_name(folder.mailbox.id, Some(&names))?;
                let gone = said.iter().filter(|message| message.removed.is_some());
                let gone = gone.filter_map(|message| Some(known.get(&message.id)?.0)).collect();
                // Something old may be new in Trash.
                News { gone, ..self.compare(&said, &known, None)? }
            }
            None => self.go_through(folder, &mut cursor, is_new).await?,
        };
        folder.mailbox.older = match cursor.back {
            None => 0,
            Some(_) if is_new => exists.saturating_sub(news.new.len() as u32).max(1),
            Some(_) => folder.mailbox.older,
        };
        folder.mailbox.cursor = Some(serde_json::to_string(&cursor).expect("these are a text and a number"));
        Ok(News { astray: !news.gone.is_empty(), ..news })
    }

    /// What has changed since Microsoft gave this link, and the next one. `None` if it
    /// does not take the link any more.
    async fn since(&self, link: &str) -> Result<Option<(Vec<Said>, String)>> {
        let (mut said, mut next) = (vec![], link.to_owned());
        loop {
            let page = match self.client.page(&next, MOST).await {
                Err(Fault::No(no)) if no.is_final() => return Ok(None),
                page => page?,
            };
            let Page { entries, next: more, changes } = page;
            said.extend(entries);
            match (changes, more) {
                (Some(link), _) => return Ok(Some((said, link))),
                (None, Some(more)) => next = more,
                (None, None) => return Ok(None),
            }
        }
    }

    /// Goes through a folder from the newest message on, or on from where it has
    /// stopped. The first time that lists the newest, and the others are for
    /// [`Graph::list_older`].
    async fn go_through(&mut self, folder: &mut Folder, cursor: &mut Cursor, is_new: bool) -> Result<News> {
        let (id, name) = (folder.mailbox.id, &folder.mailbox.name);
        let known = self.shared.store().by_name(id, None)?;
        let mut pass = self.passes.remove(name).unwrap_or_else(|| Pass {
            next: format!(
                "/me/mailFolders/{name}/messages/delta?$select=receivedDateTime,isRead,isDraft,flag\
                 &$orderby=receivedDateTime%20desc"
            ),
            left: known.keys().cloned().collect(),
        });
        let (began, mut news) = (Instant::now(), News::default());
        loop {
            let Page { entries, next, changes } = self.client.page::<Said>(&pass.next, MOST).await?;
            for message in &entries {
                pass.left.remove(&message.id);
            }
            let News { flags, new, .. } = self.compare(&entries, &known, cursor.back)?;
            news.flags.extend(flags);
            news.new.extend(new);
            if is_new && cursor.back.is_none() && next.is_some() {
                cursor.back = entries.last().and_then(Said::second);
            }
            if changes.is_some() {
                // One may have been known only for as long as it was not looked at.
                news.gone = pass.left.iter().filter_map(|name| Some(known.get(name)?.0)).collect();
                cursor.link = changes;
                break;
            }
            pass.next = next.ok_or_else(|| Error::Lost(HOST.into(), "it does not say where to go on".into()))?;
            if is_new || began.elapsed() > STEP {
                self.passes.insert(name.clone(), pass);
                // What was found comes first, and what the user does.
                folder.due = Instant::now() + if is_new { SOON } else { STEP };
                break;
            }
        }
        news.new.sort_unstable();
        Ok(news)
    }

    /// Which of these messages are not `known`, and which of those that are have other
    /// flags now. What came up to `back` is known not to be listed.
    fn compare(&self, said: &[Said], known: &HashMap<String, (u32, Flags)>, back: Option<i64>) -> Result<News> {
        let (mut news, mut new) = (News::default(), vec![]);
        for message in said {
            match known.get(&message.id) {
                Some((uid, were)) if message.flags(*were) != *were => news.flags.push((*uid, message.flags(*were))),
                Some(_) => {}
                None if back.is_some_and(|back| message.second() <= Some(back)) => {}
                None => new.extend(message.came().map(|at| (&*message.id, at))),
            }
        }
        news.new = self.number(&new)?;
        Ok(news)
    }

    /// The next messages from the newest to the oldest.
    pub(super) async fn list_older(&mut self, folder: &mut Folder) -> Result<Vec<u32>> {
        let mailbox = &mut folder.mailbox;
        let cursor = mailbox.cursor.as_deref().map(serde_json::from_str);
        let mut cursor: Cursor = cursor.and_then(Result::ok).unwrap_or_default();
        let Some(back) = cursor.back.take() else {
            mailbox.older = 0;
            return Ok(vec![]);
        };
        let mut path = format!(
            "/me/mailFolders/{}/messages?$select=receivedDateTime,isDraft&$top={PAGE}\
             &$filter=receivedDateTime%20lt%20{}&$orderby=receivedDateTime%20desc",
            mailbox.name,
            end_of(back)
        );
        let mut said: Vec<Said> = vec![];
        loop {
            let Page { entries, next, .. } = self.client.page(&path, PAGE as usize).await?;
            said.extend(entries);
            let Some(next) = next else { break };
            let oldest = said.last().and_then(Said::second);
            // More of them may have come in one second than there are in one part.
            if oldest != Some(back) {
                cursor.back = oldest;
                break;
            }
            path = next;
        }
        let found: Vec<_> = said.iter().filter_map(|message| Some((&*message.id, message.came()?))).collect();
        mailbox.older = if cursor.back.is_some() { mailbox.older.saturating_sub(said.len() as u32).max(1) } else { 0 };
        mailbox.cursor = Some(serde_json::to_string(&cursor).expect("these are a text and a number"));
        self.number(&found)
    }
}
