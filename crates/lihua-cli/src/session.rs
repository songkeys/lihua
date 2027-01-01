//! Whose mail it is and who is asking.

use std::{env, io::IsTerminal};

use jiff::tz::TimeZone;
use lihua_core::{
    Account, Draft, Error, Level, Message, ProblemKind, Result, Store, Thread, now, sample,
    store::{self, Actor, Command, Following, ThreadRef, Whose},
};
use lihua_server::Caller;
use lihua_sync::Machine;
use serde::de::DeserializeOwned;

use crate::print;

pub struct Session {
    pub store: Store,
    pub machine: Machine,
    pub actor: Actor,
    pub whose: Whose,
    /// Where the user is, and with them the times they mean.
    pub zone: TimeZone,
    /// The last message there was before this command.
    pub last: i64,
}

/// What agents set in the environment of the commands they run.
const AGENTS: &[(&str, &str)] = &[
    ("CLAUDECODE", "claude-code"),
    ("CODEX_THREAD_ID", "codex"),
    ("CODEX_SANDBOX", "codex"),
    ("CURSOR_AGENT", "cursor"),
    ("GEMINI_CLI", "gemini-cli"),
    ("ANTIGRAVITY_AGENT", "antigravity"),
    ("OPENCODE", "opencode"),
    ("COPILOT_CLI", "copilot"),
];

/// Who is running this command: the agent it names, one that shows in the
/// environment, or the user, if there is somebody at the terminal. What is
/// left is a script, which gets no further than an agent.
pub fn who(named: Option<String>) -> Actor {
    let set = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
    // It reads like `claude-code_2-1-357_agent`.
    let general = || set("AI_AGENT").and_then(|name| name.split(['_', '/', '@']).next().map(str::to_owned));
    let known = || AGENTS.iter().find(|(variable, _)| set(variable).is_some()).map(|(_, name)| (*name).to_owned());
    match named.filter(|name| !name.trim().is_empty()).or_else(general).or_else(known) {
        Some(name) => Actor::Agent(name.trim().to_lowercase()),
        None if std::io::stdin().is_terminal() || std::io::stdout().is_terminal() => Actor::User,
        None => Actor::Agent("script".into()),
    }
}

impl Session {
    pub fn open(actor: Actor, demo: bool) -> lihua_sync::Result<Session> {
        let (whose, dir) = if demo {
            let chinese = ["LC_ALL", "LANG"].iter().any(|name| env::var(name).is_ok_and(|v| v.starts_with("zh")));
            (Whose::Sample, sample::open(chinese, None)?)
        } else {
            store::find()?.ok_or_else(|| {
                let how = "sign in with `lihua sign-in ADDRESS`, or look around with --demo";
                Error::Refused(format!("there is no mail here yet: {how}"))
            })?
        };
        let store = Store::open(&dir)?;
        let (zone, last) = (store.zone()?, store.last_row()?);
        lihua_sync::catch_up(&dir)?;
        Session { store, machine: Machine::Own, actor, whose, zone, last }.start()
    }

    /// For an agent that has come to the server this is.
    pub fn of(Caller { agent, dir, machine }: Caller) -> lihua_sync::Result<Session> {
        let store = Store::open(dir)?;
        let (zone, last) = (store.zone()?, store.last_row()?);
        Session { store, machine, actor: Actor::Agent(agent), whose: Whose::Own, zone, last }.start()
    }

    fn start(mut self) -> lihua_sync::Result<Session> {
        const HOUR: i64 = 3_600_000;
        if let Some(name) = self.actor.agent() {
            match self.store.following()? {
                None => self.order::<()>(Command::Meet)?,
                // A server far away hears of an agent by what it does, and of
                // one that only reads now and then.
                Some(Following { trouble, .. }) => {
                    let lately = self.store.met(name)?.is_some_and(|at| now() - at < HOUR);
                    if trouble.is_none() && !lately {
                        let _ = self.order::<()>(Command::Meet);
                    }
                }
            }
        }
        Ok(self)
    }

    /// Has something done for whoever is asking.
    pub fn order<T: DeserializeOwned>(&mut self, command: Command) -> lihua_sync::Result<T> {
        lihua_sync::order(&mut self.store, &self.actor, command)
    }

    /// Whether it is up to this computer that letters go out.
    pub fn sends(&self) -> Result<bool> {
        Ok(matches!(self.machine, Machine::Own) && self.store.followed()?.is_none())
    }

    /// What to know about the mail here when the server it comes from is out of
    /// reach.
    pub fn note(&self) -> Result<Option<String>> {
        let Some(Following { heard_at, trouble: Some(trouble), waiting, .. }) = self.store.following()? else {
            return Ok(None);
        };
        let since = heard_at.map(|at| format!(" since {}", print::date(at, &self.zone))).unwrap_or_default();
        let how = if trouble.kind == ProblemKind::SignedOut { ", with `lihua sign-in ADDRESS`" } else { "" };
        let later = if waiting == 0 { "" } else { " What was done here is handed over later." };
        Ok(Some(format!("The mail here is not up to date{since}: {}{how}.{later}", trouble.text)))
    }

    /// The accounts this command can see.
    pub fn accounts(&self) -> Result<Vec<Account>> {
        self.store.check(&self.actor, Level::Read, None)?;
        let accounts = self.store.accounts()?;
        Ok(accounts
            .into_iter()
            .filter(|account| self.store.check(&self.actor, Level::Read, Some(&account.id)).is_ok())
            .collect())
    }

    /// The id of an account given by its address or name.
    pub fn account_id(&self, name: Option<&str>) -> Result<Option<String>> {
        name.map(|name| Ok(self.store.account(name)?.id)).transpose()
    }

    /// A conversation this command may read, by its own id or a message's.
    pub fn thread(&self, id: &str) -> Result<Thread> {
        let thread = if id.starts_with("msg_") {
            self.store.thread(&self.store.message(id)?.thread_id)?
        } else {
            self.store.thread(&ThreadRef::from(id).id)?
        };
        self.store.check(&self.actor, Level::Read, Some(&thread.account_id))?;
        Ok(thread)
    }

    /// The message meant by an id: itself, or the last one others wrote in a
    /// conversation, as far as that was seen.
    pub fn message(&self, id: &str) -> Result<Message> {
        let mut messages = self.seen(id)?;
        let last = messages.iter().rposition(|m| !m.outgoing).unwrap_or(messages.len() - 1);
        Ok(messages.swap_remove(last))
    }

    /// The one message an id names, or all of a conversation.
    pub fn messages(&self, id: &str) -> Result<Vec<Message>> {
        let thread = self.thread(id)?;
        if id.starts_with("msg_") { Ok(vec![self.store.message(id)?]) } else { self.store.messages(&thread.id) }
    }

    /// The same, for something to be done about them: refused if more came
    /// since they were seen.
    pub fn seen(&self, id: &str) -> Result<Vec<Message>> {
        ThreadRef::from(id).check(self.thread(id)?.count)?;
        self.messages(id)
    }

    /// Drafts this command may see: an agent only knows its own, in accounts
    /// that are open to it.
    pub fn mine(&self, drafts: Vec<Draft>) -> Vec<Draft> {
        let mine = |draft: &Draft| match self.actor.agent() {
            None => true,
            agent => {
                draft.agent.as_deref() == agent
                    && self.store.check(&self.actor, Level::Read, Some(&draft.account_id)).is_ok()
            }
        };
        drafts.into_iter().filter(mine).collect()
    }
}
