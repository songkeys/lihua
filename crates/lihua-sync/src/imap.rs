//! One IMAP connection: the commands sync needs, each with its answer.
//!
//! `async-imap` is here to frame and parse what the server says. Its own
//! commands hide refusals: a search the server refused would look like an
//! empty mailbox, and sync would conclude that all mail is gone.

mod news;

use std::{borrow::Cow, collections::HashSet, future::Future, mem, time::Duration};

use async_imap::{Client, imap_proto};
use imap_proto::{
    AttributeValue, Capability, MailboxDatum, NameAttribute, Outcome, RequestId, Response, ResponseCode, Status,
    StatusAttribute, rfc4315::UidSetMember,
};
use lihua_core::{
    Endpoint, Hosts, Role, Security,
    mime::HEADER,
    store::{self, Flag, ListEntry, Says},
};
use tokio::{
    io::AsyncWriteExt,
    time::{sleep, timeout},
};

use crate::{
    Machine, Shared,
    account::{Folder, PAGE, POLL},
    mailboxes,
    net::{self, Error, Result, Stream, answer, greeting, takes_no_password},
    service::{Fetched, Flags, Listed, News, Opened, Service, Ways},
};

/// How long a server that waited with us may take to say it stopped.
const GOODBYE: Duration = Duration::from_secs(15);

pub struct Imap {
    client: Client<Stream>,
    pub host: String,
    /// How many commands have been sent. Each answer names its command.
    sent: u32,
    capabilities: HashSet<String>,
    /// This is Tencent's server (QQ Mail, Exmail), which has ways of its own.
    pub tencent: bool,
    /// It may show apps only the mail of the last 30 days. That is a setting on
    /// the web pages of Tencent and of NetEase, whose server is a Coremail.
    pub may_hide_old: bool,
    /// The mailbox that is open.
    pub opened: Option<String>,
    /// How many bytes about messages have come, more or less.
    pub read: u64,
}

fn read(flags: &[Cow<str>]) -> Flags {
    let has = |flag: &str| flags.iter().any(|f| f.eq_ignore_ascii_case(flag));
    let kept = store::Flags { seen: has(name(Flag::Seen)), flagged: has(name(Flag::Flagged)) };
    Flags { kept, deleted: has("\\Deleted"), draft: has("\\Draft") }
}

/// What a flag is called on the wire.
fn name(flag: Flag) -> &'static str {
    match flag {
        Flag::Seen => "\\Seen",
        Flag::Flagged => "\\Flagged",
    }
}

/// Lowest uid first, and each once: a flag that changes meanwhile makes the
/// server mention a message twice.
fn in_order(found: &mut Vec<Fetched>) {
    found.sort_by_key(|mail| (mail.uid, mail.text.is_none()));
    found.dedup_by_key(|mail| mail.uid);
}

fn said(outcome: &Outcome) -> String {
    outcome.information.as_deref().unwrap_or("no").to_owned()
}

/// Whether an IMAP server answers here, without logging in.
pub async fn answers(at: &Endpoint) -> Result<()> {
    Imap::greet(at, &Machine::Own).await.map(drop)
}

impl Imap {
    pub async fn connect(hosts: &Hosts, password: &str, machine: &Machine) -> Result<Imap> {
        let mut imap = Imap::greet(&hosts.imap, machine).await?;
        imap.login(hosts, password).await?;
        Ok(imap)
    }

    pub async fn login(&mut self, hosts: &Hosts, password: &str) -> Result<()> {
        if self.has("LOGINDISABLED") {
            return Err(takes_no_password(&hosts.imap));
        }
        let quoted = |text: &str| quoted(&text.replace('\\', r"\\").replace('"', r#"\""#));
        match self.run(&format!("LOGIN {} {}", quoted(&hosts.username), quoted(password)), |_| {}).await {
            Err(Error::Refused(host, said)) => {
                // These say that the server is in trouble, not the password.
                let busy = ["[UNAVAILABLE]", "[INUSE]", "[LIMIT]", "[SERVERBUG]"].iter().any(|c| said.contains(c));
                return Err(if busy { Error::Refused(host, said) } else { Error::Password { host, said } });
            }
            other => other?,
        }
        // It may offer more to a user it knows.
        self.learn().await?;
        if self.has("ID") {
            // NetEase (163, 126, yeah.net) opens no mailbox for a client that
            // does not say who it is.
            let version = env!("CARGO_PKG_VERSION");
            self.run(&format!(r#"ID ("name" "Lihua" "version" "{version}" "vendor" "Lihua")"#), |_| {}).await?;
        }
        Ok(())
    }

    /// Connects as far as knowing what the server offers.
    pub async fn greet(at: &Endpoint, machine: &Machine) -> Result<Imap> {
        let tcp = net::connect(at, machine).await?;
        let stream: Stream = if at.security == Security::Tls { net::secure(tcp, at).await? } else { Box::new(tcp) };
        let (client, host) = (Client::new(stream), at.host.clone());
        let capabilities = HashSet::new();
        let mut imap =
            Imap { client, host, sent: 0, capabilities, tencent: false, may_hide_old: false, opened: None, read: 0 };
        imap.welcome(at).await?;
        if at.security == Security::StartTls {
            imap.run("STARTTLS", |_| {})
                .await
                .map_err(|e| Error::Insecure(at.host.clone(), format!("it offers no STARTTLS ({e})")))?;
            imap.client = Client::new(net::secure(imap.client.into_inner(), at).await?);
        }
        imap.learn().await?;
        Ok(imap)
    }

    async fn welcome(&mut self, at: &Endpoint) -> Result<()> {
        let greeting = greeting(at, self.client.read_response()).await?;
        let why = match greeting.as_ref().map(|greeting| greeting.as_ref().map(|greeting| greeting.parsed())) {
            Ok(Some(Response::Data { status: Status::Ok | Status::PreAuth, outcome })) => {
                self.tencent = said(outcome).contains("QQMail");
                self.may_hide_old = self.tencent || said(outcome).contains("Coremail");
                return Ok(());
            }
            // Too many connections, or closed for the night.
            Ok(Some(Response::Data { outcome, .. })) => return Err(Error::Refused(self.host.clone(), said(outcome))),
            Ok(None) => "it hung up at once".to_owned(),
            _ => format!("what is on port {} does not speak IMAP", at.port),
        };
        Err(Error::Lost(self.host.clone(), why))
    }

    /// Asks what the server offers.
    async fn learn(&mut self) -> Result<()> {
        let mut capabilities = HashSet::new();
        self.run("CAPABILITY", |response| {
            if let Response::Capabilities(all) = response {
                capabilities.extend(all.iter().filter_map(|c| match c {
                    Capability::Atom(name) => Some(name.to_uppercase()),
                    _ => None,
                }));
            }
        })
        .await?;
        self.capabilities = capabilities;
        Ok(())
    }

    /// Whether the server offers an extension.
    pub fn has(&self, capability: &str) -> bool {
        self.capabilities.contains(capability)
    }

    /// Gmail shows labels as mailboxes, so one message is in several.
    pub fn is_gmail(&self) -> bool {
        self.has("X-GM-EXT-1")
    }

    /// Whether the server tells by itself when mail comes. Tencent's tells only
    /// the client that was the last to open the inbox, which may be a phone,
    /// and Yahoo's is two minutes late.
    pub fn can_idle(&self) -> bool {
        self.has("IDLE") && !self.tencent && !self.has("XYMHIGHESTMODSEQ")
    }

    /// How many messages the server takes on in one command (RFC 9738).
    fn limit(&self) -> Option<u32> {
        self.capabilities.iter().find_map(|c| c.strip_prefix("MESSAGELIMIT=")?.parse().ok())
    }

    /// Whether a mailbox that shows this many messages may have older ones.
    /// Yahoo and AOL show no more than their limit: a new message pushes the
    /// oldest out of sight, until a later connection finds room for it.
    pub fn may_hide_some(&self, shown: u32) -> bool {
        // A few may have been deleted since it was full.
        self.limit().is_some_and(|limit| (limit - limit / 10..=limit).contains(&shown))
    }

    /// Reads the next response.
    async fn next<T>(&mut self, read: impl FnOnce(&Response) -> T) -> Result<T> {
        let why = match answer(&self.host, self.client.read_response()).await? {
            Ok(Some(response)) => return Ok(read(response.parsed())),
            Ok(None) => "the server closed it".to_owned(),
            Err(error) => error.to_string().chars().take(300).collect(),
        };
        Err(Error::Lost(self.host.clone(), why))
    }

    async fn write(&mut self, bytes: &[u8]) -> Result<()> {
        let stream = self.client.get_mut();
        let written = async {
            stream.write_all(bytes).await?;
            stream.flush().await
        };
        written.await.map_err(|e| Error::Lost(self.host.clone(), e.to_string()))
    }

    /// Sends a command. Each line of it but the first begins with a literal, for
    /// which the server has to be ready.
    async fn send(&mut self, command: &str) -> Result<RequestId> {
        self.sent += 1;
        let id = RequestId(format!("L{}", self.sent));
        for (i, line) in format!("{} {command}", id.0).split("\r\n").enumerate() {
            if i > 0 {
                self.go_ahead(&id).await?;
            }
            self.write(format!("{line}\r\n").as_bytes()).await?;
        }
        Ok(id)
    }

    /// Sends a command and shows every response to `each`, up to and with the
    /// last. A command the server refuses is an error.
    async fn run(&mut self, command: &str, each: impl FnMut(&Response)) -> Result<()> {
        let id = self.send(command).await?;
        self.finish(&id, each).await
    }

    async fn finish(&mut self, id: &RequestId, mut each: impl FnMut(&Response)) -> Result<()> {
        let host = self.host.clone();
        loop {
            let end = self.next(|response| {
                each(response);
                match response {
                    Response::Done { tag, status: Status::Ok, .. } if tag == id => Some(Ok(())),
                    Response::Done { tag, outcome, .. } if tag == id => {
                        Some(Err(Error::Refused(host.clone(), said(outcome))))
                    }
                    Response::Data { status: Status::Bye, outcome } => {
                        Some(Err(Error::Lost(host.clone(), said(outcome))))
                    }
                    _ => None,
                }
            });
            if let Some(end) = end.await? {
                return end;
            }
        }
    }

    /// Makes a mailbox, and says what it is for, if anything, where the server
    /// listens.
    async fn create(&mut self, name: &str, attribute: Option<&str>) -> Result<()> {
        let mut command = format!("CREATE {}", quoted(name));
        if let Some(attribute) = attribute.filter(|_| self.has("CREATE-SPECIAL-USE")) {
            command.push_str(&format!(" (USE ({attribute}))"));
        }
        self.run(&command, |_| {}).await?;
        self.subscribe(name, true).await
    }

    /// Other clients list the mailboxes the user is subscribed to.
    async fn subscribe(&mut self, name: &str, on: bool) -> Result<()> {
        let command = if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" };
        match self.run(&format!("{command} {}", quoted(name)), |_| {}).await {
            Err(Error::Refused(..)) => Ok(()),
            other => other,
        }
    }

    /// Why a folder cannot be called what the user wants.
    fn unfit(&self, listed: &[Listed]) -> Error {
        let delimiter = listed.iter().find_map(|m| m.delimiter.as_deref()).unwrap_or_default();
        Error::Refused(self.host.clone(), format!("no name can have a {delimiter:?} in it there"))
    }

    /// Opens a mailbox in which nothing is to change.
    pub async fn look_into(&mut self, name: &str) -> Result<Opened> {
        self.enter("EXAMINE", name).await
    }

    async fn enter(&mut self, how: &str, name: &str) -> Result<Opened> {
        self.opened = None;
        let mut opened = Opened::default();
        let condstore = if self.has("CONDSTORE") { " (CONDSTORE)" } else { "" };
        self.run(&format!("{how} {}{condstore}", quoted(name)), |response| match response {
            Response::MailboxData(MailboxDatum::Exists(count)) => opened.exists = *count,
            Response::Data { outcome, .. } | Response::Done { outcome, .. } => match outcome.code {
                Some(ResponseCode::UidValidity(validity)) => opened.uid_validity = validity,
                Some(ResponseCode::UidNext(next)) => opened.uid_next = next,
                Some(ResponseCode::HighestModSeq(seq)) if seq > 0 => opened.mod_seq = Some(seq as i64),
                _ => {}
            },
            _ => {}
        })
        .await?;
        self.opened = Some(name.to_owned());
        Ok(opened)
    }

    /// The messages with these numbers, with their flags and dates.
    async fn page(&mut self, from: u32, to: u32) -> Result<Vec<Fetched>> {
        self.fetch_range("FETCH", from, &to.to_string(), "(UID FLAGS INTERNALDATE)", |mail| mail.number).await
    }

    /// The messages from this uid on, with their flags: all of them, or only
    /// those that are new or have changed `since` (CONDSTORE). Whatever the
    /// uid, all of them include the last message of the mailbox.
    async fn flags(&mut self, from: u32, since: Option<i64>) -> Result<Vec<Fetched>> {
        let since = since.map(|mod_seq| format!(" (CHANGEDSINCE {mod_seq})")).unwrap_or_default();
        self.fetch_range("UID FETCH", from, "*", &format!("(UID FLAGS){since}"), |mail| mail.uid).await
    }

    /// The messages between two uids that have these words.
    pub async fn search(&mut self, first: u32, last: u32, says: &Says) -> Result<Vec<u32>> {
        // Gmail finds a phrase only the way one searches on its web page. That looks
        // at whoever is on a letter too, as its BODY does.
        let what = if self.is_gmail() { format!("X-GM-RAW {}", string(&for_gmail(says))) } else { keys(says) };
        // Not every server takes this where it says nothing.
        let charset = if what.is_ascii() { "" } else { "CHARSET UTF-8 " };
        let mut found = vec![];
        self.run(&format!("UID SEARCH {charset}UID {first}:{last} {what}"), |response| {
            if let Response::MailboxData(MailboxDatum::Search(uids)) = response {
                found.extend_from_slice(uids);
            }
        })
        .await?;
        Ok(found)
    }

    /// Asks about every message between two places. A server with a limit may
    /// answer for the newest only, and has to be asked again for the others.
    async fn fetch_range(
        &mut self,
        command: &str,
        from: u32,
        to: &str,
        what: &str,
        place: fn(&Fetched) -> u32,
    ) -> Result<Vec<Fetched>> {
        let mut found = self.fetch(&format!("{command} {from}:{to} {what}")).await?;
        let mut answers = found.len();
        while self.limit().is_some_and(|limit| answers >= limit as usize)
            && let Some(first) = found.first().map(place).filter(|first| *first > from)
        {
            let older = self.fetch(&format!("{command} {from}:{} {what}", first - 1)).await?;
            answers = older.len();
            found.extend(older);
            in_order(&mut found);
        }
        Ok(found)
    }

    /// Downloads messages without marking them read: all of them, or the
    /// `length` bytes from `start` on.
    async fn parts(&mut self, uids: &[u32], part: Option<(u32, u32)>) -> Result<Vec<Fetched>> {
        let part = part.map(|(start, length)| format!("<{start}.{length}>")).unwrap_or_default();
        self.texts(uids, &format!("UID BODY.PEEK[]{part}")).await
    }

    async fn texts(&mut self, uids: &[u32], what: &str) -> Result<Vec<Fetched>> {
        let mut found = vec![];
        for set in self.sets(uids) {
            found.extend(self.fetch(&format!("UID FETCH {set} ({what})")).await?);
        }
        // News about other messages looks much the same, but has no text.
        found.retain(|mail| mail.text.is_some());
        Ok(found)
    }

    /// Runs a command that asks about messages. Lowest uid first.
    async fn fetch(&mut self, command: &str) -> Result<Vec<Fetched>> {
        let mut found = vec![];
        self.run(command, |response| {
            let Response::Fetch(number, values) = response else { return };
            let mut mail = Fetched { number: *number, ..Fetched::default() };
            for value in values {
                match value {
                    AttributeValue::Uid(uid) => mail.uid = *uid,
                    AttributeValue::Flags(flags) => mail.flags = read(flags),
                    AttributeValue::InternalDate(date) => mail.received = timestamp(date),
                    AttributeValue::Rfc822Size(size) => mail.size = *size,
                    // In quotes, a backslash comes as two.
                    AttributeValue::GmailLabels(labels) => {
                        mail.labels = labels.iter().map(|label| label.replace(r"\\", r"\")).collect();
                    }
                    AttributeValue::BodySection { data, .. } => {
                        mail.text = Some(data.as_deref().unwrap_or_default().to_vec());
                    }
                    _ => {}
                }
            }
            if mail.uid > 0 {
                found.push(mail);
            }
        })
        .await?;
        let texts = found.iter().filter_map(|mail| mail.text.as_ref());
        self.read += (texts.map(Vec::len).sum::<usize>() + 100 * found.len()) as u64;
        in_order(&mut found);
        Ok(found)
    }

    /// Uids as sets for a command. Tencent reads a set only up to its first
    /// comma, so there each range needs a command of its own.
    fn sets(&self, uids: &[u32]) -> Vec<String> {
        let ranges = ranges(uids);
        if self.tencent { ranges } else { vec![ranges.join(",")] }
    }

    async fn send_on(&mut self, how: &str, uids: &[u32], to: &str) -> Result<Vec<(u32, u32)>> {
        let mut new = vec![];
        for set in self.sets(uids) {
            self.run(&format!("UID {how} {set} {}", quoted(to)), |response| {
                if let Response::Data { outcome, .. } | Response::Done { outcome, .. } = response
                    && let Some(ResponseCode::CopyUid(_, from, to)) = &outcome.code
                {
                    new.extend(spread(from).zip(spread(to)));
                }
            })
            .await?;
        }
        Ok(new)
    }

    /// Waits until the server is ready for the rest of a command.
    async fn go_ahead(&mut self, id: &RequestId) -> Result<()> {
        loop {
            let answer = self.next(|response| match response {
                Response::Continue(_) => Some(None),
                Response::Done { tag, outcome, .. } if tag == id => Some(Some(said(outcome))),
                _ => None,
            });
            match answer.await? {
                Some(None) => return Ok(()),
                Some(Some(said)) => return Err(Error::Refused(self.host.clone(), said)),
                None => {}
            }
        }
    }

    /// Waits until something happens in the mailbox that is open, or `until`
    /// is over. True when something happened.
    async fn idle(&mut self, until: impl Future<Output = ()>) -> Result<bool> {
        let id = self.send("IDLE").await?;
        self.go_ahead(&id).await?;
        tokio::pin!(until);
        let lost = |why: &str| Error::Lost(self.host.clone(), why.to_owned());
        let news = loop {
            // Nothing comes for minutes here, and that is as it should be.
            let response = tokio::select! {
                response = self.client.read_response() => response,
                () = &mut until => break false,
            };
            let response = response.map_err(|e| lost(&e.to_string()))?.ok_or_else(|| lost("the server closed it"))?;
            match response.parsed() {
                Response::MailboxData(MailboxDatum::Exists(_)) | Response::Expunge(_) | Response::Fetch(..) => {
                    break true;
                }
                Response::Data { status: Status::Bye, outcome } => return Err(lost(&said(outcome))),
                // Some servers end it themselves after a while.
                Response::Done { tag, .. } if *tag == id => return Ok(false),
                _ => {}
            }
        };
        let end = async {
            self.write(b"DONE\r\n").await?;
            self.finish(&id, |_| {}).await
        };
        match timeout(GOODBYE, end).await {
            Ok(end) => end.map(|()| news),
            Err(_) => Err(Error::Lost(self.host.clone(), "it stopped answering".into())),
        }
    }
}

impl Service for Imap {
    fn host(&self) -> &str {
        &self.host
    }

    fn ways(&self) -> Ways {
        let Imap { tencent, may_hide_old, .. } = *self;
        Ways { gmail: self.is_gmail(), tencent, may_hide_old, microsoft: false }
    }

    fn asks_every(&self) -> Option<Duration> {
        (!self.can_idle()).then_some(POLL)
    }

    fn take_read(&mut self) -> u64 {
        mem::take(&mut self.read)
    }

    /// Where the server can, it also says how each of them is now (RFC 5819), which
    /// saves opening those that are as they were.
    async fn list(&mut self) -> Result<Vec<Listed>> {
        let mut found: Vec<Listed> = vec![];
        let mut asked = vec![];
        // Many say what a mailbox is for without being asked. But Gmail stops
        // doing so once it is asked for anything else.
        if self.has("SPECIAL-USE") && self.has("LIST-EXTENDED") {
            asked.push("SPECIAL-USE");
        }
        if self.has("LIST-STATUS") && self.has("CONDSTORE") {
            asked.push("STATUS (MESSAGES UIDNEXT UIDVALIDITY HIGHESTMODSEQ)");
        }
        let mut command = r#"LIST "" "*""#.to_owned();
        if !asked.is_empty() {
            command.push_str(&format!(" RETURN ({})", asked.join(" ")));
        }
        self.run(&command, |response| match response {
            Response::MailboxData(MailboxDatum::List(data)) => found.push(Listed {
                name: data.name.to_string(),
                delimiter: data.delimiter.as_ref().map(ToString::to_string),
                attributes: data.name_attributes.iter().map(|a| a.clone().into_owned()).collect(),
                status: None,
            }),
            Response::MailboxData(MailboxDatum::Status { mailbox, status }) => {
                let mut now = Opened::default();
                for said in status {
                    match said {
                        StatusAttribute::Messages(count) => now.exists = *count,
                        StatusAttribute::UidNext(next) => now.uid_next = *next,
                        StatusAttribute::UidValidity(validity) => now.uid_validity = *validity,
                        StatusAttribute::HighestModSeq(seq) if *seq > 0 => now.mod_seq = Some(*seq as i64),
                        _ => {}
                    }
                }
                found.iter_mut().filter(|listed| listed.name == *mailbox).for_each(|listed| listed.status = Some(now));
            }
            // Dovecot goes on listing a mailbox that was deleted while another is
            // in it, and only says so in place of its status.
            Response::Data { status: Status::No, outcome } if said(outcome).contains("Mailbox doesn't exist") => {
                found.iter_mut().next_back().into_iter().for_each(|it| it.attributes.push(NameAttribute::NoSelect));
            }
            _ => {}
        })
        .await?;
        Ok(found)
    }

    fn entries(&self, listed: &[Listed]) -> Vec<ListEntry> {
        mailboxes::entries(listed, self.is_gmail())
    }

    async fn make_for(&mut self, role: Role, listed: &[Listed]) -> Result<Option<String>> {
        let (name, attribute) = mailboxes::new(role);
        let mut made = self.create(name, Some(attribute)).await;
        // Some want every mailbox under the inbox. Tencent may have made it
        // before, and only hide it.
        if matches!(made, Err(Error::Refused(..))) && !self.tencent {
            made = self.create(&mailboxes::under_inbox(name, listed), Some(attribute)).await;
        }
        match made {
            Err(Error::Refused(_, said)) => Ok((!self.tencent).then_some(said)),
            made => made.map(|()| None),
        }
    }

    async fn make(&mut self, folder: &str, listed: &[Listed]) -> Result<String> {
        let (place, other) = mailboxes::places(folder, listed).ok_or_else(|| self.unfit(listed))?;
        match (self.create(&place, None).await, other) {
            (Err(Error::Refused(..)), Some(other)) => self.create(&other, None).await.map(|()| other),
            (made, _) => made.map(|()| place),
        }
    }

    async fn rename(&mut self, name: &str, folder: &str, listed: &[Listed]) -> Result<String> {
        let to = mailboxes::renamed(name, folder, listed).ok_or_else(|| self.unfit(listed))?;
        self.run(&format!("RENAME {} {}", quoted(name), quoted(&to)), |_| {}).await?;
        self.subscribe(name, false).await?;
        self.subscribe(&to, true).await?;
        Ok(to)
    }

    fn place(&self, name: Option<&str>, folder: &str, listed: &[Listed]) -> Option<String> {
        match name {
            Some(name) => mailboxes::renamed(name, folder, listed),
            None => mailboxes::places(folder, listed).map(|(place, _)| place),
        }
    }

    async fn delete(&mut self, name: &str) -> Result<()> {
        self.run(&format!("DELETE {}", quoted(name)), |_| {}).await?;
        self.subscribe(name, false).await
    }

    async fn open(&mut self, name: &str) -> Result<Opened> {
        self.enter("SELECT", name).await
    }

    fn opened(&self) -> Option<&str> {
        self.opened.as_deref()
    }

    async fn news(&mut self, shared: &Shared, folder: &mut Folder, opened: Opened) -> Result<News> {
        let known = shared.store().uids(folder.mailbox.id)?;
        self.look(folder, opened, &known).await
    }

    async fn older(&mut self, folder: &mut Folder, opened: Opened) -> Result<Vec<u32>> {
        // What was deleted since has moved the others up. So this may show some
        // for the second time, but none are left out.
        let last = folder.mailbox.older.min(opened.exists);
        let first = last.saturating_sub(PAGE - 1).max(1);
        let page = if last > 0 { self.page(first, last).await? } else { vec![] };
        folder.mailbox.older = first - 1;
        Ok(page.iter().filter(|mail| !mail.hidden()).map(|mail| mail.uid).collect())
    }

    async fn all(&mut self) -> Result<Vec<Fetched>> {
        self.flags(1, None).await
    }

    async fn oldest(&mut self) -> Result<Option<i64>> {
        Ok(self.page(1, 1).await?.iter().find_map(|mail| mail.received))
    }

    async fn listed(&mut self, uids: &[u32]) -> Result<Vec<u32>> {
        let mut found = vec![];
        for set in self.sets(uids) {
            found.extend(self.fetch(&format!("UID FETCH {set} (UID FLAGS)")).await?);
        }
        Ok(found.into_iter().map(|mail| mail.uid).collect())
    }

    async fn summaries(&mut self, uids: &[u32]) -> Result<Vec<Fetched>> {
        let labels = if self.is_gmail() { " X-GM-LABELS" } else { "" };
        let what = format!("UID FLAGS INTERNALDATE RFC822.SIZE{labels} BODY.PEEK[HEADER.FIELDS ({HEADER})]");
        self.texts(uids, &what).await
    }

    async fn bodies(&mut self, uids: &[u32], most: Option<u32>) -> Result<Vec<Fetched>> {
        self.parts(uids, most.map(|most| (0, most))).await
    }

    /// It comes in parts.
    async fn whole(&mut self, uid: u32) -> Result<Option<Vec<u8>>> {
        const PART: u32 = 1 << 20;
        let mut raw = vec![];
        loop {
            let part = self.parts(&[uid], Some((raw.len() as u32, PART))).await?.pop();
            let part = part.and_then(|mail| mail.text).unwrap_or_default();
            raw.extend_from_slice(&part);
            if part.len() < PART as usize {
                return Ok((!raw.is_empty()).then_some(raw));
            }
        }
    }

    async fn mark(&mut self, uids: &[u32], flag: Flag, on: bool) -> Result<()> {
        let sign = if on { '+' } else { '-' };
        for set in self.sets(uids) {
            self.run(&format!("UID STORE {set} {sign}FLAGS.SILENT ({})", name(flag)), |_| {}).await?;
        }
        Ok(())
    }

    async fn transfer(&mut self, uids: &[u32], to: &str, stay: bool) -> Result<Vec<(u32, u32)>> {
        if self.has("MOVE") && !stay {
            return self.send_on("MOVE", uids, to).await;
        }
        let new = self.send_on("COPY", uids, to).await?;
        if !stay {
            self.remove(uids).await?;
        }
        Ok(new)
    }

    async fn remove(&mut self, uids: &[u32]) -> Result<()> {
        for set in self.sets(uids) {
            self.run(&format!("UID STORE {set} +FLAGS.SILENT (\\Deleted)"), |_| {}).await?;
            // Without UIDPLUS they stay behind, marked as deleted: a bare
            // EXPUNGE would also remove what others have marked.
            if self.has("UIDPLUS") {
                self.run(&format!("UID EXPUNGE {set}"), |_| {}).await?;
            }
        }
        Ok(())
    }

    async fn delete_thrown(&mut self, uids: &[u32]) -> Result<()> {
        self.remove(uids).await?;
        // There, what others have marked was to go as well.
        if self.has("UIDPLUS") { Ok(()) } else { self.run("EXPUNGE", |_| {}).await }
    }

    async fn append(&mut self, mailbox: &str, is_draft: bool, raw: &[u8]) -> Result<Option<u32>> {
        let flags = if is_draft { "\\Draft \\Seen" } else { "\\Seen" };
        let id = self.send(&format!("APPEND {} ({flags}) {{{}}}", quoted(mailbox), raw.len())).await?;
        self.go_ahead(&id).await?;
        self.write(raw).await?;
        self.write(b"\r\n").await?;
        let mut uid = None;
        self.finish(&id, |response| {
            if let Response::Data { outcome, .. } | Response::Done { outcome, .. } = response
                && let Some(ResponseCode::AppendUid(_, uids)) = &outcome.code
            {
                uid = spread(uids).next();
            }
        })
        .await?;
        Ok(uid)
    }

    async fn rest(&mut self, until: impl Future<Output = ()>) -> Result<bool> {
        if self.can_idle() {
            return self.idle(until).await;
        }
        until.await;
        Ok(false)
    }

    async fn leave(mut self) {
        tokio::select! {
            _ = self.run("LOGOUT", |_| {}) => {}
            () = sleep(Duration::from_secs(2)) => {}
        }
    }
}

/// Text as an argument. Mailboxes are kept as the server wrote them, so what
/// needs a backslash there has one.
fn quoted(name: &str) -> String {
    format!("\"{name}\"")
}

/// Any words as an argument, those of somebody else too: they stay in it.
fn string(words: &str) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().all(|c| matches!(c, ' '..='~') && c != '"' && c != '\\') {
        return quoted(&words);
    }
    format!("{{{}}}\r\n{words}", words.len())
}

/// What to look for, the way one writes it in Gmail's own search.
fn for_gmail(says: &Says) -> String {
    let all = |all: &[Says]| all.iter().map(for_gmail).collect::<Vec<_>>().join(" ");
    match says {
        Says::This { words, .. } => quoted(words),
        Says::All(these) => format!("({})", all(these)),
        Says::Any(these) => format!("{{{}}}", all(these)),
    }
}

/// The same as search keys.
fn keys(says: &Says) -> String {
    match says {
        Says::This { words, .. } => format!("BODY {}", string(words)),
        Says::All(these) => format!("({})", these.iter().map(keys).collect::<Vec<_>>().join(" ")),
        Says::Any(these) => these.iter().map(keys).reduce(|a, b| format!("OR {a} {b}")).unwrap_or_default(),
    }
}

/// Uids as ranges without gaps: `4:7` and `9`.
fn ranges(uids: &[u32]) -> Vec<String> {
    let mut uids = uids.to_vec();
    uids.sort_unstable();
    let mut ranges: Vec<(u32, u32)> = vec![];
    for uid in uids {
        match ranges.last_mut() {
            Some((_, last)) if uid <= *last + 1 => *last = uid,
            _ => ranges.push((uid, uid)),
        }
    }
    let text = |(first, last)| if first == last { format!("{first}") } else { format!("{first}:{last}") };
    ranges.into_iter().map(text).collect()
}

fn spread(set: &[UidSetMember]) -> impl Iterator<Item = u32> {
    set.iter().flat_map(|member| match member {
        UidSetMember::UidRange(range) => range.clone(),
        UidSetMember::Uid(uid) => *uid..=*uid,
    })
}

/// `17-Jul-2026 02:44:25 -0700`, in milliseconds since 1970.
fn timestamp(date: &str) -> Option<i64> {
    let time = jiff::fmt::strtime::parse("%d-%b-%Y %H:%M:%S %z", date.trim()).ok()?.to_timestamp().ok()?;
    Some(time.as_millisecond())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uids_are_named_in_ranges() {
        assert_eq!(ranges(&[9, 4, 5, 7, 6]), ["4:7", "9"]);
        assert_eq!(ranges(&[3]), ["3"]);
    }

    #[test]
    fn reads_the_dates_servers_write() {
        assert_eq!(timestamp("17-Jul-1996 02:44:25 -0700"), Some(837_596_665_000));
        assert_eq!(timestamp(" 7-Jul-1996 02:44:25 +0000"), Some(836_707_465_000));
    }
}
