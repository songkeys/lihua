//! Who gets to the mail: the user with their mailboxes and their devices, and
//! the agents that they let in. No agent lets itself in, or another one.

use std::{
    fmt::Display,
    io::{BufRead, IsTerminal, Write as _, stdin},
    path::Path,
    sync::{Arc, mpsc::channel},
    thread,
    time::Duration,
};

use lihua_core::{
    Endpoint, Hosts, Problem, ProblemKind, Security, Server, Store,
    store::{self, Actor, Command as Order, Following, Whose},
};
use lihua_sync::{
    Error, Machine, MicrosoftPage,
    protocol::{AgentToken, Code, Enter, Who},
    providers::{self, Provider},
};
use rpassword::{ConfigBuilder, prompt_password_with_config};
use serde_json::{Value, json};

use crate::{
    args::{AgentAction, DeviceAction, SignIn},
    print,
    run::{Result, ask, refuse, reply, sure},
    session::Session,
};

/// The server that we run.
const OFFICIAL: &str = "https://lihua.app";

/// What stands before the code in a link for another device.
const LINK: &str = "/link#";

fn only_the_user(actor: &Actor) -> Result<()> {
    match actor {
        Actor::User => Ok(()),
        Actor::Agent(_) => refuse("only the user can do this, at a terminal of their own"),
    }
}

/// Says something before there is a result.
fn say(text: impl Display) {
    let _ = writeln!(anstream::stderr(), "{text}");
}

/// Signs in with a mailbox. Where there is no mail yet it leads to a server, and
/// otherwise the mailbox comes to those that are here.
pub fn sign_in(actor: &Actor, with: SignIn) -> Result {
    only_the_user(actor)?;
    let dir = store::data_dir()?;
    let open = || -> Result<Store> {
        // Its server may have forgotten this computer meanwhile.
        lihua_sync::catch_up(&dir)?;
        Ok(Store::open(&dir)?)
    };
    let here = store::find()?.filter(|(whose, _)| *whose == Whose::Own).map(|_| open()).transpose()?;
    let to = match here.as_ref().map(Store::following).transpose()?.flatten() {
        _ if here.is_none() => Some((with.server.as_deref().unwrap_or(OFFICIAL).to_owned(), Who::Anybody)),
        _ if with.server.is_some() => return refuse("this computer has mail already, and it stays where that is kept"),
        // It has forgotten this computer, which has to come there again.
        Some(Following { server, trouble: Some(Problem { kind: ProblemKind::SignedOut, .. }), .. }) => {
            Some((server, Who::Known))
        }
        _ => None,
    };
    if let Some((server, Who::Anybody)) = &to {
        let (server, _) = lihua_sync::about(server)?;
        say(format!(
            "{} gets and sends your mail from now on. For that it keeps your sign-in details, encrypted. As with most mail services, whoever runs it could read your mail. --server names another one.",
            host(&server)
        ));
    }

    let accounts = here.map(|store| store.accounts()).transpose()?.unwrap_or_default();
    let known = accounts.iter().find(|account| account.addresses().any(|it| it.eq_ignore_ascii_case(&with.email)));
    let (id, before) = known.map(|account| (account.id.clone(), account.server.clone())).unzip();
    let email = known.map_or(&with.email, |account| &account.email);
    let name = with.name.clone().or_else(|| accounts.first().map(|account| account.name.clone()));
    let name = name.unwrap_or_else(called);
    // Gives what to look for it by. On Microsoft's page they may be anybody, whatever address they gave here.
    let come = |new: lihua_sync::SignIn| -> Result<String> {
        let Some((server, who)) = &to else {
            let (mut store, new) = (Store::open(&dir)?, lihua_sync::SignIn { id: id.clone(), ..new });
            return lihua_sync::sign_in(&mut store, &Machine::Own, new).map_err(Error::Told);
        };
        let lihua_sync::SignIn { email, name, password, server: at, .. } = new;
        let (code, device) = (with.invitation.clone(), lihua_sync::device());
        let enter = Enter { email, name, password, server: Some(at), code, device, moving: None, who: *who };
        lihua_sync::enter(&dir, server, &enter).map_err(|error| match error {
            Error::Told(Problem { kind: ProblemKind::Uninvited, text, .. }) => {
                lihua_core::Error::Refused(format!("{text}: come in with --invitation CODE")).into()
            }
            Error::Told(Problem { kind: ProblemKind::Shut, text, .. }) => {
                let other = "sign in with one that is, or with a code from another device: lihua join LINK";
                lihua_core::Error::Refused(format!("{text}; {other}")).into()
            }
            error => error,
        })?;
        Ok(enter.email)
    };

    let provider = provider(&with, before.flatten())?;
    let account = match &provider.hosts {
        None => come(at_microsoft(email, provider.approval)?)?,
        Some(hosts) => {
            if let Some(page) = provider.password_page {
                say(format!("{} wants {} for this. You make one at {page}", provider.name, a(wanted(&provider))));
            }
            if let Some(approval) = provider.approval {
                say(format!("If it does not let you, an administrator has to let mail apps in first: {approval}"));
            }
            loop {
                let (password, server) = (password(&provider, email)?, Server::Hosts(hosts.clone()));
                let new = lihua_sync::SignIn { id: None, email: email.clone(), name: name.clone(), password, server };
                match come(new) {
                    // Most often it was typed wrong, or is the one for the website.
                    Err(Error::Told(problem)) if problem.kind == ProblemKind::Password && stdin().is_terminal() => {
                        say(print::red(problem.text));
                    }
                    came => break came?,
                }
            }
        }
    };
    let reply = arrived(&dir, to.is_some())?;
    named(&dir, &account, with.name, provider.hosts.is_some())?;
    Ok(reply)
}

/// What the user of this computer is called, unless that is only a word to log
/// in with.
fn called() -> String {
    Some(lihua_sync::user()).filter(|name| name.trim().contains(' ') || !name.is_ascii()).unwrap_or_default()
}

/// Puts the user's name on the letters of a mailbox: the one they gave, or the
/// one they say now if it has none. Microsoft tells it, so there nobody `asks`.
fn named(dir: &Path, account: &str, given: Option<String>, asks: bool) -> Result<()> {
    let mut store = Store::open(dir)?;
    // The server may know the mailbox by an address that it had before. Then it has a name too.
    let Ok(account) = store.account(account) else { return Ok(()) };
    let name = match given {
        None if asks && account.name.is_empty() && stdin().is_terminal() => {
            ask("Your name, to go with your letters. Without one people only see your address: ")
        }
        given => given.unwrap_or_default(),
    };
    if name.is_empty() || name == account.name {
        return Ok(());
    }
    let change = [("name".to_owned(), json!(name))].into_iter().collect();
    lihua_sync::order(&mut store, &Actor::User, Order::UpdateAccount { id: account.id, change })
}

/// Where the mail of an address is: as somebody says, as it was before, or as
/// Lihua finds out.
fn provider(with: &SignIn, before: Option<Server>) -> Result<Provider> {
    let at = |endpoint: &Endpoint| match with.no_tls {
        true => Endpoint { security: Security::Plain, ..endpoint.clone() },
        false => endpoint.clone(),
    };
    let said = with.imap.as_ref().zip(with.smtp.as_ref()).map(|(imap, smtp)| {
        Server::Hosts(Hosts { username: with.email.clone(), imap: at(imap), smtp: at(smtp), keeps_sent: false })
    });
    let known = providers::for_email(&with.email);
    let mut provider = match (said.or(before), known) {
        (None, Some(provider)) => provider,
        (None, None) => match providers::guess(&with.email)? {
            Some(provider) => provider,
            None => {
                let email = &with.email;
                return refuse(format!(
                    "Lihua does not find the mail server of {email}. Say where it is with --imap and --smtp"
                ));
            }
        },
        (Some(server), known) => {
            let hosts = if let Server::Hosts(hosts) = server { Some(hosts) } else { None };
            let (name, nothing) = (with.email.clone(), None);
            let other = Provider {
                name,
                hosts: None,
                password_page: nothing,
                words: nothing,
                company: false,
                approval: nothing,
            };
            Provider { hosts, ..known.unwrap_or(other) }
        }
    };
    if let (Some(hosts), Some(username)) = (&mut provider.hosts, &with.username) {
        hosts.username = username.clone();
    }
    Ok(provider)
}

/// What a service calls the password that it wants from an app.
fn wanted(provider: &Provider) -> &'static str {
    match provider.words {
        _ if provider.password_page.is_none() => "password",
        Some("apple") => "app-specific password",
        Some("qq" | "exmail" | "netease" | "qiye") => "authorization code",
        Some("alibaba") => "client password",
        Some("feishu" | "lark") => "dedicated password",
        _ => "app password",
    }
}

/// With the article that goes before it.
fn a(what: &str) -> String {
    format!("{} {what}", if what.starts_with('a') { "an" } else { "a" })
}

/// Asks for a password without showing it, or takes it from whatever is piped in.
fn password(provider: &Provider, email: &str) -> Result<String> {
    let wrong = |error| lihua_core::Error::from(error);
    let password = if stdin().is_terminal() {
        let shown = ConfigBuilder::new().password_feedback_mask('*').build();
        prompt_password_with_config(format!("The {} for {email}: ", wanted(provider)), shown).map_err(wrong)?
    } else {
        let mut line = String::new();
        stdin().read_line(&mut line).map_err(wrong)?;
        line.trim_end_matches(['\r', '\n']).to_owned()
    };
    // Some show them in groups of four; the spaces are not part of them.
    let made = provider.password_page.is_some();
    let password = if made { password.split_whitespace().collect() } else { password };
    if password.is_empty() { refuse("no password was given") } else { Ok(password) }
}

/// Has the user sign in on a page of Microsoft's. Their browser may be on
/// another computer, and cannot come back to this one then.
fn at_microsoft(email: &str, approval: Option<&str>) -> Result<lihua_sync::SignIn> {
    let page = Arc::new(MicrosoftPage::of(email, None)?);
    say(format!("Sign in to Microsoft on this page, in any browser:\n\n{}\n", page.address));
    if let Some(approval) = approval {
        say(format!("If it asks for an administrator, they can allow Lihua for everybody there at\n{approval}\n"));
    }
    say(
        "If that is on another computer, the last page does not open there. Copy its address, which begins with http://localhost, and paste it here:",
    );
    let (tell, told) = channel();
    let (waiting, back) = (page.clone(), tell.clone());
    thread::spawn(move || _ = back.send(waiting.wait()));
    thread::spawn(move || {
        for line in stdin().lock().lines().map_while(std::result::Result::ok).filter(|line| !line.trim().is_empty()) {
            match page.came(line.trim()) {
                Ok(None) => say("That is not where Microsoft sent you last. Paste the whole address:"),
                came => {
                    let _ = tell.send(came);
                    break;
                }
            }
        }
    });
    match told.recv().expect("one of them waits for the browser") {
        Ok(Some(new)) => Ok(new),
        Ok(None) => refuse("you have not signed in at Microsoft"),
        Err(problem) => Err(Error::Told(problem)),
    }
}

/// Links this computer to a server with a code from another device.
pub fn join(server: &str, code: Option<&str>) -> Result {
    let Some((server, code)) = code.map(|code| (server, code)).or_else(|| server.split_once(LINK)) else {
        return refuse("the code is missing: give the whole link, or the address of the server and then the code");
    };
    let dir = store::data_dir()?;
    lihua_sync::join(&dir, server, code)?;
    arrived(&dir, true)
}

/// Fetches what there is, and says whose mail is here now.
fn arrived(dir: &Path, linked: bool) -> Result {
    say(if linked { "This computer is linked. Fetching your mail…" } else { "Fetching your mail…" });
    lihua_sync::flush(dir, &Machine::Own, Duration::ZERO)?;
    let accounts = Store::open(dir)?.accounts()?;
    if accounts.iter().any(|account| account.synced_at.is_none()) {
        say("Letters are still on their way, the newest first. `lihua status` says how far that is.");
    }
    let accounts: Vec<_> = accounts.into_iter().map(|account| account.email).collect();
    let mut text = format!("Your mail is here: {}", accounts.join(", "));
    if linked {
        text += "\n`lihua list` shows the inbox, and `lihua skill install` tells the agents on this computer about it.";
    }
    reply(text, json!({ "accounts": accounts }))
}

pub fn sign_out(session: &mut Session, account: &str) -> Result {
    only_the_user(&session.actor)?;
    let account = session.store.account(account)?;
    let from = session
        .store
        .following()?
        .map_or(String::new(), |it| format!(" from {} and all your devices", host(&it.server)));
    let question = format!(
        "The mail and drafts of {} are deleted{from}, with what you set to later or to leave later. What is in the mailbox itself stays. Go on?",
        account.email
    );
    if !sure(&question) {
        return refuse("nothing has changed");
    }
    lihua_sync::remove_account(&mut session.store, &session.machine, &account.id)?;
    reply(format!("{} is not in Lihua any more.", account.email), json!({ "removed": account.email }))
}

pub fn leave(actor: &Actor, anyway: bool, everything: bool) -> Result {
    only_the_user(actor)?;
    let dir = store::data_dir()?;
    if everything {
        let Some(link) = Store::open(&dir)?.followed()? else { return refuse("this computer is linked to no server") };
        let host = host(&link.server).to_owned();
        let question = format!(
            "{host} deletes your accounts, mail, drafts and settings, and this computer is unlinked. What is in the mailboxes themselves stays. Go on?"
        );
        if !sure(&question) {
            return refuse("nothing has changed");
        }
        lihua_sync::move_out(&dir)?;
        lihua_sync::leave(&dir, true, || {})?;
        return reply(format!("{host} has nothing of yours any more."), json!({ "left": true }));
    }
    lihua_sync::leave(&dir, anyway, || {}).or_else(|error| match error {
        Error::Store(_) => Err(error),
        _ => {
            refuse(format!("{error}. With --anyway it goes without the server, and what that has not heard of is lost"))
        }
    })?;
    reply("This computer is not linked any more. Your mail is still on the server.", json!({ "left": true }))
}

/// A server as people call it: its name alone.
fn host(server: &str) -> &str {
    server.split_once("://").map_or(server, |(_, host)| host).trim_end_matches('/')
}

pub fn devices(session: &Session, action: Option<DeviceAction>) -> Result {
    only_the_user(&session.actor)?;
    let (dir, zone) = (session.store.dir(), &session.zone);
    let devices = || Ok::<_, Error>(lihua_sync::tokens(dir)?.into_iter().filter(|token| !token.agent));
    match action {
        None => {
            let devices: Vec<_> = devices()?.collect();
            let told = devices.iter().map(|device| {
                let used = match device.used {
                    _ if device.this => "this computer".into(),
                    Some(at) => format!("last used {}", print::date(at, zone)),
                    None => "not used yet".into(),
                };
                format!("{}  {used}  {}", print::bold(&device.name), print::dim(&device.id))
            });
            reply(told.collect::<Vec<_>>().join("\n"), json!(devices))
        }
        Some(DeviceAction::Add) => {
            let Code { code, until } = lihua_sync::new_code(dir)?;
            let server = session.store.following()?.expect("it has just given a code").server;
            let link = format!("{}{LINK}{code}", server.trim_end_matches('/'));
            reply(
                format!(
                    "{}\n\nOpen this on the other device, or run `lihua join` with it. It is good once, until {}.",
                    print::bold(&link),
                    print::date(until, zone)
                ),
                json!({ "link": link, "server": server, "code": code, "until": until }),
            )
        }
        Some(DeviceAction::Remove { device }) => {
            let called = |name: &str, id: &str| name.eq_ignore_ascii_case(&device) || id == device;
            let found: Vec<_> = devices()?.filter(|one| called(&one.name, &one.id)).collect();
            let [one] = &found[..] else {
                return refuse(match found.len() {
                    0 => format!("there is no device {device:?}; `lihua devices` lists them"),
                    n => format!("{n} devices are called {device:?}; give the id of one, as `lihua devices` has it"),
                });
            };
            if one.this {
                return refuse("this is the computer you are at: `lihua leave` unlinks it");
            }
            lihua_sync::revoke(dir, &one.id)?;
            reply(
                format!("{} gets nothing new any more. The mail on it stays there until it is unlinked.", one.name),
                json!({ "removed": one }),
            )
        }
    }
}

pub fn agents(session: &mut Session, action: Option<AgentAction>) -> Result {
    only_the_user(&session.actor)?;
    let named = |name: &str| name.trim().to_lowercase();
    match action {
        None => listed(session),
        Some(AgentAction::Token { name, level }) => {
            let name = named(&name);
            let before = session.store.agents()?.into_iter().find(|agent| agent.name == name).map(|agent| agent.level);
            let level = level.or(before).unwrap_or(session.store.settings()?.agent_level);
            let AgentToken { token, .. } = lihua_sync::let_agent_in(session.store.dir(), &name, level)?;
            let server = session.store.following()?.expect("it has just given a token").server;
            let address = format!("{server}mcp");
            reply(
                format!(
                    "{}\n\nThis is the token of {name}, and it is shown only now. Whoever has it can use your mail as {name}, whose level is {level}.\nIts MCP server is at {address}. In Claude Code:\n\nclaude mcp add --transport http lihua {address} --header \"Authorization: Bearer {token}\"",
                    print::bold(&token),
                ),
                json!({ "name": name, "level": level, "token": token, "mcp": address }),
            )
        }
        Some(AgentAction::Level { name, level }) => {
            let name = known(session, &name)?;
            session.order::<()>(Order::AgentLevel { name: name.clone(), level })?;
            reply(format!("The level of {name} is {level} now."), json!({ "name": name, "level": level }))
        }
        Some(AgentAction::Default { level }) => {
            set(session, "agentLevel", json!(level))?;
            reply(format!("The level of a new agent is {level} now."), json!({ "default": level }))
        }
        Some(AgentAction::On) => {
            set(session, "agents", json!(true))?;
            reply("Agents can use Lihua, each as far as its level goes.", json!({ "on": true }))
        }
        Some(AgentAction::Off) => {
            set(session, "agents", json!(false))?;
            reply("No agent can use Lihua any more.", json!({ "on": false }))
        }
        Some(AgentAction::Remove { name }) => {
            let name = known(session, &name)?;
            session.order::<()>(Order::ForgetAgent { name: name.clone() })?;
            reply(format!("{name} is forgotten, and its tokens let nobody in."), json!({ "removed": name }))
        }
    }
}

fn set(session: &mut Session, what: &str, to: Value) -> Result<()> {
    session.order(Order::SetSettings { change: [(what.to_owned(), to)].into_iter().collect() })
}

/// The name of an agent as it is kept, if there is one of that name.
fn known(session: &Session, name: &str) -> Result<String> {
    let name = name.trim().to_lowercase();
    if session.store.agents()?.iter().any(|agent| agent.name == name) {
        return Ok(name);
    }
    refuse(format!("there is no agent {name:?}; `lihua agents` lists them"))
}

fn listed(session: &Session) -> Result {
    let (agents, settings) = (session.store.agents()?, session.store.settings()?);
    let tokens = match session.store.following()? {
        Some(Following { trouble: None, .. }) => lihua_sync::tokens(session.store.dir())?,
        _ => vec![],
    };
    let with = |name: &str| tokens.iter().filter(|token| token.agent && token.name == name).count();
    let mut lines: Vec<_> = agents
        .iter()
        .map(|agent| {
            let seen = match agent.last_seen {
                Some(at) => format!("last here {}", print::date(at, &session.zone)),
                None => "has not been here yet".into(),
            };
            let token = match with(&agent.name) {
                0 => String::new(),
                1 => ", has a token".into(),
                n => format!(", has {n} tokens"),
            };
            format!("{}  {}  {seen}{token}", print::bold(&agent.name), agent.level)
        })
        .collect();
    if settings.agents {
        lines.push(format!("The level of a new one is {}.", settings.agent_level));
    } else {
        lines.push(print::amber("No agent can use Lihua now. `lihua agents on` lets them again."));
    }
    let agents = agents.iter().map(|agent| {
        let mut value = json!(agent);
        value["tokens"] = json!(with(&agent.name));
        value
    });
    reply(
        lines.join("\n"),
        json!({ "on": settings.agents, "default": settings.agent_level, "agents": agents.collect::<Vec<_>>() }),
    )
}
