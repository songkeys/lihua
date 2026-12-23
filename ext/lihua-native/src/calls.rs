use std::path::{Path, PathBuf};

use base64::Engine as _;
use lihua_core::{
    Account, Attachment, Kind, Level, Message, Server, Settings, Store,
    body::{self, Document},
    sample,
    store::{self, Actor, Change, Filter, ThreadRef, View, Whose, Write},
    when,
};
use lihua_sync::{CheckError, Error, Unsubscribed, providers, secrets};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{OPEN, command};

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Call {
    /// Opens what there is to open: the user's mail, or the sample they were
    /// looking at. Says which, or that there is neither.
    Open,
    OpenSample {
        chinese: bool,
    },
    CloseSample,
    Accounts,
    Counts {
        account: Option<String>,
    },
    Threads(Page),
    Search {
        text: String,
        account: Option<String>,
        limit: u32,
    },
    Thread {
        id: String,
    },
    Original {
        message: String,
        images: bool,
    },
    Act {
        change: Doing,
        threads: Vec<String>,
    },
    FinishOlder {
        before: i64,
        account: Option<String>,
    },
    Undo {
        id: String,
    },
    Welcome {
        address: String,
    },
    Block {
        address: String,
    },
    Sort {
        address: String,
        kind: Kind,
    },
    Contacts {
        text: String,
    },
    Drafts,
    Draft {
        id: String,
    },
    Reply {
        message: String,
        all: bool,
    },
    Forward {
        message: String,
    },
    Write {
        id: Option<String>,
        write: Write,
    },
    Send {
        id: String,
        at: Option<i64>,
    },
    Decline {
        id: String,
        feedback: String,
    },
    Unsend {
        id: String,
    },
    Discard {
        id: String,
    },
    Activity {
        agents: bool,
        limit: u32,
    },
    Agents,
    AgentLevel {
        name: String,
        level: Level,
    },
    ForgetAgent {
        name: String,
    },
    Settings,
    SetSettings {
        settings: Settings,
    },
    UpdateAccount {
        account: Account,
    },
    RemoveAccount {
        id: String,
    },
    /// Copies an attachment to where the user wants it.
    SaveFile {
        id: String,
        to: PathBuf,
    },
    /// Reads a time as a person writes it.
    When {
        text: String,
    },
    /// Looks for new mail now.
    Refresh,
    /// The service an address belongs to, if Lihua knows it.
    Provider {
        email: String,
    },
    /// Whether a shell finds the `lihua` command that comes with the app.
    Command,
    InstallCommand,
}

/// What waits for the network.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Request {
    /// The service or the server behind an address nobody knows.
    FindServer {
        email: String,
    },
    SignIn {
        account: SignIn,
    },
    /// Fetches the rest of a long message.
    Download {
        message: String,
    },
    Unsubscribe {
        message: String,
    },
}

#[derive(Deserialize)]
struct SignIn {
    /// The account to sign in to again, or none for a new one.
    id: Option<String>,
    email: String,
    name: String,
    password: String,
    server: Server,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Page {
    view: View,
    account: Option<String>,
    machines: Option<bool>,
    unread: bool,
    limit: u32,
    offset: u32,
}

#[derive(Deserialize)]
#[serde(tag = "to", rename_all = "camelCase")]
enum Doing {
    Done,
    Inbox,
    Later { until: Option<i64> },
    Spam,
    Trash,
    Read,
    Unread,
    Pin,
    Unpin,
    Mute,
    Unmute,
    Note { text: String },
}

impl From<Doing> for Change {
    fn from(doing: Doing) -> Change {
        match doing {
            Doing::Done => Change::Done,
            Doing::Inbox => Change::Inbox,
            Doing::Later { until } => Change::Later(until),
            Doing::Spam => Change::Spam,
            Doing::Trash => Change::Trash,
            Doing::Read => Change::Read,
            Doing::Unread => Change::Unread,
            Doing::Pin => Change::Pin,
            Doing::Unpin => Change::Unpin,
            Doing::Mute => Change::Mute,
            Doing::Unmute => Change::Unmute,
            Doing::Note { text } => Change::Note(text),
        }
    }
}

/// A message with its body ready to show.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    #[serde(flatten)]
    message: Message,
    /// Clean HTML for the native text view, and what it quotes.
    html: String,
    history: String,
    designed: bool,
    remote_images: bool,
}

type Answer = Result<Value, String>;

pub fn call(request: &str) -> Result<String, String> {
    let call = serde_json::from_str(request).map_err(|e| format!("bad call {request}: {e}"))?;
    let answer = match call {
        Call::Open => open(),
        Call::OpenSample { chinese } => open_sample(chinese),
        Call::CloseSample => close_sample(),
        Call::Provider { email } => Ok(json!(providers::for_email(&email))),
        Call::Command => Ok(json!(command::installed())),
        Call::InstallCommand => command::install().map(Value::from).map_err(text),
        call => {
            let mut open = OPEN.lock().unwrap();
            let open = open.as_mut().ok_or("no mailbox is open")?;
            if matches!(call, Call::Refresh) {
                open.engine.refresh();
            }
            let before = open.store.total_changes();
            let answer = answer(&mut open.store, call);
            if open.store.total_changes() != before {
                open.engine.poke();
            }
            answer
        }
    };
    answer.map(|value| value.to_string())
}

pub fn request(request: &str) -> Result<String, String> {
    // Its own store: the one that is open answers the app meanwhile.
    let here = || OPEN.lock().unwrap().as_ref().map(|open| open.store.dir().to_owned()).ok_or("no mailbox is open");
    let answer = match serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))? {
        Request::FindServer { email } => json!(providers::guess(&email)),
        Request::SignIn { account } => sign_in(account)?,
        Request::Download { message } => json!(lihua_sync::download(here()?, &message).map_err(text)?),
        Request::Unsubscribe { message } => unsubscribe(here()?, &message).map_err(text)?,
    };
    Ok(answer.to_string())
}

/// Tries the password, and keeps the account when both servers take it.
fn sign_in(new: SignIn) -> Answer {
    if let Err(error) = lihua_sync::check(&new.server, &new.password) {
        return Ok(json!({ "mailbox": null, "problem": problem(&error) }));
    }
    let dir = store::data_dir().map_err(text)?;
    let mut store = Store::open(&dir).map_err(text)?;
    let account = match &new.id {
        Some(id) => {
            let account = Account { server: Some(new.server), ..store.account(id).map_err(text)? };
            store.update_account(&account).map_err(text)?;
            account
        }
        None => store.add_account(&new.email, &new.name, &new.email, Some(new.server)).map_err(text)?,
    };
    if let Err(error) = secrets::set(&account.id, &new.password) {
        if new.id.is_none() {
            store.remove_account(&account.id).map_err(text)?;
        }
        return Err(text(error));
    }
    let open = OPEN.lock().unwrap().as_ref().filter(|open| open.store.dir() == dir).map(|open| open.engine.refresh());
    if open.is_none() {
        crate::open(&dir).map_err(text)?;
        // The sample has served its purpose.
        let _ = std::fs::remove_dir_all(dir.join("sample"));
    }
    Ok(json!({ "mailbox": Whose::Own }))
}

/// Why signing in did not work, for the app to say in the user's language.
fn problem(error: &CheckError) -> Value {
    let (CheckError::Incoming(cause) | CheckError::Outgoing(cause)) = error;
    let (kind, host, said) = match cause {
        Error::Unknown(host) => ("unknown", host.as_str(), None),
        Error::Unreachable(host, _) => ("unreachable", host.as_str(), None),
        Error::Certificate(host, _) => ("certificate", host.as_str(), None),
        Error::Password { host, said } => ("password", host.as_str(), Some(said)),
        Error::NoPasswords(host) => ("noPasswords", host.as_str(), None),
        _ => ("other", "", None),
    };
    json!({ "kind": kind, "host": host, "said": said, "text": error.to_string() })
}

fn unsubscribe(dir: PathBuf, id: &str) -> lihua_sync::Result<Value> {
    let mut store = Store::open(dir)?;
    let message = store.message(id)?;
    let real = store.account(&message.account_id)?.server.is_some();
    let answer = match &message.unsubscribe {
        // The sample asks nobody anything.
        Some(way) if real => lihua_sync::unsubscribe(way)?,
        _ => Unsubscribed::Done,
    };
    store.unsubscribed(&Actor::User, &message, None)?;
    let page = match answer {
        Unsubscribed::Done => None,
        Unsubscribed::Page(url) | Unsubscribed::Mail(url) => Some(url),
    };
    Ok(json!({ "page": page }))
}

fn open() -> Answer {
    let Some((mailbox, dir)) = store::find().map_err(text)? else {
        return Ok(json!({ "mailbox": null }));
    };
    crate::open(&dir).map_err(text)?;
    Ok(json!({ "mailbox": mailbox }))
}

fn open_sample(chinese: bool) -> Answer {
    crate::open(&sample::open(chinese).map_err(text)?).map_err(text)?;
    Ok(json!({ "mailbox": Whose::Sample }))
}

/// Puts the sample away for good, and opens what there is without it.
fn close_sample() -> Answer {
    *OPEN.lock().unwrap() = None;
    let dir = store::data_dir().map_err(text)?.join("sample");
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(text)?;
    }
    open()
}

fn answer(store: &mut Store, call: Call) -> Answer {
    let me = &Actor::User;
    match call {
        Call::Open
        | Call::OpenSample { .. }
        | Call::CloseSample
        | Call::Provider { .. }
        | Call::Command
        | Call::InstallCommand => unreachable!("answered before"),
        Call::Accounts => json(store.accounts()),
        Call::Counts { account } => json(store.counts(account.as_deref())),
        Call::Threads(page) => json(store.threads(&Filter {
            view: page.view,
            account_id: page.account,
            machines: page.machines,
            unread: page.unread,
            limit: page.limit,
            offset: page.offset,
            ..Filter::default()
        })),
        Call::Search { text, account, limit } => json(store.search(me, &text, account.as_deref(), limit)),
        Call::Thread { id } => thread(store, &id),
        Call::Original { message, images } => original(store, &message, images),
        Call::Act { change, threads } => {
            let threads: Vec<ThreadRef> = threads.iter().map(|t| t.parse().unwrap_or_else(|e| match e {})).collect();
            json(store.act(me, &change.into(), &threads, None))
        }
        Call::FinishOlder { before, account } => json(store.finish_older(before, account.as_deref())),
        Call::Undo { id } => json(store.undo(me, &id)),
        Call::Welcome { address } => json(store.welcome(me, &address)),
        Call::Block { address } => json(store.block(me, &address)),
        Call::Sort { address, kind } => json(store.sort_sender(me, &address, kind)),
        Call::Contacts { text } => json(store.contacts(&text, 6)),
        Call::Drafts => json(store.drafts()),
        Call::Draft { id } => json(store.draft(&id)),
        Call::Reply { message, all } => json(store.message(&message).and_then(|message| {
            let own: Vec<String> = store.accounts()?.into_iter().map(|a| a.email).collect();
            Ok(Write::reply(&message, all, &own))
        })),
        Call::Forward { message } => json(store.message(&message).map(|m| Write::forward(&m))),
        Call::Write { id, write } => json(store.write_draft(me, id.as_deref(), &write)),
        Call::Send { id, at } => json(store.send_draft(me, &id, at, None)),
        Call::Decline { id, feedback } => json(store.decline_draft(&id, &feedback)),
        Call::Unsend { id } => json(store.unsend_draft(me, &id)),
        Call::Discard { id } => json(store.discard_draft(me, &id)),
        Call::Activity { agents, limit } => json(store.activity(agents, limit)),
        Call::Agents => json(store.agents()),
        Call::AgentLevel { name, level } => json(store.set_agent_level(&name, level)),
        Call::ForgetAgent { name } => json(store.forget_agent(&name)),
        Call::Settings => json(store.settings()),
        Call::SetSettings { settings } => json(store.set_settings(&settings)),
        Call::UpdateAccount { account } => json(store.update_account(&account)),
        Call::RemoveAccount { id } => {
            secrets::delete(&id).map_err(text)?;
            json(store.remove_account(&id))
        }
        Call::SaveFile { id, to } => json(save_file(store, &id, &to)),
        Call::When { text } => json(when::parse(&text, lihua_core::now())),
        Call::Refresh => Ok(Value::Null),
    }
}

/// Copies a file with what the system knows about it, which is that it came by mail.
fn save_file(store: &Store, id: &str, to: &Path) -> lihua_core::Result<()> {
    let from = store.attachment(id)?.path.ok_or(lihua_core::Error::NotFound(id.to_owned()))?;
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::copy(from, to)?;
    Ok(())
}

/// A conversation with everything the reader shows about it.
fn thread(store: &Store, id: &str) -> Answer {
    let messages = store.messages(id).map_err(text)?.into_iter().map(show).collect::<Vec<_>>();
    Ok(json!({
        "thread": store.thread(id).map_err(text)?,
        "messages": messages,
        "drafts": store.thread_drafts(id).map_err(text)?,
        "activity": store.thread_activity(id, 20).map_err(text)?,
    }))
}

fn show(message: Message) -> Shown {
    let document = Document::of(&message).without_title(&message.subject);
    let local = |mut html: String| {
        for (id, path) in pictures(&message.attachments) {
            html = html.replace(&format!("src=\"cid:{id}\""), &format!("src=\"{}\"", file_url(path)));
        }
        html
    };
    Shown {
        html: local(document.html()),
        history: local(document.history_html()),
        designed: document.designed,
        remote_images: document.remote_images,
        message,
    }
}

/// The address of a file, whatever its name has in it.
fn file_url(path: &str) -> String {
    let path = if cfg!(windows) { format!("/{}", path.replace('\\', "/")) } else { path.to_owned() };
    let mut url = String::from("file://");
    for byte in path.bytes() {
        match byte {
            b'/' | b':' | b'-' | b'_' | b'.' | b'~' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => url.push(byte.into()),
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

fn pictures(attachments: &[Attachment]) -> impl Iterator<Item = (&String, &String)> {
    attachments.iter().filter_map(|a| Some((a.content_id.as_ref()?, a.path.as_ref()?)))
}

fn original(store: &Store, id: &str, images: bool) -> Answer {
    let message = store.message(id).map_err(text)?;
    let html = message.html.unwrap_or_else(|| format!("<pre>{}</pre>", body::escape(&message.text)));
    let attachments = message.attachments;
    Ok(json!(body::original(&html, images, move |cid| {
        let file = attachments.iter().find(|a| a.content_id.as_deref() == Some(cid))?;
        let data = base64::engine::general_purpose::STANDARD.encode(std::fs::read(file.path.as_ref()?).ok()?);
        Some(format!("data:{};base64,{data}", file.mime))
    })))
}

fn json<T: Serialize>(result: lihua_core::Result<T>) -> Answer {
    serde_json::to_value(result.map_err(text)?).map_err(text)
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
