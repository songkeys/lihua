//! Mail at Microsoft, both of people (Outlook.com, Hotmail) and of companies
//! (Microsoft 365), by way of Microsoft Graph.

mod client;
mod folders;
mod letters;
mod news;
mod search;
mod sending;
mod sign_in;

use std::{collections::HashMap, future::Future, time::Duration};

use futures_util::{StreamExt as _, TryStreamExt as _, stream};
use lihua_core::{
    Account, Role,
    store::{Flag, ListEntry},
};
use serde_json::{Value, json};

pub use self::{
    client::Client,
    sign_in::{APPROVAL, MicrosoftPage, check},
};
use self::{
    client::{Ask, Fault, HOST, NAME, Page, TOGETHER},
    folders::Folders,
    letters::{ABOUT, Said, end_of, millis},
    news::Pass,
};
use crate::{
    Shared,
    account::Folder,
    mailboxes,
    net::{Error, Result},
    service::{Fetched, Flags, Listed, News, Opened, Service, Ways},
};

/// A mailbox there.
pub struct Graph<'a> {
    client: Client<'a>,
    shared: &'a Shared,
    account_id: &'a str,
    folders: Folders,
    open: Option<String>,
    /// The ways through folders that are not at their end.
    passes: HashMap<String, Pass>,
}

impl<'a> Graph<'a> {
    pub async fn connect(shared: &'a Shared, account: &'a Account) -> Result<Graph<'a>> {
        let client = Client::sign_in(shared.password(account).await?, Some((shared, account))).await?;
        let (folders, passes) = (Folders::default(), HashMap::new());
        Ok(Graph { client, shared, account_id: &account.id, folders, open: None, passes })
    }

    /// The uids of these messages, each with when it came. Lowest first.
    fn number(&self, messages: &[(&str, i64)]) -> Result<Vec<u32>> {
        let mut uids = self.shared.store().number(self.account_id, messages)?;
        uids.sort_unstable();
        Ok(uids)
    }

    /// What Microsoft calls these messages. The name of a draft here has its version
    /// in it too.
    fn names(&self, uids: &[u32]) -> Result<HashMap<u32, String>> {
        let mut names = self.shared.store().names(self.account_id, uids)?;
        names.values_mut().for_each(|name| name.truncate(name.find(' ').unwrap_or(name.len())));
        Ok(names)
    }

    /// Does the same to each of these messages, and gives to which it was done. Those
    /// that are not there need nothing.
    async fn each(&self, uids: &[u32], ask: impl Fn(&str) -> Ask) -> Result<Vec<u32>> {
        let names = self.names(uids)?;
        let asks: Vec<_> = names.values().map(|name| ask(name)).collect();
        let (mut done, mut refused) = (vec![], None);
        for (uid, answer) in names.keys().zip(self.client.all(&asks).await?) {
            match answer {
                Ok(_) => done.push(*uid),
                Err(no) if no.is_gone() => {}
                Err(no) => refused = Some(no),
            }
        }
        refused.map_or(Ok(done), |no| Err(no.into()))
    }
}

impl Service for Graph<'_> {
    fn host(&self) -> &str {
        NAME
    }

    fn ways(&self) -> Ways {
        Ways { microsoft: true, ..Ways::default() }
    }

    fn asks_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(30))
    }

    fn take_read(&mut self) -> u64 {
        self.client.read.take()
    }

    async fn list(&mut self) -> Result<Vec<Listed>> {
        self.ask_for_folders().await?;
        let listed = |id: &str| {
            let status = Some(self.folders.status(id));
            Listed { name: id.to_owned(), delimiter: None, attributes: vec![], status }
        };
        Ok(self.folders.ids().map(listed).collect())
    }

    fn entries(&self, _: &[Listed]) -> Vec<ListEntry> {
        self.folders.entries()
    }

    async fn make_for(&mut self, role: Role, _: &[Listed]) -> Result<Option<String>> {
        match self.make_folder(mailboxes::new(role).0).await {
            Err(Error::Refused(_, said)) => Ok(Some(said)),
            made => made.map(|_| None),
        }
    }

    async fn make(&mut self, folder: &str, _: &[Listed]) -> Result<String> {
        self.make_folder(folder).await
    }

    async fn rename(&mut self, name: &str, folder: &str, _: &[Listed]) -> Result<String> {
        self.rename_folder(name, folder).await?;
        Ok(name.to_owned())
    }

    fn place(&self, _: Option<&str>, folder: &str, _: &[Listed]) -> Option<String> {
        self.folder_at(folder)
    }

    fn inside(&self, name: &str) -> Vec<String> {
        self.folders.inside(name)
    }

    async fn delete(&mut self, name: &str) -> Result<()> {
        let ask = Ask { method: "DELETE", path: format!("/me/mailFolders/{name}"), body: Value::Null };
        match self.client.all(&[ask]).await?.pop() {
            Some(Err(no)) if !no.is_gone() => Err(no.into()),
            _ => Ok(()),
        }
    }

    /// The last list has said how it is.
    async fn open(&mut self, name: &str) -> Result<Opened> {
        self.open = Some(name.to_owned());
        Ok(self.folders.status(name))
    }

    fn opened(&self) -> Option<&str> {
        self.open.as_deref()
    }

    async fn news(&mut self, _: &Shared, folder: &mut Folder, opened: Opened) -> Result<News> {
        self.look(folder, opened.exists).await
    }

    async fn older(&mut self, folder: &mut Folder, _: Opened) -> Result<Vec<u32>> {
        self.list_older(folder).await
    }

    async fn all(&mut self) -> Result<Vec<Fetched>> {
        let folder = self.open.as_deref().unwrap_or_default();
        let is_drafts = self.folders.is(folder, "drafts");
        let when = if is_drafts { "lastModifiedDateTime" } else { "receivedDateTime" };
        let mut next = Some(format!("/me/mailFolders/{folder}/messages?$select={when}&$top=1000"));
        let mut all = vec![];
        while let Some(path) = next {
            let page: Page<Said> = self.client.page(&path, 1000).await?;
            all.extend(page.entries.iter().map(|said| if is_drafts { version(said) } else { named(said) }));
            next = page.next;
        }
        let all: Vec<_> = all.iter().map(|(name, at)| (&**name, *at)).collect();
        Ok(self.number(&all)?.into_iter().map(|uid| Fetched { uid, ..Fetched::default() }).collect())
    }

    /// Nobody has to ask, for nothing is hidden there.
    async fn oldest(&mut self) -> Result<Option<i64>> {
        Ok(None)
    }

    async fn listed(&mut self, uids: &[u32]) -> Result<Vec<u32>> {
        Ok(uids.to_vec())
    }

    async fn summaries(&mut self, uids: &[u32]) -> Result<Vec<Fetched>> {
        let folder = self.open.as_deref().unwrap_or_default();
        let (names, mut said) = (self.names(uids)?, HashMap::new());
        // Many have mostly come one after the other. That is one list, and a uid is the
        // second in which its message came.
        if let Some(last) = uids.iter().max().filter(|_| uids.len() > TOGETHER) {
            let path = format!(
                "/me/mailFolders/{folder}/messages?{ABOUT}&$top={}&$filter=receivedDateTime%20lt%20{}\
                 &$orderby=receivedDateTime%20desc",
                uids.len(),
                end_of(i64::from(*last))
            );
            let page: Page<Said> = self.client.page(&path, uids.len()).await?;
            said.extend(page.entries.into_iter().map(|message| (message.id.clone(), message)));
        }
        let left: Vec<_> = names.iter().filter(|(_, name)| !said.contains_key(*name)).collect();
        let asks: Vec<_> = left.iter().map(|(_, name)| Ask::get(format!("/me/messages/{name}?{ABOUT}"))).collect();
        let mut found = vec![];
        for ((uid, name), answer) in left.into_iter().zip(self.client.all(&asks).await?) {
            match answer {
                Ok(message) => {
                    let message = serde_json::from_value(message);
                    said.insert(name.clone(), message.map_err(|error| Error::Lost(HOST.into(), error.to_string()))?);
                }
                Err(no) if no.is_gone() => {
                    let flags = Flags { deleted: true, ..Flags::default() };
                    found.push(Fetched { uid: *uid, flags, ..Fetched::default() });
                }
                Err(no) if no.is_final() => {}
                Err(no) => return Err(no.into()),
            }
        }
        found.extend(names.iter().filter_map(|(uid, name)| Some(said.get(name)?.fetched(*uid, folder))));
        found.sort_by_key(|mail| mail.uid);
        Ok(found)
    }

    async fn bodies(&mut self, uids: &[u32], most: Option<u32>) -> Result<Vec<Fetched>> {
        let client = &self.client;
        let ask = |(uid, name): (u32, String)| async move {
            match client.raw(&name, most).await {
                Ok(raw) => Ok(Some(Fetched { uid, text: Some(raw), ..Fetched::default() })),
                Err(Fault::No(no)) if no.is_final() => Ok(None),
                Err(fault) => Err(Error::from(fault)),
            }
        };
        // It has four at once of one mailbox, and somebody may ask for something else
        // meanwhile.
        let found: Vec<_> = stream::iter(self.names(uids)?).map(ask).buffer_unordered(3).try_collect().await?;
        Ok(found.into_iter().flatten().collect())
    }

    async fn whole(&mut self, uid: u32) -> Result<Option<Vec<u8>>> {
        let Some(name) = self.names(&[uid])?.remove(&uid) else { return Ok(None) };
        match self.client.raw(&name, None).await {
            Err(Fault::No(no)) if no.is_gone() => Ok(None),
            raw => Ok(Some(raw?)),
        }
    }

    async fn mark(&mut self, uids: &[u32], flag: Flag, on: bool) -> Result<()> {
        let body = match flag {
            Flag::Seen => json!({ "isRead": on }),
            Flag::Flagged => json!({ "flag": { "flagStatus": if on { "flagged" } else { "notFlagged" } } }),
        };
        let ask = |name: &str| Ask { method: "PATCH", path: format!("/me/messages/{name}"), body: body.clone() };
        self.each(uids, ask).await.map(drop)
    }

    /// They keep their names, and so their uids too.
    async fn transfer(&mut self, uids: &[u32], to: &str, _: bool) -> Result<Vec<(u32, u32)>> {
        let body = json!({ "destinationId": to });
        let ask = |name: &str| Ask { method: "POST", path: format!("/me/messages/{name}/move"), body: body.clone() };
        Ok(self.each(uids, ask).await?.into_iter().map(|uid| (uid, uid)).collect())
    }

    /// The user can have them back in Outlook for some weeks, as when they empty a folder
    /// there.
    async fn remove(&mut self, uids: &[u32]) -> Result<()> {
        let ask = |name: &str| Ask { method: "DELETE", path: format!("/me/messages/{name}"), body: Value::Null };
        self.each(uids, ask).await.map(drop)
    }

    async fn append(&mut self, mailbox: &str, _: bool, raw: &[u8]) -> Result<Option<u32>> {
        let (name, at) = version(&self.client.put(mailbox, raw).await?);
        Ok(self.number(&[(&name, at)])?.pop())
    }

    async fn rest(&mut self, until: impl Future<Output = ()>) -> Result<bool> {
        until.await;
        Ok(false)
    }

    async fn leave(self) {}
}

fn named(said: &Said) -> (String, i64) {
    (said.id.clone(), said.received_date_time.as_deref().map_or(0, millis))
}

/// The name of a draft here. A draft that somebody has gone on with is another one.
fn version(said: &Said) -> (String, i64) {
    (format!("{} {}", said.id, said.etag), said.last_modified_date_time.as_deref().map_or_else(lihua_core::now, millis))
}
