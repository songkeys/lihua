//! What can be typed.

use std::{net::SocketAddr, path::PathBuf};

use clap::{Args, Parser, Subcommand};
use lihua_core::{Kind, store::View};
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
    /// List conversations, newest first
    #[command(visible_alias = "ls")]
    List(List),
    /// Search all mail but spam and trash
    ///
    /// Words match anywhere. Narrow it with from: to: subject: account:
    /// is:unread|read|pinned|unanswered|person|newsletter|notice
    /// has:attachment|note|code in:inbox|later|done|sent|spam|trash|anywhere
    /// before:2026-03-04 after:2026-03-04 newer_than:7d older_than:3m,
    /// and turn any of them around with a minus sign: "invoice -from:tom".
    /// Spam and trash are left out unless you ask for in:spam, in:trash or
    /// in:anywhere.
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

    /// Finish conversations: out of the inbox, archived on the server
    Done(Threads),
    /// Put conversations back in the inbox
    Inbox(Threads),
    /// Put conversations off until a time, or until someone answers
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
        /// Nothing takes the note away
        #[arg(value_name = "TEXT")]
        text: Vec<String>,
    },
    /// Mark conversations as read
    Read(Threads),
    /// Mark conversations as unread
    Unread(Threads),
    /// Keep conversations at the top of the inbox
    Pin(Threads),
    /// Let pinned conversations go
    Unpin(Threads),
    /// Send what else comes in these conversations straight to Done
    Mute(Threads),
    /// Hear about these conversations again
    Unmute(Threads),
    /// Report conversations as spam
    Spam(Threads),
    /// Move conversations to the trash
    Trash(Threads),
    /// Take back the last thing you did, or one thing or batch from the log
    Undo {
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

    /// Let a new sender in
    Welcome {
        #[arg(value_name = "ADDRESS|THREAD")]
        address: String,
    },
    /// Turn a sender away: their mail is spam from now on
    Block {
        #[arg(value_name = "ADDRESS|THREAD")]
        address: String,
    },
    /// Say what a sender is: person, notice or newsletter
    Sort {
        #[arg(value_name = "ADDRESS|THREAD")]
        address: String,
        #[arg(value_parser = clap::builder::ValueParser::new(kind))]
        kind: Kind,
    },
    /// Leave the mailing list a conversation came from
    Unsubscribe {
        thread: String,
        /// Why, for the user to read in the log
        #[arg(long, value_name = "WHY")]
        reason: Option<String>,
    },

    /// List letters that have not gone out
    Drafts,
    /// Write a new letter
    Compose {
        /// The account it goes out from: its name, or one of its addresses
        #[arg(long, value_name = "ACCOUNT")]
        from: Option<String>,
        #[command(flatten)]
        letter: Letter,
    },
    /// Answer the last message of a conversation, or one message
    Reply {
        #[arg(value_name = "THREAD|MESSAGE")]
        message: String,
        /// Answer everyone it went to
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        letter: Letter,
    },
    /// Pass the last message of a conversation on, or one message
    Forward {
        #[arg(value_name = "THREAD|MESSAGE")]
        message: String,
        #[command(flatten)]
        letter: Letter,
    },
    /// Change a draft; what you leave out stays as it is
    Edit {
        draft: String,
        #[command(flatten)]
        letter: Letter,
    },
    /// Throw a draft away
    Discard { draft: String },
    /// Send a draft. An agent's draft goes to the user, who sends it or says why not
    Send {
        draft: String,
        #[command(flatten)]
        leaving: Leaving,
    },
    /// Take back a letter that has not left yet
    Unsend { draft: String },

    /// Fetch new mail, send what is due, and go on for a moment with old mail that is not here yet. The app does this
    /// by itself while it is open
    Sync,
    /// Print a line for every new letter, until stopped
    Watch,
    /// Serve these commands to an agent over MCP
    Mcp,
    /// Link this computer to a Lihua server, which looks after the mail then
    Join {
        /// Its address
        server: String,
        /// The code that another device shows, which is linked already
        code: String,
    },
    /// Unlink this computer, and delete the copy of the mail that is here
    Leave {
        /// Even when the server is out of reach. What it has not heard of is lost
        #[arg(long)]
        anyway: bool,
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

#[derive(Subcommand)]
pub enum ServerAction {
    /// Run the server until it is told to stop
    ///
    /// Everything it keeps is in the folder `server` in LIHUA_DATA_DIR. It
    /// speaks plain HTTP: put something in front of it that speaks HTTPS.
    Run(Serving),
    /// Make an invitation for somebody new. It is good once and for a week
    Invite,
}

#[derive(Args)]
pub struct Serving {
    /// Where to listen
    #[arg(long, value_name = "ADDRESS", default_value = "127.0.0.1:8420", env = "LIHUA_LISTEN")]
    pub listen: SocketAddr,
    /// Take in everybody who has a mailbox, not only who has an invitation
    #[arg(long, env = "LIHUA_OPEN")]
    pub open: bool,
    /// Connect to mail servers in private networks too. Whoever lives here can
    /// then reach the machines beside this one
    #[arg(long, env = "LIHUA_ANY_ADDRESS")]
    pub any_address: bool,
    /// The file with the key that seals people's passwords. It is made if there
    /// is none. Keep it apart from the data and from the backups of it
    #[arg(long, value_name = "FILE", env = "LIHUA_KEY_FILE")]
    pub key_file: Option<PathBuf>,
    /// For how many days to keep what letters say, and their files. Of older
    /// ones it knows who wrote, when and about what, and fetches the rest from
    /// the mail server when somebody wants it. Devices keep all of it
    #[arg(long, value_name = "DAYS", default_value_t = 30, env = "LIHUA_KEEP", value_parser = clap::value_parser!(u32).range(1..))]
    pub keep: u32,
    /// What to log, by where it comes from: warn,lihua=debug, say
    #[arg(long, value_name = "LEVELS", default_value = "warn,lihua=info", env = "LIHUA_LOG")]
    pub log: Targets,
}

#[derive(Args)]
pub struct List {
    /// inbox, later, done, screener, sent, spam or trash
    #[arg(default_value = "inbox", value_parser = clap::builder::ValueParser::new(view), hide_default_value = true)]
    pub place: View,
    /// Only what nobody has read
    #[arg(long)]
    pub unread: bool,
    /// Only letters from people
    #[arg(long, conflicts_with = "machines")]
    pub people: bool,
    /// Only what machines send: codes, notices, newsletters
    #[arg(long)]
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
    /// you have seen 4 messages: if there are more by now, it stays where it is
    #[arg(required = true, value_name = "THREAD")]
    pub ids: Vec<String>,
    /// Why, for the user to read in the log
    #[arg(long, value_name = "WHY")]
    pub reason: Option<String>,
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
    /// A file to go with it; may be given more than once
    #[arg(long, value_name = "FILE")]
    pub attach: Vec<PathBuf>,
    /// Send it too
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
    /// Why, for the user who decides about it
    #[arg(long, value_name = "WHY")]
    pub reason: Option<String>,
}

/// Names clap can complete, read by the core's own parser.
fn kind(text: &str) -> Result<Kind, String> {
    text.parse().map_err(|e: lihua_core::Error| e.to_string())
}

pub fn view(text: &str) -> Result<View, String> {
    serde_json::from_value(text.into())
        .map_err(|_| "it is one of inbox, later, done, screener, sent, spam and trash".into())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn the_command_line_makes_sense() {
        super::Cli::command().debug_assert();
    }
}
