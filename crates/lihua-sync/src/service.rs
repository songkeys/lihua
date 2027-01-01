//! What a session asks of a mail service, over whichever connection. The service
//! knows each message by a uid, and what came later has a higher one.

use std::{future::Future, time::Duration};

use async_imap::imap_proto::NameAttribute;
use lihua_core::{
    Role,
    store::{self, Flag, ListEntry},
};

use crate::{Shared, account::Folder, net::Result};

/// One connection to a mail service.
pub trait Service {
    fn host(&self) -> &str;

    fn ways(&self) -> Ways;

    /// How often to ask for new mail. `None` where the service tells by itself.
    fn asks_every(&self) -> Option<Duration>;

    /// How many bytes about messages have come since this was asked last, more or
    /// less.
    fn take_read(&mut self) -> u64;

    /// Every mailbox there is.
    async fn list(&mut self) -> Result<Vec<Listed>>;

    /// Those that can be opened, each with what it is for.
    fn entries(&self, listed: &[Listed]) -> Vec<ListEntry>;

    /// Makes the mailbox for a role. If the service refuses that, this is what it
    /// said, as far as it helps.
    async fn make_for(&mut self, role: Role, listed: &[Listed]) -> Result<Option<String>>;

    /// Makes a folder that the user calls this. Gives the name of the mailbox.
    async fn make(&mut self, folder: &str, listed: &[Listed]) -> Result<String>;

    /// Has a mailbox that is not open called so that this is the user's name for
    /// it. Gives its name then.
    async fn rename(&mut self, name: &str, folder: &str, listed: &[Listed]) -> Result<String>;

    /// The name a mailbox has where the user wants this folder, which is a new one
    /// or has this name now.
    fn place(&self, name: Option<&str>, folder: &str, listed: &[Listed]) -> Option<String>;

    /// The mailboxes that go when this one is deleted, for they are in it.
    fn inside(&self, _name: &str) -> Vec<String> {
        vec![]
    }

    /// Deletes a mailbox that is not open, with all that is in it.
    async fn delete(&mut self, name: &str) -> Result<()>;

    /// Opens a mailbox, or opens it anew to hear how it is now.
    async fn open(&mut self, name: &str) -> Result<Opened>;

    /// The mailbox that is open.
    fn opened(&self) -> Option<&str>;

    /// What has changed in the mailbox that was just opened since the last look at
    /// it, and notes how far it is known now.
    async fn news(&mut self, shared: &Shared, folder: &mut Folder, opened: Opened) -> Result<News>;

    /// Lists the next messages of the mailbox that was just opened, from the newest
    /// to the oldest, and notes how many are left. Some may be known already.
    async fn older(&mut self, folder: &mut Folder, opened: Opened) -> Result<Vec<u32>>;

    /// Every message of the mailbox that is open, with its flags.
    async fn all(&mut self) -> Result<Vec<Fetched>>;

    /// When the oldest message came that the mailbox that is open shows.
    async fn oldest(&mut self) -> Result<Option<i64>>;

    /// Which of these messages the service lists.
    async fn listed(&mut self, uids: &[u32]) -> Result<Vec<u32>>;

    /// What there is to know about messages before they are downloaded.
    async fn summaries(&mut self, uids: &[u32]) -> Result<Vec<Fetched>>;

    /// Downloads messages without marking them read: all of them, or so many bytes
    /// from the beginning.
    async fn bodies(&mut self, uids: &[u32], most: Option<u32>) -> Result<Vec<Fetched>>;

    /// Downloads all of a message, which may have large files. `None` when it is not
    /// there.
    async fn whole(&mut self, uid: u32) -> Result<Option<Vec<u8>>>;

    async fn mark(&mut self, uids: &[u32], flag: Flag, on: bool) -> Result<()>;

    /// Moves messages to another mailbox, or copies them if they are to stay in this
    /// one too. Gives which uid each has got, as far as the service tells.
    async fn transfer(&mut self, uids: &[u32], to: &str, stay: bool) -> Result<Vec<(u32, u32)>>;

    /// Deletes messages for good.
    async fn remove(&mut self, uids: &[u32]) -> Result<()>;

    /// The same, for what was thrown away: the mailbox that is open is Spam or Trash.
    async fn delete_thrown(&mut self, uids: &[u32]) -> Result<()> {
        self.remove(uids).await
    }

    /// Puts a letter into a mailbox, or a draft of one, that the user has read. Gives
    /// which uid it has got, if the service tells.
    async fn append(&mut self, mailbox: &str, is_draft: bool, raw: &[u8]) -> Result<Option<u32>>;

    /// Waits until something happens in the mailbox that is open, if the service
    /// tells, or `until` is over. True when something happened.
    async fn rest(&mut self, until: impl Future<Output = ()>) -> Result<bool>;

    /// Says goodbye, without waiting long for an answer.
    async fn leave(self);
}

/// In what some services are unlike all others.
#[derive(Clone, Copy, Default)]
pub struct Ways {
    /// Gmail shows labels as mailboxes, so one message is in several.
    pub gmail: bool,
    /// This is Tencent's (QQ Mail, Exmail), which has ways of its own.
    pub tencent: bool,
    /// It may show apps only the mail of the last 30 days. That is a setting on
    /// the web pages of Tencent and of NetEase, whose server is a Coremail.
    pub may_hide_old: bool,
    /// Microsoft tells in one list which mailboxes have changed. What it counts there
    /// may be something else than mail.
    pub microsoft: bool,
}

/// What the service says about a mailbox when it is opened, or listed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Opened {
    pub uid_validity: u32,
    pub uid_next: u32,
    pub exists: u32,
    pub mod_seq: Option<i64>,
    /// How many are unread, where the service says so in its list.
    pub unread: u32,
}

#[derive(Debug)]
pub struct Listed {
    pub name: String,
    pub delimiter: Option<String>,
    pub attributes: Vec<NameAttribute<'static>>,
    /// How it is now, from a service that says so without opening it.
    pub status: Option<Opened>,
}

/// What has changed in a mailbox.
#[derive(Default)]
pub struct News {
    /// Known messages that have other flags now.
    pub flags: Vec<(u32, store::Flags)>,
    /// Known messages that are not there any more.
    pub gone: Vec<u32>,
    /// Messages that were not known, lowest uid first.
    pub new: Vec<u32>,
    /// Some may have moved to any of the other mailboxes.
    pub astray: bool,
}

/// What the service says about a message, as far as it was asked.
#[derive(Debug, Default)]
pub struct Fetched {
    pub uid: u32,
    /// Its place in the mailbox, counted from 1.
    pub number: u32,
    pub flags: Flags,
    /// When the service got it.
    pub received: Option<i64>,
    pub size: u32,
    /// On Gmail, the labels it has.
    pub labels: Vec<String>,
    /// Its header or all of it, or a part.
    pub text: Option<Vec<u8>>,
}

impl Fetched {
    /// It is no mail: it only waits to be removed, or was never sent. In All
    /// Mail nothing but a label says the latter.
    pub fn hidden(&self) -> bool {
        self.flags.deleted || self.flags.draft || self.labels.iter().any(|label| label == "\\Draft")
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Flags {
    /// Those that mean something in the store too.
    pub kept: store::Flags,
    pub deleted: bool,
    pub draft: bool,
}
