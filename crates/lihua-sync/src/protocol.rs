//! What a device and its server say to each other: JSON over HTTPS, with a
//! token that says who is asking. Most of it is made of [`Page`]s, which tell
//! what is new, and [`Order`]s, which say what to do.
//!
//! It only ever grows. Whoever hears of something they do not know leaves it
//! alone.

use std::collections::BTreeMap;

use jiff::tz::TimeZone;
use lihua_core::{
    Level, Problem, ProblemKind, Server,
    store::{Answer, Changed, Order, Words},
};
use serde::{Deserialize, Serialize};

#[cfg(doc)]
use lihua_core::{Store, store::Page};

/// What a server says of itself, to anybody who asks.
#[derive(Debug, Deserialize, Serialize)]
pub struct About {
    /// The version of Lihua it runs.
    pub lihua: String,
    /// Whether it takes new people without an invitation.
    pub open: bool,
}

/// Somebody comes with a mailbox and its password. The first one they brought
/// signs them in from then on, and any other that they have allowed to.
#[derive(Deserialize, Serialize)]
pub struct Enter {
    pub email: String,
    pub name: String,
    pub password: String,
    /// Its servers, where the address alone does not tell.
    pub server: Option<Server>,
    /// An invitation, for someone new where one is needed.
    pub code: Option<String>,
    /// What the user calls the device.
    pub device: String,
    /// The device is a computer that has had its mail to itself and hands it
    /// over next. This is [`Store::SCHEMA`] there.
    #[serde(default)]
    pub moving: Option<i64>,
    #[serde(default)]
    pub who: Who,
}

/// Whom somebody takes themselves for who comes with a mailbox.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Who {
    /// They have not said. If nobody has the mailbox, they are new.
    #[default]
    Anybody,
    /// They have been there before.
    Known,
    /// They are new, even if somebody has the mailbox who signs in with another.
    New,
}

/// A further device of somebody who is there already, with a code that was
/// shown on another one.
#[derive(Deserialize, Serialize)]
pub struct Join {
    pub code: String,
    pub device: String,
}

/// What lets a device in from now on, and whose mail that leads to.
#[derive(Deserialize, Serialize)]
pub struct Entered {
    pub token: String,
    pub person: String,
}

/// A code to come in with, until a certain time and only once.
#[derive(Deserialize, Serialize)]
pub struct Code {
    pub code: String,
    pub until: i64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Orders {
    pub orders: Vec<Order>,
    /// The name of the time zone the user is in, if any of these are theirs.
    #[serde(default)]
    pub zone: Option<String>,
}

impl Orders {
    /// Orders that were given on this computer.
    pub fn from_here(orders: Vec<Order>) -> Orders {
        let by_user = orders.iter().any(|order| order.agent.is_none());
        let zone = TimeZone::system().iana_name().filter(|_| by_user).map(str::to_owned);
        Orders { orders, zone }
    }
}

/// What became of the orders, up to the first that lacks a file.
#[derive(Debug, Deserialize, Serialize)]
pub struct Answers {
    pub answers: Vec<Answer>,
    /// The number of the last change once they were carried out.
    pub at: i64,
}

/// Asks what these letters say.
#[derive(Debug, Deserialize, Serialize)]
pub struct Wanted {
    pub ids: Vec<String>,
    /// All of it: what the server lacks it fetches first.
    #[serde(default)]
    pub whole: bool,
    /// How many seconds the server is to wait for what it lacks and somebody
    /// will fetch, before it answers without that.
    #[serde(default)]
    pub wait: u64,
}

/// What some letters say. There are no words to be had of one that is not
/// named at all.
#[derive(Debug, Deserialize, Serialize)]
pub struct Letters {
    pub letters: BTreeMap<String, Words>,
    /// What [`Page`]s tell of their files. The server may have read the letters
    /// only now, and learnt of these with the words.
    #[serde(default)]
    pub files: Vec<Changed>,
    /// Those that did not fit into one answer.
    pub later: Vec<String>,
    /// Those that the server has yet to fetch from the mail server.
    #[serde(default)]
    pub coming: Vec<String>,
}

/// How much of a file that goes out with a draft the server has got, in bytes.
/// Files go up in parts, and the next one begins there.
#[derive(Debug, Deserialize, Serialize)]
pub struct Got {
    pub bytes: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Unsubscribe {
    pub message: String,
    /// The agent that wants it, if it is not the user.
    pub agent: Option<String>,
    pub reason: Option<String>,
}

/// Where the user has to do it themselves, if the sender wants that.
#[derive(Debug, Deserialize, Serialize)]
pub struct Unsubscribed {
    pub by_hand: Option<String>,
    /// The number of the last change once it was written down.
    pub at: i64,
}

/// What the calls of a server to phones are signed with, as push services want
/// it. A phone names it when it asks one of them for a [`Bell`], and nobody
/// else can ring that.
#[derive(Debug, Deserialize, Serialize)]
pub struct Ringer {
    pub key: String,
    /// Whether the device that asks has hung one already. The server lets go of
    /// a bell that the push service does not know any more.
    pub hangs: bool,
}

/// How to call a phone on which nothing of Lihua runs. It hears from that only
/// that there is something to ask the server for.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Bell {
    /// An address at a push service, such as browsers have for pages (RFC 8030).
    Web(String),
    /// What Apple knows an iPhone by, for this one app.
    Apple(String),
}

/// A call for an iPhone. Apple takes them only from whoever has published the
/// app, so the servers of others hand theirs to one that is the publisher's.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Knock {
    /// What Apple knows the iPhone by.
    pub phone: String,
    /// What it is to ask its server for.
    pub id: String,
    /// Whether it lights up and makes a sound.
    pub loud: bool,
}

/// What is known of a token: the device or the agent it lets in.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Token {
    pub id: String,
    pub name: String,
    pub agent: bool,
    pub since: i64,
    /// When it was last used, to within an hour, if it ever was.
    pub used: Option<i64>,
    /// Whether it is the one that asks.
    pub this: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Tokens {
    pub tokens: Vec<Token>,
}

/// Asks for a token for an agent.
#[derive(Debug, Deserialize, Serialize)]
pub struct NewAgent {
    pub name: String,
    /// How far it may go from now on.
    pub level: Level,
}

/// What lets an agent in.
#[derive(Deserialize, Serialize)]
pub struct AgentToken {
    pub id: String,
    /// It is told now and never again.
    pub token: String,
    /// The number of the last change once its level was there.
    pub at: i64,
}

/// The account that somebody has signed in to.
#[derive(Debug, Deserialize, Serialize)]
pub struct Added {
    pub id: String,
    /// The number of the last change once it was there.
    pub at: i64,
}

/// Why something was not done, as `application/problem+json` (RFC 9457).
#[derive(Debug, Deserialize, Serialize)]
pub struct Refusal {
    pub status: u16,
    pub title: String,
    /// The same as [`Problem::text`].
    pub detail: String,
    #[serde(default)]
    pub kind: Option<String>,
    /// The mail server it was about, and what that said.
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub said: Option<String>,
}

impl From<Refusal> for Problem {
    fn from(refusal: Refusal) -> Problem {
        let kind = refusal.kind.and_then(|kind| kind.parse().ok()).unwrap_or(ProblemKind::Other);
        Problem { kind, host: refusal.host, said: refusal.said, text: refusal.detail }
    }
}
