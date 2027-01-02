use std::collections::BTreeMap;

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{Error, body::Document, compose};

/// An enum whose variants have one name everywhere: in the database, in JSON
/// and on the command line.
macro_rules! named {
    ($(#[$meta:meta])* $name:ident { $($(#[$about:meta])* $variant:ident = $text:literal),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum $name { $($(#[$about])* #[serde(rename = $text)] $variant),* }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),*];

            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),* }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.pad(self.as_str())
            }
        }

        impl std::str::FromStr for $name {
            type Err = Error;
            fn from_str(text: &str) -> crate::Result<Self> {
                match text {
                    $($text => Ok($name::$variant),)*
                    _ => {
                        let names: Vec<_> = Self::ALL.iter().map(|n| n.as_str()).collect();
                        Err(Error::Refused(format!("{text:?} is not one of {}", names.join(", "))))
                    }
                }
            }
        }

        impl ToSql for $name {
            fn to_sql(&self, column: Assign) -> rusqlite::Result<()> {
                self.as_str().to_sql(column)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                value.as_str()?.parse().map_err(|e: Error| FromSqlError::Other(Box::new(e)))
            }
        }
    };
}

named! {
    /// Where a conversation is. The first three are the whole system; the
    /// others are what falls outside it.
    Place {
        Inbox = "inbox",
        Later = "later",
        Done = "done",
        /// Someone new wrote. It waits until the user lets them in.
        Screener = "screener",
        Spam = "spam",
        Trash = "trash",
    }
}

named! {
    /// What a mailbox on the server is for (RFC 6154).
    Role {
        Inbox = "inbox",
        /// Where done mail goes. On Gmail this is All Mail.
        Archive = "archive",
        Sent = "sent",
        Drafts = "drafts",
        Spam = "spam",
        Trash = "trash",
        Other = "other",
    }
}

impl Place {
    /// Whether what is there was thrown away, by the user or as spam.
    pub fn is_thrown(self) -> bool {
        matches!(self, Place::Spam | Place::Trash)
    }
}

impl Role {
    /// Whether what is there was thrown away, by the user or as spam.
    pub fn is_thrown(self) -> bool {
        matches!(self, Role::Spam | Role::Trash)
    }
}

named! {
    /// Who, or what, wrote a message.
    Kind {
        Person = "person",
        /// Carries a one-time code.
        Code = "code",
        /// A receipt, an alert, a pull request: a machine telling the user
        /// about something they did or follow.
        Notice = "notice",
        Newsletter = "newsletter",
        /// A letter of the user's that could not be delivered. That is as much
        /// their own affair as what people write.
        Returned = "returned",
        /// Asks the user to a meeting, moves it or calls it off, whoever or
        /// whatever sent it.
        Invitation = "invitation",
    }
}

named! {
    /// What a letter about a meeting is for (RFC 5546).
    Method {
        /// It asks the user to come, or tells them what has changed.
        Request = "request",
        Cancel = "cancel",
        /// It tells the organizer who comes.
        Reply = "reply",
    }
}

named! {
    /// Whether somebody comes to a meeting.
    Answer {
        Accepted = "accepted",
        Tentative = "tentative",
        Declined = "declined",
    }
}

named! {
    /// How the user can deal with a letter right where they are told of it.
    Way {
        /// Copies its code.
        Copy = "copy",
        /// Lets somebody new in,
        Welcome = "welcome",
        /// or turns them away.
        Block = "block",
        /// Says to whoever invites them if they come.
        Accepted = "accepted",
        Tentative = "tentative",
        Declined = "declined",
        Reply = "reply",
        Done = "done",
    }
}

impl Way {
    pub fn answer(self) -> Option<Answer> {
        match self {
            Way::Accepted => Some(Answer::Accepted),
            Way::Tentative => Some(Answer::Tentative),
            Way::Declined => Some(Answer::Declined),
            _ => None,
        }
    }
}

named! {
    Every {
        Day = "day",
        Week = "week",
        Month = "month",
        Year = "year",
    }
}

named! {
    /// How far an agent may go. Each level includes the ones before it.
    Level {
        Off = "off",
        /// List, search and read.
        Read = "read",
        /// Done, Later, folders, pin, mute, note.
        Triage = "triage",
        /// Write letters and send them. The user has a minute to stop each.
        Send = "send",
    }
}

named! {
    /// What of the mail that comes to an account the user is told of at once.
    /// Each has less than the one before it.
    Notify {
        /// All that waits for the user, whoever or whatever sent it.
        Everything = "everything",
        /// What people write, invitations, codes, and what of the user's own
        /// comes back.
        People = "people",
        /// Of that, what those write whom the user has written to.
        Known = "known",
        /// Of that, codes and what comes back. All of these have what priority
        /// senders write, be they people or not.
        Priority = "priority",
        Nothing = "nothing",
    }
}

named! {
    /// A draft's way out. It only ever leaves through `Queued`, and `Unsure`
    /// is never retried by itself: the message may have been delivered.
    DraftState {
        Editing = "editing",
        /// An agent wrote it and it is not on its way, be it that the user
        /// stopped it: it is theirs to read, to send or to do without.
        Waiting = "waiting",
        Queued = "queued",
        Sending = "sending",
        /// It is among the messages now.
        Sent = "sent",
        Failed = "failed",
        /// The connection broke while the server was taking it.
        Unsure = "unsure",
        /// The user said no, with `feedback` saying why.
        Declined = "declined",
    }
}

named! {
    /// How much of a message is on this machine, beside the facts about it.
    #[derive(Default)]
    Held {
        #[default]
        Nothing = "nothing",
        /// The rest of a long one was not fetched yet.
        Beginning = "beginning",
        Whole = "whole",
    }
}

named! {
    DraftKind {
        New = "new",
        Reply = "reply",
        Forward = "forward",
    }
}

named! {
    /// What was done, in the activity log.
    Verb {
        Done = "done",
        Inbox = "inbox",
        Later = "later",
        Spam = "spam",
        Trash = "trash",
        Read = "read",
        Unread = "unread",
        Pin = "pin",
        Unpin = "unpin",
        /// Put into a folder of the user's.
        File = "file",
        /// Taken out of one.
        Unfile = "unfile",
        Mute = "mute",
        Unmute = "unmute",
        Note = "note",
        /// Wrote or changed a draft.
        Draft = "draft",
        Send = "send",
        Decline = "decline",
        /// Let a new sender in.
        Welcome = "welcome",
        /// Turned a sender away.
        Block = "block",
        /// Had what a sender writes come before all other mail, or no longer.
        Prioritize = "prioritize",
        Deprioritize = "deprioritize",
        Unsubscribe = "unsubscribe",
        /// Moved a sender between people and machines.
        Sort = "sort",
        /// Looked through the letters in a place. This and what follows is what
        /// an agent only reads.
        List = "list",
        Search = "search",
        /// Read a conversation.
        Open = "open",
        /// Took a file out of a letter.
        Fetch = "fetch",
    }
}

named! {
    Security {
        /// TLS from the first byte.
        Tls = "tls",
        StartTls = "starttls",
        /// No encryption, for a server on this machine.
        Plain = "plain",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// Empty when the mail gives only the address.
    pub name: String,
    pub address: String,
}

impl Person {
    pub fn new(name: impl Into<String>, address: impl Into<String>) -> Self {
        Person { name: name.into(), address: address.into() }
    }

    /// The name, or the address's local part without one.
    pub fn display(&self) -> &str {
        if self.name.is_empty() { self.address.split('@').next().unwrap_or_default() } else { &self.name }
    }

    /// The same for whoever sent a letter: a machine without a name is known by
    /// its domain, for `no-reply` says nothing.
    pub fn sender(&self, kind: Kind) -> &str {
        match self.address.rsplit_once('@') {
            Some((_, domain)) if self.name.is_empty() && !matches!(kind, Kind::Person | Kind::Invitation) => domain,
            _ => self.display(),
        }
    }
}

/// `Name <address>`, or the address alone.
impl std::fmt::Display for Person {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.name.is_empty() { f.write_str(&self.address) } else { write!(f, "{} <{}>", self.name, self.address) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
    pub security: Security,
}

/// How to reach an account's mail. What lets Lihua in is kept somewhere else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Server {
    /// Over IMAP and SMTP, with a password.
    Hosts(Hosts),
    /// Over Microsoft Graph, with a token that Microsoft gave when the user signed
    /// in there. It takes the place of a password everywhere.
    Microsoft { microsoft: Microsoft },
}

impl Server {
    /// Whether it files sent mail by itself.
    pub fn keeps_sent(&self) -> bool {
        match self {
            Server::Hosts(hosts) => hosts.keeps_sent,
            Server::Microsoft { .. } => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hosts {
    pub username: String,
    pub imap: Endpoint,
    pub smtp: Endpoint,
    /// The server files sent mail by itself (Gmail).
    pub keeps_sent: bool,
}

/// Whose mailbox it is at Microsoft. An address may be somebody else's one day, and
/// these never are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Microsoft {
    /// The company or school that has the user, or the one that stands for all
    /// personal accounts.
    pub tenant: String,
    pub user: String,
}

/// What went wrong with a mail server or a Lihua server, for the app to say in
/// the user's language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    #[serde(deserialize_with = "known_or_other")]
    pub kind: ProblemKind,
    /// The server it is about, or the address that the server does not know.
    pub host: Option<String>,
    /// The server's own words, or the keychain's.
    pub said: Option<String>,
    /// The same as an English sentence, for the command line.
    pub text: String,
}

/// A newer server may tell of a kind that this version has no words for.
fn known_or_other<'de, D: Deserializer<'de>>(from: D) -> Result<ProblemKind, D::Error> {
    Ok(String::deserialize(from)?.parse().unwrap_or(ProblemKind::Other))
}

named! {
    ProblemKind {
        /// This machine has no connection.
        Offline = "offline",
        /// There is no such host, or this machine is offline.
        Unknown = "unknown",
        Unreachable = "unreachable",
        /// The host shows a certificate that cannot be trusted.
        Certificate = "certificate",
        /// There is no secure connection to it for another reason.
        Insecure = "insecure",
        /// It is in a private network, where a server does not go for anyone.
        Private = "private",
        /// It refused the user name or the password.
        Password = "password",
        /// It lets apps in only through a sign-in page of its own.
        NoPasswords = "noPasswords",
        /// Microsoft wants the user to sign in on its page once more.
        Expired = "expired",
        /// Somebody signed in at Microsoft whose mail is somewhere else.
        NoMailbox = "noMailbox",
        /// Somebody signed in at Microsoft who is not whose account it is here.
        SomebodyElse = "somebodyElse",
        /// The keychain has no password for this account.
        NoPassword = "noPassword",
        /// The keychain did not work.
        Keychain = "keychain",
        /// The server is there and said no.
        Refused = "refused",
        /// It takes no letter as large as this one.
        TooLarge = "tooLarge",
        /// It knows nobody at one of the addresses.
        NoSuchAddress = "noSuchAddress",
        /// The connection broke.
        Lost = "lost",
        /// The message is not there any more.
        Gone = "gone",
        /// The server does not show the mailbox a change needs. Tencent's (QQ
        /// Mail, Exmail) hide the user's own until told not to.
        Hidden = "hidden",
        /// The server may have older mail in a folder than it shows apps. It would
        /// be lost if the folder was deleted from here.
        HidesOld = "hidesOld",
        /// The server would delete other folders with this one, for they are in it.
        HasOthers = "hasOthers",
        /// Lihua stopped while the letter was being sent.
        Interrupted = "interrupted",
        /// What answers there is no Lihua server.
        NotLihua = "notLihua",
        /// The Lihua server does not know this device any more.
        SignedOut = "signedOut",
        /// It takes new people only with an invitation.
        Uninvited = "uninvited",
        /// The code to come in with is wrong, was used, or is too old.
        WrongCode = "wrongCode",
        /// Somebody has tried too often to sign in to this mailbox.
        TooOften = "tooOften",
        /// The Lihua server has the mail of this mailbox already, so that of a
        /// computer cannot move there.
        LivesThere = "livesThere",
        /// The Lihua server has this mailbox, but it signs nobody in.
        Shut = "shut",
        /// The user has been there before, but this does not lead to their mail.
        Stranger = "stranger",
        /// It runs a version of Lihua that keeps mail differently.
        OtherVersion = "otherVersion",
        Other = "other",
    }
}

/// What happens to the mail by itself, for the app to tell the user.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Event {
    /// The store changed.
    Changed,
    /// Mail came that the user should hear about.
    Arrived {
        thread_id: String,
        message_id: String,
    },
    /// A conversation is back that the user had put off until now.
    Due {
        thread_id: String,
    },
    /// How far the first sync of an account is.
    Progress {
        account_id: String,
        done: u32,
        total: u32,
    },
    Sent {
        draft_id: String,
        thread_id: String,
    },
    /// A draft did not go out, or nobody can say whether it did. Nothing is
    /// said of one that only waits for a connection.
    NotSent {
        draft_id: String,
        error: Problem,
    },
    /// The server did not do something that the user has done here, and it was
    /// taken back. `id` is what it went by in the log.
    Refused {
        id: String,
        why: String,
    },
    /// The mail server did not make, rename or delete a folder, and it is again as
    /// it was.
    FolderRefused {
        folder: String,
        error: Problem,
    },
    /// How far the mail of this computer is on its way to a server: that is
    /// signing in to `account`, or has so much of the mail, up to 1.
    Moving {
        account: Option<String>,
        share: f64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub email: String,
    /// The user's name on the mail they send.
    pub name: String,
    /// What the app calls the account: Personal, Work.
    pub label: String,
    /// Which of the theme's account colors marks it.
    pub color: u32,
    /// The [`Signature`] that its letters end with, by its id. Empty for none.
    pub signature: String,
    /// Other addresses its mail comes to, which the user may write from too.
    pub aliases: Vec<String>,
    /// The most any agent may do with this account.
    pub agent_level: Level,
    pub notify: Notify,
    /// Whether the user signs in to their server with it. Whoever has its
    /// password then sees all of the accounts.
    pub signs_in: bool,
    /// `None` for an account of the sample mailbox: nothing leaves the machine.
    pub server: Option<Server>,
    pub synced_at: Option<i64>,
    /// Why the last sync failed, or why the server does not take a change.
    pub error: Option<Problem>,
    /// How far back all of its mail is here with what it says. `None` when
    /// nothing is missing.
    pub reaches: Option<i64>,
    /// How much older spam and deleted mail only the mail server has.
    pub older_spam: u32,
    pub older_trash: u32,
    /// The user's folders at the mail service, by name. A `/` is between one and
    /// the one it is in.
    pub folders: Vec<String>,
    /// They are labels, as on Gmail: a letter can have several.
    pub labels: bool,
}

impl Account {
    /// Every address of this account, the one it signs in with first.
    pub fn addresses(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.email).chain(&self.aliases)
    }
}

/// What the user ends their letters with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Signature {
    pub id: String,
    /// Markdown, as in a draft, or the user's own HTML.
    pub body: String,
    pub html: bool,
    /// The pictures that it shows, by their ids.
    pub files: Vec<DraftFile>,
}

impl Signature {
    /// What it says.
    pub fn document(&self) -> Document {
        if self.html { Document::from_html(&self.body) } else { compose::markdown(&self.body) }
    }
}

/// What there is to know about a conversation, in one line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub text: String,
    /// Who wrote it, if not the user.
    pub agent: Option<String>,
    pub at: i64,
}

/// A conversation as a list shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Thread {
    pub id: String,
    pub account_id: String,
    pub place: Place,
    pub kind: Kind,
    /// Who wrote, each once, whoever wrote last at the end. An empty name is
    /// the user.
    pub senders: Vec<String>,
    /// Whom the letter it is listed for went to, if the user wrote that: in
    /// Sent, and as long as nobody has answered.
    pub recipients: Vec<String>,
    /// The address of the last person who wrote other than the user, or of whom
    /// the user wrote to as long as nobody else has.
    pub address: String,
    pub subject: String,
    pub snippet: String,
    pub date: i64,
    pub unread: bool,
    pub pinned: bool,
    /// The address of the priority sender who wrote last in it, if one did.
    pub priority: Option<String>,
    /// The user's folders that some of it is in, by name.
    pub folders: Vec<String>,
    pub muted: bool,
    /// How many messages it holds.
    pub count: u32,
    pub has_attachments: bool,
    pub later_until: Option<i64>,
    /// Back from Later since then, and not touched since.
    pub woken_at: Option<i64>,
    pub code: Option<String>,
    /// What the last letter about a meeting says of it, without its notes and
    /// guests. The user's own answers are no such letters.
    pub meeting: Option<Meeting>,
    pub note: Option<Note>,
    /// The state of the newest draft that has not gone out.
    pub draft: Option<DraftState>,
    /// When it was last put away, for one in Done.
    pub done_at: Option<i64>,
    /// What a search found in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<Found>,
}

/// What a search found.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Results {
    /// If there are many, the few that are most likely meant.
    pub best: Vec<Thread>,
    /// All others, newest first.
    pub threads: Vec<Thread>,
    /// How many there are where one did not look: in spam and trash, or from
    /// there in all other mail.
    pub elsewhere: u32,
    /// What was looked for in the place of words that stand nowhere.
    pub instead: Option<String>,
}

/// Where in a conversation a search found what was looked for. The texts are
/// cut so that every second piece is that; they are empty where nothing is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// The newest message that matches.
    pub message_id: String,
    pub subject: Vec<String>,
    /// The sentence it stands in, or the names of the files.
    pub text: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub message_id: String,
    pub name: String,
    pub mime: String,
    /// `None` until all of it was seen once.
    pub size: Option<u64>,
    /// Shown inside the message (a `cid:` image) rather than under it.
    pub inline: bool,
    pub content_id: Option<String>,
    /// Where the file is on this machine, once downloaded.
    pub path: Option<String>,
}

/// A file, and the letter that it came or went with.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Enclosure {
    #[serde(flatten)]
    pub file: Attachment,
    pub thread_id: String,
    /// What the conversation is called.
    pub subject: String,
    pub from: Person,
    pub outgoing: bool,
    pub date: i64,
}

/// How a newsletter lets go (RFC 2369, RFC 8058).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unsubscribe {
    pub url: Option<String>,
    pub mailto: Option<String>,
    /// A POST to `url` does it, with no page to click through.
    pub one_click: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub thread_id: String,
    pub account_id: String,
    pub from: Person,
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    pub bcc: Vec<Person>,
    pub reply_to: Vec<Person>,
    pub subject: String,
    pub date: i64,
    pub kind: Kind,
    pub code: Option<String>,
    pub snippet: String,
    /// What its author wrote, as plain text.
    pub text: String,
    /// The earlier mail quoted under it. Most of it is in the messages before.
    #[serde(skip)]
    pub history: String,
    /// The sender's HTML, as it came. Never show it as it is: see `body`.
    #[serde(skip)]
    pub html: Option<String>,
    pub unread: bool,
    /// The user wrote it.
    pub outgoing: bool,
    /// How much of its words is here.
    pub held: Held,
    pub attachments: Vec<Attachment>,
    pub unsubscribe: Option<Unsubscribe>,
    /// The meeting it asks the user to, calls off or answers.
    pub meeting: Option<Meeting>,
    /// Its Message-ID and the ids it refers to, oldest first.
    #[serde(skip)]
    pub rfc_id: String,
    #[serde(skip)]
    pub references: Vec<String>,
}

/// Something that takes place, as the calendar file in a letter has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub method: Method,
    /// What it goes by in every letter about it, and which version this is.
    pub uid: String,
    pub sequence: i64,
    /// The one of a series that the letter is about, by when it was to begin
    /// at first.
    pub one: Option<i64>,
    pub title: String,
    /// One that takes whole days begins and ends at midnight in UTC.
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    /// How it goes on after `start`, if it is a series.
    pub repeats: Option<Repeats>,
    pub place: String,
    /// Where to join it from afar.
    pub link: Option<String>,
    pub notes: String,
    /// The calendar wrote the letter as well, which says no more than this.
    pub form: bool,
    pub organizer: Person,
    pub guests: Vec<Guest>,
    /// What the user has said to it, by their last answer or by the
    /// organizer's list. In a reply, what whoever sent it says.
    pub answer: Option<Answer>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repeats {
    pub every: Every,
    /// 2 for every other day, week, month or year.
    pub interval: u16,
    /// When the last one begins, if there is to be one.
    pub until: Option<i64>,
    /// When the next ones begin, or the last one once it is over.
    pub dates: Vec<i64>,
    /// What tells those after them: the calendar file, without its words. Only
    /// the store has it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rule: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guest {
    #[serde(flatten)]
    pub person: Person,
    pub answer: Option<Answer>,
    /// They may stay away.
    pub optional: bool,
}

/// A file a draft takes along: one that was attached to it (`fil_…`), or one
/// that came with the letter it passes on (`att_…`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DraftFile {
    pub id: String,
    pub name: String,
    pub size: Option<u64>,
    /// How wide and how high it is at first where the text shows it. Only a
    /// picture that mail programs show has this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub id: String,
    /// The command that last changed it. Whoever changes or sends it names the
    /// version they have seen.
    pub version: String,
    pub account_id: String,
    pub kind: DraftKind,
    /// The conversation it belongs to, unless it starts one.
    pub thread_id: Option<String>,
    /// The message it answers or forwards.
    pub message_id: Option<String>,
    /// Which of the account's addresses it is written from.
    pub from: String,
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    pub bcc: Vec<Person>,
    pub subject: String,
    /// Markdown. It goes out as HTML and as plain text.
    pub body: String,
    pub files: Vec<DraftFile>,
    /// The [`Signature`] that was picked for it, by its id: empty if it is to have
    /// none, and `None` while it ends as all letters of its account do.
    pub signature: Option<String>,
    /// What it says to the meeting that the message asks the user to.
    pub answer: Option<Answer>,
    pub state: DraftState,
    /// When it goes out, once queued.
    pub send_at: Option<i64>,
    /// When the user is reminded of it if nobody has answered.
    pub remind_at: Option<i64>,
    /// The agent whose letter it is, if it is not the user's. Whatever the user
    /// sends is theirs.
    pub agent: Option<String>,
    /// What the agent says about it to the user.
    pub reason: Option<String>,
    /// What the user said when they declined it.
    pub feedback: Option<String>,
    pub error: Option<Problem>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: String,
    /// The command it was part of; undoing the batch undoes them all.
    pub batch: String,
    pub at: i64,
    /// `None` is the user.
    pub agent: Option<String>,
    pub verb: Verb,
    /// The conversation it is about, or the one that came of a new letter.
    pub thread_id: Option<String>,
    pub draft_id: Option<String>,
    pub draft_kind: Option<DraftKind>,
    /// The address of whom it is about: a sender, or the one a letter goes to.
    pub address: Option<String>,
    /// The folder that something went into, came out of or lies in.
    pub folder: Option<String>,
    /// What it was done to, as it was called then: a conversation, a sender, a
    /// file or a place, or what was searched for.
    pub subject: String,
    pub who: String,
    pub reason: Option<String>,
    pub undoable: bool,
    pub undone: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub name: String,
    pub level: Level,
    /// `None` when it was let in and has not been here yet.
    pub last_seen: Option<i64>,
    /// How many things it did in the last seven days.
    pub recent: u32,
}

/// When somebody looked at the mail, and the newest message there was. What
/// came after it they have not seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub at: i64,
    pub row: i64,
}

/// The numbers beside the sidebar's items.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub look: Look,
    pub inbox: u32,
    /// How much of it priority senders wrote and is not pinned.
    pub priority: u32,
    /// How much of the rest people wrote, or is pinned.
    pub people: u32,
    pub invitations: u32,
    /// These two are without the codes somebody may be waiting for.
    pub notices: u32,
    pub newsletters: u32,
    /// How much of it nothing was added to for two weeks, but for what is pinned
    /// or comes first.
    pub old: u32,
    /// Letters from priority senders and people, invitations, and codes that
    /// somebody may be waiting for, not read yet. What else machines send does
    /// not count.
    pub unread: u32,
    pub later: u32,
    /// When the next of those comes back, in milliseconds.
    pub back: Option<i64>,
    pub screener: u32,
    pub drafts: u32,
    /// Drafts that agents left to the user, but for those passed over.
    pub waiting: u32,
    /// Queued, sending, failed and unsure drafts.
    pub outbox: u32,
    /// How many conversations in each of the user's folders are not read yet,
    /// for those where there are any.
    pub folders: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Off stops every agent at once.
    pub agents: bool,
    /// What an agent seen for the first time may do.
    pub agent_level: Level,
    /// How long a sent message can be taken back.
    pub undo_send_seconds: u32,
    /// New senders wait in the screener.
    pub screener: bool,
    /// Load remote images, which tells the sender the mail was opened.
    pub remote_images: bool,
    /// Ask Gravatar for pictures of people, which tells it whom the user writes with.
    pub gravatar: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            agents: true,
            agent_level: Level::Send,
            undo_send_seconds: 10,
            screener: true,
            remote_images: true,
            gravatar: true,
        }
    }
}
