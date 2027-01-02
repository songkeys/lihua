//! What can be typed.

use std::{net::SocketAddr, path::PathBuf};

use clap::{Args, Parser, Subcommand};
use lihua_core::{Answer, Endpoint, Kind, Level, Security, store::View};
use tracing_subscriber::filter::Targets;

/// Your mail, on the command line
///
/// Lihua keeps your mail on this computer. The app and this command look at
/// the same letters and follow the same rules. A Lihua server can look after
/// them too, for all your devices.
#[derive(Parser)]
#[command(name = "lihua", version, max_term_width = 100, disable_help_subcommand = true)]
pub struct Cli {
    /// Act as this agent. Without it, Lihua works out who is running the command
    #[arg(long = "as", value_name = "NAME", global = true, env = "LIHUA_AGENT", hide_env_values = true)]
    #[arg(help_heading = "Everywhere")]
    pub agent: Option<String>,
    /// Print JSON
    #[arg(long, global = true, help_heading = "Everywhere")]
    pub json: bool,
    /// Use the sample mailbox. Nothing in it is real and nothing leaves it
    #[arg(long, global = true, help_heading = "Everywhere")]
    pub demo: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Show who you are here, what you may do and what is waiting
    Status,
    /// List conversations: pinned first, then the newest; in later, what comes back next
    #[command(visible_alias = "ls")]
    List(List),
    /// Search all mail but spam and trash
    ///
    /// A letter has to have all the words, or longer ones that begin with
    /// them, wherever they stand. Put words in quotes that stand next to each
    /// other, OR between two of which one is enough, and a minus sign before
    /// what is not wanted. Narrow it with
    /// from: to: with: subject: filename: account: folder:NAME
    /// has:attachment|pdf|image|document|spreadsheet|presentation|video|audio|note|code
    /// is:unread|read|pinned|priority|unanswered|person|invitation|newsletter|notice
    /// in:inbox|later|done|sent|spam|trash|anywhere|THREAD
    /// on:2026-03-04 after:2026-03 before:yesterday newer_than:7d older_than:3m.
    /// Give the whole search in single quotes:
    /// lihua search '"signed contract" from:lin OR from:mei -has:pdf'.
    Search(Search),
    /// Read conversations
    Show {
        /// Conversations (thr_…), or single messages (msg_…)
        #[arg(required = true, value_name = "THREAD")]
        threads: Vec<String>,
        /// Also show the earlier mail quoted under each message
        #[arg(long)]
        quotes: bool,
    },
    /// Say where attachments are on this computer, fetching them if need be
    Attachment {
        #[arg(required = true, value_name = "ATTACHMENT")]
        ids: Vec<String>,
        /// Copy them to this folder
        #[arg(long, value_name = "FOLDER")]
        to: Option<PathBuf>,
    },

    /// Finish conversations: out of the inbox, archived on the mail server
    Done(Threads),
    /// Put conversations back in the inbox
    Inbox(Threads),
    /// Put conversations into a folder of the user's and out of the inbox, or take them out of one
    Move {
        #[command(flatten)]
        threads: Threads,
        #[command(flatten)]
        folder: Folder,
        /// Make the folder if there is none of that name
        #[arg(long, requires = "to")]
        new: bool,
    },
    /// Put conversations off until a time, or until someone answers if that is sooner
    Later {
        #[command(flatten)]
        threads: Threads,
        /// When they come back: tomorrow, "fri 15:00", 3d, 2026-03-04, 明天下午三点.
        /// Without it they wait until someone answers
        #[arg(long, value_name = "TIME")]
        until: Option<String>,
    },
    /// Leave one line about a conversation, for the user and for other agents
    Note {
        thread: String,
        /// Without a text the note is taken away
        #[arg(value_name = "TEXT")]
        text: Vec<String>,
    },
    /// Mark conversations as read
    Read(Threads),
    /// Mark conversations as unread
    Unread(Threads),
    /// Pin conversations: they stay at the top of the inbox, and in `list pinned` when they are done
    Pin(Threads),
    /// Let pinned conversations go
    Unpin(Threads),
    /// Put conversations in Done, with all that still comes in them
    Mute(Threads),
    /// Put muted conversations back in the inbox, with what comes
    Unmute(Threads),
    /// Report conversations as spam
    Spam(Threads),
    /// Move conversations to the trash
    Trash(Threads),
    /// Take back the last thing you did to a conversation or a sender, or something from the log
    Undo {
        /// cmd_… from `log` takes back all that a command did, act_… from
        /// `log --json` one thing of it
        #[arg(value_name = "ACTION")]
        id: Option<String>,
    },
    /// Show what agents did
    Log {
        /// Also what the user did
        #[arg(long)]
        all: bool,
        #[arg(short = 'n', long, default_value_t = 30)]
        limit: u32,
    },

    /// Let a new sender in, or one who was blocked
    Welcome {
        /// An address, a conversation for whoever wrote last in it, or `@example.com` for everybody there
        #[arg(value_name = "ADDRESS|THREAD|@DOMAIN")]
        address: String,
    },
    /// Turn a sender away: their mail is spam from now on, and so is what is not done yet
    Block {
        /// An address, a conversation for whoever wrote last in it, or `@example.com` for everybody there
        #[arg(value_name = "ADDRESS|THREAD|@DOMAIN")]
        address: String,
    },
    /// Have what a sender writes come before all other mail, be it a person or not
    Prioritize {
        /// An address, or a conversation for whoever wrote last in it
        #[arg(value_name = "ADDRESS|THREAD")]
        address: String,
    },
    /// Have it lie among the other mail again
    Deprioritize {
        /// An address, or a conversation for whoever wrote last in it
        #[arg(value_name = "ADDRESS|THREAD")]
        address: String,
    },
    /// Say what a sender is: person, notice or newsletter
    Sort {
        /// An address, or a conversation for whoever wrote last in it
        #[arg(value_name = "ADDRESS|THREAD")]
        address: String,
        #[arg(value_parser = clap::builder::ValueParser::new(kind))]
        kind: Kind,
    },
    /// Leave the mailing list a conversation came from. This cannot be undone
    Unsubscribe {
        thread: String,
        /// Why, for the user to read in the log
        #[arg(long, value_name = "WHY")]
        reason: Option<String>,
    },

    /// List letters that have not gone out. An agent sees only its own
    Drafts,
    /// Write a new letter
    Compose {
        /// The account it goes out from: its name, or one of its addresses
        #[arg(long, value_name = "ACCOUNT")]
        from: Option<String>,
        #[command(flatten)]
        letter: Letter,
    },
    /// Answer the last message others wrote in a conversation, or one message
    Reply {
        #[arg(value_name = "THREAD|MESSAGE")]
        message: String,
        /// Answer everyone it went to
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        letter: Letter,
    },
    /// Pass on the last message others wrote in a conversation, or one message
    Forward {
        #[arg(value_name = "THREAD|MESSAGE")]
        message: String,
        #[command(flatten)]
        letter: Letter,
    },
    /// Say to the organizer whether the user comes to a meeting they are invited to
    ///
    /// This sends the answer, as `send` does a letter.
    Answer {
        #[arg(value_name = "THREAD|MESSAGE")]
        message: String,
        /// yes, maybe or no
        #[arg(value_parser = clap::builder::ValueParser::new(answer))]
        answer: Answer,
        /// What to write to the organizer with it. "-" reads it from standard input
        #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
        body: Option<String>,
        #[command(flatten)]
        leaving: Leaving,
    },
    /// Change a draft; what you leave out stays as it is
    Edit {
        draft: String,
        #[command(flatten)]
        letter: Letter,
    },
    /// Throw a draft away
    Discard { draft: String },
    /// Send a draft. What an agent sends leaves after a minute, in which the user can read and stop it
    Send {
        draft: String,
        #[command(flatten)]
        leaving: Leaving,
    },
    /// Take back a letter that is about to leave. It is a draft again
    Unsend { draft: String },

    /// Fetch new mail, send what is due, and go on for a moment with old mail that is not here yet. The app does this
    /// by itself while it is open
    Sync,
    /// Print a line for every new letter, until stopped
    ///
    /// Without words these are the letters that wait for the user. With words they
    /// are all that `search` would find, read or not. To wait for an answer:
    /// lihua watch --once in:THREAD.
    Watch {
        #[arg(value_name = "WORDS")]
        words: Vec<String>,
        /// Stop as soon as there is one
        #[arg(long)]
        once: bool,
    },
    /// Serve these commands to an agent over MCP
    Mcp,

    /// Sign in with a mailbox, or add another one to those that are here
    ///
    /// The first time this links the computer to a Lihua server, which gets and
    /// sends the mail from then on, whether the computer is on or not. Whoever
    /// has been there before finds all of their mailboxes again.
    ///
    /// It asks for the password, or reads it from standard input. Microsoft's
    /// mailboxes have a page to sign in on instead, and any browser will do.
    #[command(visible_alias = "login")]
    SignIn(SignIn),
    /// Take a mailbox out of Lihua, here and on all devices. The mail in it stays
    SignOut {
        /// Its address or name
        account: String,
    },
    /// Link this computer to a Lihua server with a code from a device that is there already
    Join {
        /// The link from that device (Settings › Devices, or `lihua devices add`), or the address of the server
        #[arg(value_name = "LINK|SERVER")]
        server: String,
        /// The code, if it is not in the link
        code: Option<String>,
    },
    /// Unlink this computer, and delete the copy of the mail that is here
    Leave {
        /// Even when the server is out of reach. What it has not heard of is lost
        #[arg(long)]
        anyway: bool,
        /// Have the server delete all it has too, for every device. What is in the mailboxes themselves stays
        #[arg(long, conflicts_with = "anyway")]
        everything: bool,
    },
    /// List the devices that have the mail of the server, let another one in, or remove one
    Devices {
        #[command(subcommand)]
        action: Option<DeviceAction>,
    },
    /// List the agents that use Lihua, say how far they may go, or let one in at the server
    ///
    /// There are four levels, and each takes in those before it: off, read,
    /// triage (sort mail), and send (write and send it).
    Agents {
        #[command(subcommand)]
        action: Option<AgentAction>,
    },
    /// Look after the mail of people whose devices are off
    #[command(subcommand)]
    Server(ServerAction),
    /// Print what an agent has to know to use this command
    Skill {
        #[command(subcommand)]
        action: Option<SkillAction>,
    },
}

#[derive(Subcommand)]
pub enum SkillAction {
    /// Give it to the agents on this computer
    Install {
        /// A skills folder to put it in, instead of the usual ones
        #[arg(long, value_name = "FOLDER")]
        to: Option<PathBuf>,
    },
}

#[derive(Args)]
pub struct SignIn {
    /// The address of the mailbox
    #[arg(value_name = "ADDRESS")]
    pub email: String,
    /// The Lihua server to come to the first time [default: https://lihua.app]
    #[arg(long, value_name = "SERVER")]
    pub server: Option<String>,
    /// An invitation, which somebody new needs at a server that is not open to all
    #[arg(long, value_name = "CODE")]
    pub invitation: Option<String>,
    /// What others read as the sender of your letters
    #[arg(long)]
    pub name: Option<String>,
    /// Where its mail comes from, if Lihua does not find out: imap.example.com, or mail.example.com:143
    #[arg(long, value_name = "HOST", requires = "smtp", value_parser = |text: &str| endpoint(text, 993))]
    pub imap: Option<Endpoint>,
    /// Where its mail goes out: smtp.example.com, or mail.example.com:587
    #[arg(long, value_name = "HOST", requires = "imap", value_parser = |text: &str| endpoint(text, 465))]
    pub smtp: Option<Endpoint>,
    /// What the mail servers know you as, if that is not the address
    #[arg(long, value_name = "NAME")]
    pub username: Option<String>,
    /// Talk to these servers without encryption. Everybody on the way can read the password
    #[arg(long, requires = "imap")]
    pub no_tls: bool,
}

#[derive(Subcommand)]
pub enum DeviceAction {
    /// Make a code that lets another device in. It is good once and for a few minutes
    Add,
    /// Give a device nothing new any more. The mail on it stays there until it is unlinked
    Remove {
        /// Its name, or its id (tok_…)
        device: String,
    },
}

#[derive(Subcommand)]
pub enum AgentAction {
    /// Make a token, with which an agent works at the server from anywhere. It is shown only once
    Token {
        /// What the agent is called
        name: String,
        /// How far it may go: read, triage or send. Without this it may what it could
        /// before, or what a new one may
        #[arg(long)]
        level: Option<Level>,
    },
    /// Say how far an agent may go: off, read, triage or send
    Level { name: String, level: Level },
    /// Say how far a new agent may go
    Default { level: Level },
    /// Let agents use Lihua
    On,
    /// Let no agent use Lihua, whatever its level
    Off,
    /// Forget an agent and take its tokens back. If it comes again, it is a new one
    Remove { name: String },
}

#[derive(Subcommand)]
pub enum ServerAction {
    /// Run the server until it is told to stop
    ///
    /// Everything it keeps is in the folder `server` in LIHUA_DATA_DIR, or in
    /// ~/.local/share/Lihua on Linux if that is not set. It speaks plain HTTP:
    /// put something in front of it that speaks HTTPS.
    Run(Serving),
    /// Make an invitation for somebody new. It is good once and for a week
    Invite,
}

#[derive(Args)]
pub struct Serving {
    /// Where to listen
    #[arg(long, value_name = "ADDRESS", default_value = "127.0.0.1:8420", env = "LIHUA_LISTEN")]
    pub listen: SocketAddr,
    /// Take in everybody who has a mailbox, not only those with an invitation
    #[arg(long, env = "LIHUA_OPEN")]
    pub open: bool,
    /// With --open, how many people there is room for. Once they are there,
    /// somebody new needs an invitation all the same
    #[arg(long, value_name = "PEOPLE", env = "LIHUA_ROOM")]
    pub room: Option<usize>,
    /// Connect to mail servers in private networks too. Whoever lives here can
    /// then reach the machines beside this one
    #[arg(long, env = "LIHUA_ANY_ADDRESS")]
    pub any_address: bool,
    /// The file with the key that seals people's passwords. It is made if there
    /// is none, among the data if you do not say where. Keep it apart from the
    /// data and from the backups of it
    #[arg(long, value_name = "FILE", env = "LIHUA_KEY_FILE")]
    pub key_file: Option<PathBuf>,
    /// The key that Apple takes calls for iPhones by, under the name that Apple
    /// has given it. Only whoever has published the app can have one, and calls
    /// go by way of their server without it
    #[arg(long, value_name = "FILE", env = "LIHUA_APPLE_KEY")]
    pub apple_key: Option<PathBuf>,
    /// For how many days to keep what letters say, and their files. Of older
    /// ones it knows who wrote, when, about what and how they begin, and
    /// fetches the rest from the mail server when somebody wants it
    #[arg(long, value_name = "DAYS", default_value_t = 30, env = "LIHUA_KEEP", value_parser = clap::value_parser!(u32).range(1..))]
    pub keep: u32,
    /// What to log, by where it comes from, for example warn,lihua=debug
    #[arg(long, value_name = "LEVELS", default_value = "warn,lihua=info", env = "LIHUA_LOG")]
    pub log: Targets,
}

#[derive(Args)]
pub struct List {
    /// inbox, later, done, pinned, screener (new senders), sent, spam or trash
    #[arg(default_value = "inbox", value_parser = clap::builder::ValueParser::new(view), hide_default_value = true)]
    pub place: View,
    /// Instead of a place, a folder of the user's: `status` names them
    #[arg(long, value_name = "NAME", conflicts_with = "place")]
    pub folder: Option<String>,
    /// Only what the user has not read
    #[arg(long)]
    pub unread: bool,
    /// Only letters from people
    #[arg(long, group = "part")]
    pub people: bool,
    /// Only invitations to meetings
    #[arg(long, group = "part")]
    pub invitations: bool,
    /// Only what machines send: codes, notices, newsletters
    #[arg(long, group = "part")]
    pub machines: bool,
    #[command(flatten)]
    pub show: Listing,
}

#[derive(Args)]
pub struct Search {
    #[arg(required = true, value_name = "WORDS")]
    pub words: Vec<String>,
    #[command(flatten)]
    pub show: Listing,
}

#[derive(Args)]
pub struct Listing {
    /// Only this account: its address or name
    #[arg(short, long)]
    pub account: Option<String>,
    #[arg(short = 'n', long, default_value_t = 25)]
    pub limit: u32,
    /// Print only the ids, one on each line
    #[arg(long, conflicts_with = "json")]
    pub ids: bool,
}

#[derive(Args)]
pub struct Threads {
    /// Their ids, as `list` and `show` print them. With "thr_x.4" you say that
    /// you have seen 4 messages: if there are more by now, it is not put away
    #[arg(required = true, value_name = "THREAD")]
    pub ids: Vec<String>,
    /// Why, for the user to read in the log
    #[arg(long, value_name = "WHY")]
    pub reason: Option<String>,
}

#[derive(Args)]
#[group(required = true, multiple = false)]
pub struct Folder {
    /// The folder they go into. `status` names those there are
    #[arg(long, value_name = "NAME")]
    pub to: Option<String>,
    /// The folder to take them out of. Otherwise they stay where they are
    #[arg(long, value_name = "NAME")]
    pub from: Option<String>,
}

#[derive(Args, Default)]
pub struct Letter {
    /// An address, or "Name <address>"; may be given more than once
    #[arg(long, value_name = "ADDRESS")]
    pub to: Vec<String>,
    #[arg(long, value_name = "ADDRESS")]
    pub cc: Vec<String>,
    #[arg(long, value_name = "ADDRESS")]
    pub bcc: Vec<String>,
    #[arg(long)]
    pub subject: Option<String>,
    /// The letter itself, in Markdown. "-" reads it from standard input
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    pub body: Option<String>,
    /// A file to add; may be given more than once. One that the letter shows, as
    /// ![the harbour](harbour.png) does, stands there
    #[arg(long, value_name = "FILE")]
    pub attach: Vec<PathBuf>,
    /// If nobody has answered by then, bring it back to the inbox: "fri 9:00", 3d. "never" takes that back
    #[arg(long, value_name = "TIME")]
    pub remind: Option<String>,
    /// Send it too. Otherwise it is a draft, for the user to send
    #[arg(long)]
    pub send: bool,
    #[command(flatten)]
    pub leaving: Leaving,
}

#[derive(Args, Default)]
pub struct Leaving {
    /// Send it at this time: "mon 9:00", 2h, 2026-03-04 14:30
    #[arg(long, value_name = "TIME")]
    pub at: Option<String>,
    /// Why, for the user who reads it beside the letter
    #[arg(long, value_name = "WHY")]
    pub reason: Option<String>,
}

/// A mail server by its name, and its port if that is not the usual one. The port says how it is encrypted.
fn endpoint(text: &str, usual: u16) -> Result<Endpoint, String> {
    let (host, port) = match text.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| format!("{port:?} is not a port"))?),
        None => (text, usual),
    };
    let security = if matches!(port, 25 | 143 | 587) { Security::StartTls } else { Security::Tls };
    Ok(Endpoint { host: host.to_owned(), port, security })
}

/// Names clap can complete, read by the core's own parser.
fn kind(text: &str) -> Result<Kind, String> {
    text.parse().map_err(|e: lihua_core::Error| e.to_string())
}

pub fn answer(text: &str) -> Result<Answer, String> {
    match text {
        "yes" => Ok(Answer::Accepted),
        "maybe" => Ok(Answer::Tentative),
        "no" => Ok(Answer::Declined),
        _ => Err("it is yes, maybe or no".into()),
    }
}

pub fn view(text: &str) -> Result<View, String> {
    serde_json::from_value(text.into())
        .map_err(|_| "it is one of inbox, later, done, pinned, screener, sent, spam and trash".into())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn the_command_line_makes_sense() {
        super::Cli::command().debug_assert();
    }
}
