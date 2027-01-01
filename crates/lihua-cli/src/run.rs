//! What each command does. The MCP server's tools are these same functions.

use std::{
    collections::BTreeSet,
    fs,
    io::{IsTerminal, Read, Write as _, stdin},
    iter,
    path::{Path, PathBuf},
    slice,
    thread::sleep,
    time::Duration,
};

use lihua_core::{
    Account, Answer, Attachment, Counts, Draft, DraftKind, DraftState, Held, Kind, Level, Message, Method, Person,
    Results, compose, now,
    store::{self, Actor, Change, Command as Order, Filter, Outcome, Part, Reading, View, Whose, Write},
    when,
};
use lihua_sync::{Engine, Machine, Unsubscribed};
use serde_json::{Value, json};

use crate::{
    args::{Command, Folder, Leaving, Letter, List, Listing, Search, Threads},
    door, print,
    session::Session,
};

/// For how long `sync` goes on with old mail.
const OLD_MAIL: Duration = Duration::from_secs(30);

pub struct Reply {
    pub text: String,
    pub json: Value,
    /// Everything asked for was done.
    pub done: bool,
}

pub type Result<T = Reply> = lihua_sync::Result<T>;

pub fn reply(text: impl Into<String>, json: Value) -> Result {
    Ok(Reply { text: text.into(), json, done: true })
}

pub fn refuse<T>(why: impl Into<String>) -> Result<T> {
    Err(lihua_core::Error::Refused(why.into()).into())
}

pub fn run(session: &mut Session, command: Command) -> Result {
    match command {
        Command::Status => status(session),
        Command::List(list) => self::list(session, list),
        Command::Search(search) => self::search(session, search),
        Command::Show { threads, quotes } => show(session, &threads, quotes),
        Command::Attachment { ids, to } => attachments(session, &ids, to.as_deref()),

        Command::Done(threads) => change(session, Change::Done, threads),
        Command::Inbox(threads) => change(session, Change::Inbox, threads),
        Command::Move { threads, folder, new } => file(session, folder, new, threads),
        Command::Later { threads, until } => {
            let until = time(session, until.as_deref())?;
            change(session, Change::Later { until }, threads)
        }
        Command::Note { thread, text } => note(session, thread, &text.join(" ")),
        Command::Read(threads) => change(session, Change::Read, threads),
        Command::Unread(threads) => change(session, Change::Unread, threads),
        Command::Pin(threads) => change(session, Change::Pin, threads),
        Command::Unpin(threads) => change(session, Change::Unpin, threads),
        Command::Mute(threads) => change(session, Change::Mute, threads),
        Command::Unmute(threads) => change(session, Change::Unmute, threads),
        Command::Spam(threads) => change(session, Change::Spam, threads),
        Command::Trash(threads) => change(session, Change::Trash, threads),
        Command::Undo { id } => undo(session, id),
        Command::Log { all, limit } => log(session, all, limit),

        Command::Welcome { address } => welcome(session, &address),
        Command::Block { address } => block(session, &address),
        Command::Prioritize { address } => prioritize(session, &address),
        Command::Deprioritize { address } => deprioritize(session, &address),
        Command::Sort { address, kind } => sort(session, &address, kind),
        Command::Unsubscribe { thread, reason } => unsubscribe(session, &thread, reason.as_deref()),

        Command::Drafts => drafts(session),
        Command::Compose { from, letter } => compose(session, from.as_deref(), typed(letter)?),
        Command::Reply { message, all, letter } => answer(session, &message, all, typed(letter)?),
        Command::Forward { message, letter } => forward(session, &message, typed(letter)?),
        Command::Answer { message, answer, body, leaving } => {
            respond(session, &message, answer, typed(Letter { body, leaving, ..Letter::default() })?)
        }
        Command::Edit { draft, letter } => edit(session, &draft, typed(letter)?),
        Command::Discard { draft } => discard(session, &draft),
        Command::Send { draft, leaving } => send(session, &draft, &leaving),
        Command::Unsend { draft } => unsend(session, &draft),

        Command::Sync => sync(session),
        Command::SignOut { account } => door::sign_out(session, &account),
        Command::Devices { action } => door::devices(session, action),
        Command::Agents { action } => door::agents(session, action),
        Command::Watch
        | Command::Mcp
        | Command::SignIn(_)
        | Command::Join { .. }
        | Command::Leave { .. }
        | Command::Server(_)
        | Command::Skill { .. } => unreachable!("run by main"),
    }
}

pub fn time(session: &Session, text: Option<&str>) -> Result<Option<i64>> {
    Ok(text.map(|text| when::parse(text, now(), &session.zone)).transpose()?)
}

pub fn status(session: &Session) -> Result {
    let accounts = session.accounts()?;
    let settings = session.store.settings()?;
    let mut lines = vec![];
    let level = match &session.actor {
        Actor::User => {
            lines.push("You are the user of this mailbox.".into());
            None
        }
        Actor::Agent(name) => {
            let known = session.store.agents()?.into_iter().find(|agent| agent.name == *name);
            let level = known.map_or(settings.agent_level, |agent| agent.level);
            lines.push(format!("You are the agent {name}. {}", may(level)));
            Some(level)
        }
    };
    if session.whose == Whose::Sample {
        lines.push("This is the sample mailbox: nothing in it is real, and nothing leaves it.".into());
    }
    let server = session.store.following()?;
    if let Some(following) = &server {
        lines.push(format!("The mail is looked after by the server at {}", following.server.trim_end_matches('/')));
    }
    let mut counted = vec![];
    for account in &accounts {
        let counts = session.store.counts(Some(&account.id))?;
        lines.push(String::new());
        // Many an account is called what its address is.
        let addresses: Vec<_> = account.addresses().filter(|it| **it != account.label).map(String::as_str).collect();
        lines.push(format!("{}  {}", print::bold(&account.label), addresses.join(", ")).trim_end().to_owned());
        lines.push(format!("  {}", tally(&counts)));
        if !account.folders.is_empty() {
            let unread = |name| counts.folders.get(name).map_or(String::new(), |n| format!(" ({n} unread)"));
            let folders: Vec<_> = account.folders.iter().map(|name| format!("{name}{}", unread(name))).collect();
            lines.push(format!("  folders: {}", folders.join(", ")));
        }
        if let Some(limit) = level.filter(|level| account.agent_level < *level).map(|_| account.agent_level) {
            lines.push(format!("  Here an agent may go no further than \"{limit}\"."));
        }
        match (&account.error, account.synced_at) {
            (Some(error), _) => lines.push(format!("  {}", print::red(&error.text))),
            (None, Some(at)) => {
                lines.push(print::dim(format!("  in step with its mail server at {}", print::date(at, &session.zone))))
            }
            (None, None) => {}
        }
        let reach = print::reach(slice::from_ref(account), &session.zone, session.machine.keeps_since());
        lines.extend(reach.map(|reach| format!("  {reach}")));
        counted.push(json!({
            "id": account.id, "email": account.email, "aliases": account.aliases, "name": account.name, "label": account.label,
            "agentLevel": account.agent_level, "syncedAt": account.synced_at, "error": account.error,
            "reaches": account.reaches, "folders": account.folders, "counts": counts,
        }));
    }
    let drafts = session.mine(session.store.drafts_at_hand()?);
    if !drafts.is_empty() && session.actor != Actor::User {
        lines.push(String::new());
        lines.push(print::drafts(&drafts, &accounts, &session.zone));
    }
    reply(
        lines.join("\n"),
        json!({
            "agent": session.actor.agent(), "level": level, "mailbox": session.whose, "server": server,
            "accounts": counted, "drafts": drafts,
        }),
    )
}

/// What a level lets an agent do, for the agent to read.
fn may(level: Level) -> &'static str {
    match level {
        Level::Off => "You may not do anything here.",
        Level::Read => "You may list, search and read.",
        Level::Triage => {
            "You may read and sort mail: done, later, folders, pin, mute, note, unsubscribe. You may not write any."
        }
        Level::Send => {
            "You may read, sort, write and send mail. What you send leaves after a minute, in which the user can read and stop it."
        }
    }
}

fn tally(counts: &Counts) -> String {
    let parts = [
        ("inbox", counts.inbox),
        ("from priority senders", counts.priority),
        ("unread from people, invitations and codes", counts.unread),
        ("later", counts.later),
        ("screener", counts.screener),
        ("drafts", counts.drafts),
        ("drafts by agents", counts.waiting),
        ("outbox", counts.outbox),
    ];
    let parts = parts.iter().enumerate().filter(|(i, (_, n))| *i == 0 || *n > 0);
    parts.map(|(_, (what, n))| format!("{what} {n}")).collect::<Vec<_>>().join(", ")
}

pub fn list(session: &mut Session, list: List) -> Result {
    let part = match () {
        _ if list.people => Some(Part::People),
        _ if list.invitations => Some(Part::Invitations),
        _ if list.machines => Some(Part::Machines),
        _ => None,
    };
    let account_id = session.account_id(list.show.account.as_deref())?;
    let view = match list.folder {
        Some(name) => View::Folder(folder(session, &name)?),
        None => list.place,
    };
    let anywhere = matches!(view, View::Pinned | View::Folder(_));
    let (actor, limit) = (session.actor.clone(), list.show.limit);
    let filter = Filter { actor, view, account_id, part, unread: list.unread, limit, ..Filter::default() };
    let threads = session.store.threads(&filter)?;
    session.store.note_readings(&session.actor, vec![Reading::List(filter.view)])?;
    listing(session, &threads, &list.show, anywhere)
}

/// What a folder is called that somebody has named in their own way.
fn folder(session: &Session, name: &str) -> Result<String> {
    let folders: BTreeSet<String> = session.accounts()?.into_iter().flat_map(|account| account.folders).collect();
    let same = |folder: &&String| folder.to_lowercase() == name.to_lowercase();
    if let Some(folder) = folders.get(name).or_else(|| folders.iter().find(same)) {
        return Ok(folder.clone());
    }
    let there = folders.into_iter().collect::<Vec<_>>().join(", ");
    refuse(match &*there {
        "" => "the user has no folders".into(),
        there => format!("there is no folder {name:?}, only {there}"),
    })
}

pub fn search(session: &mut Session, search: Search) -> Result {
    let account = session.account_id(search.show.account.as_deref())?;
    let (text, limit) = (search.words.join(" "), search.show.limit);
    if text.trim().is_empty() {
        return refuse("say what to look for; a list shows what is in a place");
    }
    let what = store::Search { text: &text, account_id: account.as_deref(), limit, ..Default::default() };
    let (results, asked) = lihua_sync::search(&session.store, &session.machine, &session.actor, what)?;
    let Results { best, threads, elsewhere, instead } = results;
    session.store.note_readings(&session.actor, vec![Reading::Search(text)])?;
    let mut parts: Vec<_> =
        instead.iter().map(|text| print::dim(format!("Nothing says that. Found for: {text}"))).collect();
    if !best.is_empty() {
        parts.push(format!("Most likely meant:\n{}", listed(session, &best, &search.show, true)?));
    }
    let all = listed(session, &threads, &search.show, true)?;
    parts.push(if best.is_empty() { all } else { format!("All others, newest first:\n{all}") });
    if elsewhere > 0 {
        parts.push(print::dim(format!("{elsewhere} more in spam and trash. They are listed with in:anywhere.")));
    }
    let mut accounts = session.accounts()?;
    accounts.retain(|it| account.as_ref().is_none_or(|id| it.id == *id));
    parts.extend(print::reach(&accounts, &session.zone, session.machine.keeps_since()));
    parts.extend(print::asked(&asked, &accounts));
    let text = if search.show.ids {
        ids(best.iter().chain(&threads))
    } else {
        parts.iter().map(|part| part.trim_end()).collect::<Vec<_>>().join("\n\n")
    };
    let named = |threads: &[lihua_core::Thread]| threads.iter().map(named).collect::<Vec<_>>();
    let json = json!({ "best": named(&best), "threads": named(&threads), "elsewhere": elsewhere, "instead": instead });
    reply(text, json)
}

fn listing(session: &Session, threads: &[lihua_core::Thread], show: &Listing, place: bool) -> Result {
    let text = if show.ids { ids(threads) } else { listed(session, threads, show, place)? };
    reply(text, threads.iter().map(named).collect())
}

fn ids<'a>(threads: impl IntoIterator<Item = &'a lihua_core::Thread>) -> String {
    threads.into_iter().map(print::seen).collect::<Vec<_>>().join("\n")
}

fn listed(session: &Session, threads: &[lihua_core::Thread], show: &Listing, place: bool) -> Result<String> {
    let mut text = print::threads(threads, &session.accounts()?, &session.zone, place);
    if !threads.is_empty() && threads.len() as u32 == show.limit {
        text.push_str(&print::dim(format!("The first {}; there may be more.", show.limit)));
    }
    Ok(text)
}

/// A conversation as JSON, with the id that says how much of it was seen.
fn named(thread: &lihua_core::Thread) -> Value {
    let mut value = json!(thread);
    value["id"] = json!(print::seen(thread));
    value
}

pub fn show(session: &mut Session, ids: &[String], quotes: bool) -> Result {
    let accounts = session.accounts()?;
    let mut all = vec![];
    for id in ids {
        all.extend(session.messages(id)?.into_iter().map(|message| message.id));
    }
    // What is missing of them comes in one go: every time takes a sign-in.
    let why = lihua_sync::download(session.store.dir(), &session.machine, &all).err().map(|e| e.to_string());
    let (mut texts, mut shown, mut read) = (vec![], vec![], vec![]);
    for id in ids {
        let (thread, messages) = (session.thread(id)?, session.messages(id)?);
        let drafts = session.mine(session.store.thread_drafts(&thread.id)?);
        let (zone, cut) = (&session.zone, why.as_deref());
        let about = print::Shown { thread: &thread, messages: &messages, drafts: &drafts, zone, cut };
        texts.push(print::conversation(&about, &accounts, &session.actor, quotes));
        let messages = messages.iter().map(|message| {
            let mut value = json!(message);
            if quotes {
                value["quoted"] = json!(message.history);
            }
            value
        });
        shown.push(json!({ "thread": named(&thread), "messages": messages.collect::<Vec<_>>(), "drafts": drafts }));
        read.push(Reading::Open(thread.id));
    }
    session.store.note_readings(&session.actor, read)?;
    reply(texts.join("\n\n"), json!(shown))
}

pub fn attachments(session: &mut Session, ids: &[String], to: Option<&Path>) -> Result {
    let mut files = vec![];
    for id in ids {
        let (mut file, mut path) = attachment(session, id)?;
        if let Some(folder) = to {
            let there = free(folder, &file.name)?;
            fs::copy(&path, &there).map_err(lihua_core::Error::from)?;
            path = there;
        }
        file.path = Some(path.display().to_string());
        files.push(file);
    }
    let paths: Vec<_> = files.iter().filter_map(|file| file.path.clone()).collect();
    reply(paths.join("\n"), json!(files))
}

/// An attachment and where it is, fetched if it was not here.
pub fn attachment(session: &mut Session, id: &str) -> Result<(Attachment, PathBuf)> {
    let file = session.store.attachment(id)?;
    // Whoever may read the letter may have it.
    session.message(&file.message_id)?;
    let path = lihua_sync::file(session.store.dir(), &session.machine, id)?;
    session.store.note_readings(&session.actor, vec![Reading::Fetch(id.to_owned())])?;
    Ok((file, path))
}

/// Where `name` can go in `folder` without taking the place of another file.
fn free(folder: &Path, name: &str) -> Result<PathBuf> {
    fs::create_dir_all(folder).map_err(lihua_core::Error::from)?;
    let folder = fs::canonicalize(folder).map_err(lihua_core::Error::from)?;
    let name = Path::new(Path::new(name).file_name().unwrap_or("attachment".as_ref()));
    let (stem, end) = (name.file_stem().unwrap_or_default().display(), name.extension());
    let end = end.map(|end| format!(".{}", end.display())).unwrap_or_default();
    let names = (2..).map(|n| format!("{stem} {n}{end}"));
    let paths = std::iter::once(name.display().to_string()).chain(names).map(|name| folder.join(name));
    Ok(paths.into_iter().find(|path| !path.exists()).expect("numbers do not run out"))
}

pub fn file(session: &mut Session, Folder { to, from }: Folder, new: bool, threads: Threads) -> Result {
    let change = match to {
        Some(name) => match folder(session, &name) {
            Err(_) if new => Change::File { folder: name, new },
            there => Change::File { folder: there?, new },
        },
        None => Change::Unfile { folder: folder(session, &from.unwrap_or_default())? },
    };
    self::change(session, change, threads)
}

pub fn change(session: &mut Session, change: Change, threads: Threads) -> Result {
    let done = match &change {
        Change::Done => "Done".into(),
        Change::Inbox => "Back in the inbox".into(),
        Change::Later { until: Some(until) } => format!("Out of the way until {}", print::date(*until, &session.zone)),
        Change::Later { until: None } => "Out of the way until someone answers".into(),
        Change::Spam => "Reported as spam".into(),
        Change::Trash => "In the trash".into(),
        Change::Read => "Read".into(),
        Change::Unread => "Unread".into(),
        Change::Pin => "Pinned".into(),
        Change::Unpin => "Not pinned any more".into(),
        Change::File { folder, .. } => format!("Moved to {folder}"),
        Change::Unfile { folder } => format!("Taken out of {folder}"),
        Change::Mute => "Muted".into(),
        Change::Unmute => "Not muted any more".into(),
        Change::Note { text } if text.trim().is_empty() => "The note is gone".into(),
        Change::Note { .. } => "Noted".to_owned(),
    };
    let ids = threads.ids.into_iter().map(Into::into).collect();
    let outcome = session.order(Order::Act { change, threads: ids, reason: threads.reason })?;
    self::outcome(&done, &outcome)
}

fn outcome(done: &str, outcome: &Outcome) -> Result {
    Ok(Reply { text: print::outcome(done, outcome), json: json!(outcome), done: outcome.failed() == 0 })
}

pub fn note(session: &mut Session, thread: String, text: &str) -> Result {
    change(session, Change::Note { text: text.to_owned() }, Threads { ids: vec![thread], reason: None })
}

pub fn undo(session: &mut Session, id: Option<String>) -> Result {
    let Some(id) = id.map_or_else(|| session.store.last_batch(&session.actor), |id| Ok(Some(id)))? else {
        return refuse("there is nothing to take back");
    };
    let outcome = session.order(Order::Undo { id })?;
    self::outcome("Taken back", &outcome)
}

fn log(session: &Session, all: bool, limit: u32) -> Result {
    let items = session.store.activity(&session.actor, !all, limit)?;
    reply(print::log(&items, &session.zone), json!(items))
}

/// The address someone goes by, or the one a conversation came from.
fn sender(session: &Session, text: &str) -> Result<String> {
    if text.starts_with("thr_") || text.starts_with("msg_") {
        return Ok(session.message(text)?.from.address);
    }
    Ok(person(text).address)
}

pub fn welcome(session: &mut Session, who: &str) -> Result {
    let address = sender(session, who)?;
    let outcome = session.order(Order::Welcome { address: address.clone() })?;
    self::outcome(&format!("Let {} in", whom(&address)), &outcome)
}

pub fn block(session: &mut Session, who: &str) -> Result {
    let address = sender(session, who)?;
    let outcome = session.order(Order::Block { address: address.clone() })?;
    self::outcome(&format!("Mail from {} is spam from now on", whom(&address)), &outcome)
}

/// Somebody, or with `@example.com` everybody there.
fn whom(address: &str) -> String {
    address.strip_prefix('@').map_or_else(|| address.to_owned(), |domain| format!("everybody at {domain}"))
}

pub fn prioritize(session: &mut Session, who: &str) -> Result {
    let address = sender(session, who)?;
    let outcome = session.order(Order::Prioritize { address: address.clone() })?;
    self::outcome(&format!("Mail from {address} comes first from now on"), &outcome)
}

pub fn deprioritize(session: &mut Session, who: &str) -> Result {
    let address = sender(session, who)?;
    let outcome = session.order(Order::Deprioritize { address: address.clone() })?;
    self::outcome(&format!("Mail from {address} lies among the rest again"), &outcome)
}

pub fn sort(session: &mut Session, who: &str, kind: Kind) -> Result {
    let address = sender(session, who)?;
    let outcome = session.order(Order::Sort { address: address.clone(), kind })?;
    self::outcome(&format!("{address} is a {kind} from now on"), &outcome)
}

pub fn unsubscribe(session: &mut Session, id: &str, reason: Option<&str>) -> Result {
    let messages = session.messages(id)?;
    let Some(message) = messages.iter().rfind(|message| message.unsubscribe.is_some()) else {
        return refuse("this mail does not say how to unsubscribe; `lihua block` keeps it out of the inbox");
    };
    let who = message.from.sender(message.kind);
    let (text, open) =
        match lihua_sync::unsubscribe(&mut session.store, &session.machine, &session.actor, message, reason)? {
            Unsubscribed::Done => (format!("{who} was asked to stop writing"), None),
            Unsubscribed::Page(url) => (format!("{who} wants it done on this page: {url}"), Some(url)),
            Unsubscribed::Mail(url) => (format!("{who} wants a letter to this address: {url}"), Some(url)),
        };
    reply(text, json!({ "done": open.is_none(), "open": open }))
}

fn drafts(session: &Session) -> Result {
    session.store.check(&session.actor, Level::Read, None)?;
    let drafts = session.mine(session.store.drafts()?);
    reply(print::drafts(&drafts, &session.accounts()?, &session.zone), json!(drafts))
}

/// A letter as it was typed, with its text read from standard input for "-".
fn typed(mut letter: Letter) -> Result<Letter> {
    if letter.body.as_deref() == Some("-") {
        let mut body = String::new();
        stdin().read_to_string(&mut body).map_err(lihua_core::Error::from)?;
        letter.body = Some(body);
    }
    Ok(letter)
}

pub fn compose(session: &mut Session, from: Option<&str>, letter: Letter) -> Result {
    let account = match (from, &session.accounts()?[..]) {
        (Some(from), _) => session.store.account(from)?,
        (None, [only]) => only.clone(),
        (None, accounts) => {
            let names: Vec<_> = accounts.iter().map(|account| account.email.as_str()).collect();
            return refuse(format!("say which account it goes out from: {}", names.join(", ")));
        }
    };
    // The account goes by a name as well, which is no address to write from.
    let named = |address: &&String| from.is_some_and(|from| from.eq_ignore_ascii_case(address));
    let blank = Write {
        from: account.addresses().find(named).unwrap_or(&account.email).clone(),
        account_id: account.id.clone(),
        kind: DraftKind::New,
        message_id: None,
        to: vec![],
        cc: vec![],
        bcc: vec![],
        subject: String::new(),
        body: String::new(),
        files: vec![],
        signature: None,
        answer: None,
        remind_at: None,
    };
    write(session, None, blank, letter)
}

pub fn answer(session: &mut Session, to: &str, all: bool, letter: Letter) -> Result {
    let start = session.store.reply(&session.message(to)?, all)?;
    write(session, None, start, letter)
}

/// Answers the last letter about a meeting in a conversation, or that one.
pub fn respond(session: &mut Session, id: &str, answer: Answer, letter: Letter) -> Result {
    let messages = session.seen(id)?;
    let invites = |it: &&Message| it.meeting.as_ref().is_some_and(|meeting| meeting.method != Method::Reply);
    let Some(message) = messages.iter().rfind(invites) else { return refuse("this mail is about no meeting") };
    let start = session.store.answer(message, answer)?;
    write(session, None, start, Letter { send: true, ..letter })
}

pub fn forward(session: &mut Session, id: &str, letter: Letter) -> Result {
    let mut message = session.message(id)?;
    if message.held != Held::Whole {
        lihua_sync::download(session.store.dir(), &session.machine, slice::from_ref(&message.id))?;
        message = session.store.message(&message.id)?;
    }
    let start = session.store.forward(&message)?;
    write(session, None, start, letter)
}

pub fn edit(session: &mut Session, id: &str, letter: Letter) -> Result {
    let draft = session.store.draft(id)?;
    let start = Write {
        account_id: draft.account_id,
        kind: draft.kind,
        message_id: draft.message_id,
        from: draft.from,
        to: draft.to,
        cc: draft.cc,
        bcc: draft.bcc,
        subject: draft.subject,
        body: draft.body,
        files: draft.files,
        signature: draft.signature,
        answer: draft.answer,
        remind_at: draft.remind_at,
    };
    write(session, Some(draft.version), start, letter)
}

/// Writes a draft from what it is so far and what is said about it, and
/// sends it if that was asked for too.
fn write(session: &mut Session, over: Option<String>, mut write: Write, letter: Letter) -> Result {
    for (people, said) in [(&mut write.to, &letter.to), (&mut write.cc, &letter.cc), (&mut write.bcc, &letter.bcc)] {
        if !said.is_empty() {
            *people = said.iter().map(|text| person(text)).collect();
        }
    }
    if let Some(subject) = letter.subject {
        write.subject = subject;
    }
    if let Some(body) = letter.body {
        // A picture that stood in the text goes with it.
        let stood = compose::markdown(&write.body).pictures();
        write.files.retain(|file| !stood.contains(&file.id) || body.contains(&file.id));
        write.body = body;
    }
    if let Some(remind) = letter.remind {
        write.remind_at = time(session, Some(&*remind).filter(|text| *text != "never"))?;
    }
    // On a server these are not the files of whoever asks.
    if let (Machine::Serving { .. }, [_, ..]) = (&session.machine, &letter.attach[..]) {
        return refuse("Lihua runs on another computer here, which cannot see your files");
    }
    for path in &letter.attach {
        let file = session.store.attach(path)?;
        if let Some((width, _)) = file.picture {
            let (path, placed) = (path.to_string_lossy(), format!("]({}?width={width}", file.id));
            let ways = [(format!("](<{path}>"), ""), (format!("]({path})"), ")"), (format!("]({path} "), " ")];
            let named = |body: String, (way, end): &(String, &str)| body.replace(way, &format!("{placed}{end}"));
            let body = ways.iter().fold(write.body.clone(), named);
            // A link to it does not show it.
            if compose::markdown(&body).pictures().contains(&file.id) {
                write.body = body;
            }
        }
        write.files.push(file);
    }
    let shown = compose::markdown(&write.body).pictures();
    if let Some(picture) = shown.iter().find(|id| !write.files.iter().any(|file| file.id == **id)) {
        return refuse(format!("the letter shows {picture}, which does not go along: attach it as well"));
    }
    let sends = letter.send || letter.leaving.at.is_some();
    let reason = letter.leaving.reason.clone().filter(|_| !sends);
    let draft: Draft = session.order(Order::Write { over, write, reason })?;
    if sends {
        return send(session, &draft.id, &letter.leaving);
    }
    let shown = print::draft(&draft, &session.accounts()?, &session.zone);
    let how = print::dim(format!("`lihua send {}` sends it", draft.id));
    reply(format!("{shown}{}{how}", caution(session, &draft)?), json!(draft))
}

/// What to know before an answer leaves that also goes to others, if nothing on
/// the letter tells them that the user got it: it names no address of theirs,
/// as with a blind copy, and came over no list.
fn caution(session: &Session, draft: &Draft) -> Result<String> {
    let answers = draft.message_id.as_ref().filter(|_| draft.kind == DraftKind::Reply);
    // It may be gone by now.
    let Some(Ok(message)) = answers.map(|id| session.store.message(id)) else { return Ok(String::new()) };
    let accounts = session.store.accounts()?;
    let is = |one: &Person, other: &Person| one.address == other.address;
    let on = || message.to.iter().chain(&message.cc);
    let wrote = |who: &&Person| iter::once(&message.from).chain(&message.reply_to).any(|author| is(author, who));
    let named = on().any(|who| accounts.iter().flat_map(Account::addresses).any(|own| *own == who.address));
    let mut others = draft.to.iter().chain(&draft.cc).chain(&draft.bcc).filter(|who| !wrote(who));
    if message.outgoing || message.unsubscribe.is_some() || named || !others.any(|who| on().any(|one| is(one, who))) {
        return Ok(String::new());
    }
    let text = "The mail this answers does not name the user, who may have been Bcc’d. Everyone it goes to will see that they got it.";
    Ok(format!("{}\n", print::amber(text)))
}

/// `Name <address>`, or an address alone.
fn person(text: &str) -> Person {
    match text.trim().strip_suffix('>').and_then(|text| text.rsplit_once('<')) {
        Some((name, address)) => Person::new(name.trim().trim_matches('"'), address.trim()),
        None => Person::new("", text.trim()),
    }
}

fn discard(session: &mut Session, id: &str) -> Result {
    let draft = session.store.draft(id)?.version;
    session.order::<()>(Order::Discard { draft })?;
    reply("The draft is gone.", json!({ "id": id }))
}

pub fn send(session: &mut Session, id: &str, leaving: &Leaving) -> Result {
    let at = time(session, leaving.at.as_deref())?;
    let draft = session.store.draft(id)?;
    let caution = caution(session, &draft)?;
    if session.actor == Actor::User && stdin().is_terminal() {
        let letter = print::draft(&draft, &session.accounts()?, &session.zone);
        if !sure(&format!("{letter}{caution}Send it?")) {
            return refuse("not sent");
        }
    }
    // The yes is to what was shown.
    let order = Order::Send { draft: draft.version, at, reason: leaving.reason.clone() };
    let draft: Draft = session.order(order)?;
    let at = draft.send_at.unwrap_or_else(now);
    let back = match session.actor {
        Actor::User => format!("`lihua unsend {id}` takes it back until then"),
        Actor::Agent(_) => format!("until then the user can stop it, and `lihua unsend {id}` takes it back"),
    };
    // Someone who has just pressed return stays to see it go.
    if session.sends()? && session.actor == Actor::User && at - now() <= 60_000 {
        let _ = writeln!(anstream::stderr(), "It leaves at {}. {back}.", print::clock(at, &session.zone));
        return see_off(session, id, at);
    }
    // A server is always there.
    let who = if session.sends()? { " Lihua sends it if it is open then, or `lihua sync` does." } else { "" };
    let leaves = print::date(at, &session.zone);
    let text = format!("{id} leaves {leaves}; {back}.{who}\n{caution}");
    reply(text, json!({ "id": id, "state": draft.state, "at": at }))
}

/// Asks whoever runs the command.
pub fn ask(question: &str) -> String {
    let _ = write!(anstream::stderr(), "{question}");
    let mut answer = String::new();
    let _ = stdin().read_line(&mut answer);
    answer.trim().to_owned()
}

pub fn sure(question: &str) -> bool {
    matches!(&*ask(&format!("{question} [y/N] ")), "y" | "Y" | "yes")
}

/// Waits until a letter has gone out, or did not.
fn see_off(session: &Session, id: &str, at: i64) -> Result {
    // With an error it stays in the queue until there is a connection, which
    // may take hours.
    let leaves =
        |draft: &Draft| matches!(draft.state, DraftState::Queued | DraftState::Sending) && draft.error.is_none();
    let waits_until = |end: i64| -> Result<()> {
        while now() < end && leaves(&session.store.draft(id)?) {
            sleep(Duration::from_millis(200));
        }
        Ok(())
    };
    waits_until(at)?;
    let flushed = lihua_sync::flush(session.store.dir(), &session.machine, Duration::ZERO);
    if let Ok(false) = flushed {
        // The app is open and does it.
        waits_until(at + 15_000)?;
    }
    let draft = session.store.draft(id)?;
    if leaves(&draft) {
        // Whatever else went wrong matters only while the letter is here.
        flushed?;
        return reply("It is still on its way.", json!(draft));
    }
    let why = draft.error.as_ref().map_or("it did not go out", |error| &error.text);
    match draft.state {
        DraftState::Sent => reply("Sent.", json!({ "id": id, "state": draft.state, "threadId": draft.thread_id })),
        DraftState::Editing => reply("It was taken back.", json!(draft)),
        DraftState::Queued | DraftState::Sending => reply(
            format!(
                "It waits for a connection: {why}. Lihua sends it if it is open, or `lihua sync` does; `lihua unsend {id}` takes it back."
            ),
            json!(draft),
        ),
        _ => refuse(why),
    }
}

pub fn unsend(session: &mut Session, id: &str) -> Result {
    let draft = session.store.draft(id)?.version;
    let draft: Draft = session.order(Order::Unsend { draft })?;
    let shown = print::draft(&draft, &session.accounts()?, &session.zone);
    reply(format!("Taken back.\n{shown}"), json!(draft))
}

fn sync(session: &Session) -> Result {
    session.store.check(&session.actor, Level::Read, None)?;
    if !lihua_sync::flush(session.store.dir(), &session.machine, OLD_MAIL)? {
        return reply("Lihua is open and keeps this mailbox in step.", json!({ "arrived": [] }));
    }
    let arrived = session.store.arrived_after(&session.actor, session.last)?;
    let arrived: Vec<_> = arrived.into_iter().map(|(_, message)| message).collect();
    let mut text: Vec<_> = arrived.iter().map(|message| print::arrival(message, &session.zone)).collect();
    text.push(if arrived.is_empty() { "Nothing new.".into() } else { format!("{} new.", arrived.len()) });
    text.extend(print::reach(&session.accounts()?, &session.zone, session.machine.keeps_since()));
    reply(text.join("\n"), json!({ "arrived": arrived }))
}

/// Says every new letter as it comes, until nobody listens any more.
pub fn watch(session: &mut Session, json: bool) -> Result<()> {
    session.store.check(&session.actor, Level::Read, None)?;
    let _engine = Engine::start(session.store.dir(), session.machine.clone(), |_| {})?;
    let mut last = session.last;
    let mut version = None;
    let mut out = anstream::stdout();
    loop {
        let now = session.store.version()?;
        if version.replace(now) != Some(now) {
            let arrived = session.store.arrived_after(&session.actor, last)?;
            if !arrived.is_empty() {
                session.store.note_readings(&session.actor, vec![Reading::List(View::Inbox)])?;
            }
            for (row, message) in arrived {
                last = row;
                let line = if json { json!(message).to_string() } else { print::arrival(&message, &session.zone) };
                if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
                    return Ok(());
                }
            }
        }
        sleep(Duration::from_secs(1));
    }
}
