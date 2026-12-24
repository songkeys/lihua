use std::path::{Path, PathBuf};

use base64::Engine as _;
use lihua_core::{
    Attachment, Message, Problem, ProblemKind, Store,
    body::{self, Document},
    sample,
    store::{self, Actor, Change, Command, Filter, Sweep, View, Whose},
    when,
};
use lihua_sync::{Machine, SignIn, Unsubscribed, protocol::Enter, providers};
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
    /// The server this mail is a copy of, and whether it can be heard.
    Following,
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
    /// Changes something.
    Order {
        command: Command,
    },
    /// Puts away what a sweep is for.
    Sweep {
        what: Sweep,
        account: Option<String>,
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
    Activity {
        agents: bool,
        limit: u32,
    },
    Agents,
    Settings,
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

/// What takes its time, or waits for the network.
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
    RemoveAccount {
        id: String,
    },
    /// Asks for a Lihua server at an address, the way somebody types it.
    About {
        server: String,
    },
    /// Links this computer to a Lihua server, for whoever has the password of a
    /// mailbox. Somebody new may need an invitation.
    Enter {
        server: String,
        account: SignIn,
        code: Option<String>,
    },
    /// The same with a code from a device that is linked already.
    Join {
        server: String,
        code: String,
    },
    /// Unlinks it, and deletes the copy it has.
    Leave {
        anyway: bool,
    },
    /// The same after the server has deleted everything too.
    MoveOut,
    /// Makes a code for another device.
    NewCode,
    /// The devices and agents that the server lets in.
    Tokens,
    LetAgentIn {
        name: String,
    },
    Revoke {
        id: String,
    },
    /// Fetches the files among these that only the server has yet.
    FetchFiles {
        ids: Vec<String>,
    },
    /// Where the file of a letter or a draft is, after fetching it if it was not
    /// here.
    File {
        id: String,
    },
    /// Copies such a file to where the user wants it.
    SaveFile {
        id: String,
        to: PathBuf,
    },
    /// Copies a file into the store, for a draft to take along.
    Attach {
        path: PathBuf,
    },
    /// Fetches all of a message of which not everything is here.
    Download {
        message: String,
    },
    Unsubscribe {
        message: String,
    },
    /// Sends what the user could still take back, and stops.
    Finish,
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
    let me = &Machine::Own;
    let answer = match serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))? {
        Request::FindServer { email } => Ok(json!(providers::guess(&email))),
        Request::SignIn { account } => sign_in(&account),
        Request::RemoveAccount { id } => told(remove_account(&here()?, &id)),
        Request::About { server } => {
            told(lihua_sync::about(&server).map(|(server, about)| json!({ "server": server, "open": about.open })))
        }
        Request::Enter { server, account, code } => enter(&server, account, code),
        Request::Join { server, code } => moved(|dir| lihua_sync::join(dir, &server, &code)),
        Request::Leave { anyway } => leave(&here()?, anyway),
        Request::MoveOut => {
            let dir = here()?;
            lihua_sync::move_out(&dir).map_err(problem).and_then(|()| leave(&dir, true))
        }
        Request::NewCode => told(lihua_sync::new_code(&here()?)),
        Request::Tokens => told(lihua_sync::tokens(&here()?)),
        Request::LetAgentIn { name } => told(lihua_sync::let_agent_in(&here()?, &name)),
        Request::Revoke { id } => told(lihua_sync::revoke(&here()?, &id)),
        Request::FetchFiles { ids } => told(lihua_sync::fetch_files(here()?, me, &ids)),
        Request::File { id } => told(lihua_sync::file(here()?, me, &id)),
        Request::SaveFile { id, to } => told(save_file(here()?, &id, &to)),
        Request::Attach { path } => told(Store::open(here()?).and_then(|store| store.attach(&path))),
        Request::Download { message } => told(lihua_sync::download(here()?, me, &[message])),
        Request::Unsubscribe { message } => told(unsubscribe(here()?, &message)),
        Request::Finish => Ok(finish()),
    };
    let answer = answer.map_or_else(|problem| json!({ "problem": problem }), |answer| json!({ "answer": answer }));
    Ok(answer.to_string())
}

/// Tries the password, and keeps the account when both servers take it.
fn sign_in(new: &SignIn) -> Result<Value, Problem> {
    let dir = store::data_dir().map_err(problem)?;
    lihua_sync::sign_in(&mut Store::open(&dir).map_err(problem)?, &Machine::Own, new)?;
    moved(|_| Ok(()))
}

fn enter(server: &str, account: SignIn, code: Option<String>) -> Result<Value, Problem> {
    let SignIn { email, name, password, server: at, .. } = account;
    let with = Enter { email, name, password, server: Some(at), code, device: lihua_sync::device() };
    moved(|dir| lihua_sync::enter(dir, server, &with))
}

/// Has mail of the user's own come here, and shows it.
fn moved(come: impl FnOnce(&Path) -> lihua_sync::Result<()>) -> Result<Value, Problem> {
    let dir = store::data_dir().map_err(problem)?;
    come(&dir).map_err(problem)?;
    let open = OPEN.lock().unwrap().as_ref().filter(|open| open.store.dir() == dir).map(|open| open.engine.refresh());
    if open.is_none() {
        crate::open(&dir).map_err(problem)?;
        // The sample has served its purpose.
        let _ = std::fs::remove_dir_all(dir.join("sample"));
    }
    Ok(json!({ "mailbox": Whose::Own }))
}

/// Unlinks this computer. What is here can be read until that is done, and
/// stays if it does not work.
fn leave(dir: &Path, anyway: bool) -> Result<Value, Problem> {
    finish();
    let left = lihua_sync::leave(dir, anyway, || *OPEN.lock().unwrap() = None);
    let mailbox = open().map_err(|text| Problem { kind: ProblemKind::Other, host: None, said: None, text });
    left.map_err(problem).and(mailbox)
}

fn remove_account(dir: &Path, id: &str) -> lihua_sync::Result<()> {
    lihua_sync::remove_account(&mut Store::open(dir)?, &Machine::Own, id)
}

/// Copies a file with what the system knows about it, which is that it came by mail.
fn save_file(dir: PathBuf, id: &str, to: &Path) -> lihua_sync::Result<()> {
    let from = lihua_sync::file(dir, &Machine::Own, id)?;
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(lihua_core::Error::from)?;
    }
    std::fs::copy(from, to).map_err(lihua_core::Error::from)?;
    Ok(())
}

fn unsubscribe(dir: PathBuf, id: &str) -> lihua_sync::Result<Value> {
    let mut store = Store::open(dir)?;
    let message = store.message(id)?;
    let page = match lihua_sync::unsubscribe(&mut store, &Machine::Own, &Actor::User, &message, None)? {
        Unsubscribed::Done => None,
        Unsubscribed::Page(url) | Unsubscribed::Mail(url) => Some(url),
    };
    Ok(json!({ "page": page }))
}

fn finish() -> Value {
    // The app may still ask for things meanwhile.
    let engine = OPEN.lock().unwrap().as_mut().and_then(|open| open.engine.stop());
    if let Some(engine) = engine {
        let _ = engine.join();
    }
    Value::Null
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
        Call::Following => json(store.following()),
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
        Call::Order { command } => json(store.order::<Value>(me, command)),
        Call::Sweep { what, account } => {
            let threads = store.sweep(what, account.as_deref()).map_err(text)?;
            json(store.order::<Value>(me, Command::Act { change: Change::Done, threads, reason: None }))
        }
        Call::Contacts { text } => json(store.contacts(&text, 6)),
        Call::Drafts => json(store.drafts()),
        Call::Draft { id } => json(store.draft(&id)),
        Call::Reply { message, all } => json(store.message(&message).and_then(|message| store.reply(&message, all))),
        Call::Forward { message } => json(store.message(&message).and_then(|message| store.forward(&message))),
        Call::Activity { agents, limit } => json(store.activity(agents, limit)),
        Call::Agents => json(store.agents()),
        Call::Settings => json(store.settings()),
        Call::When { text } => json(store.zone().and_then(|zone| when::parse(&text, lihua_core::now(), &zone))),
        Call::Refresh => Ok(Value::Null),
    }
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

fn problem(error: impl Into<lihua_sync::Error>) -> Problem {
    Problem::from(&error.into())
}

fn told<T: Serialize>(result: Result<T, impl Into<lihua_sync::Error>>) -> Result<Value, Problem> {
    Ok(json!(result.map_err(problem)?))
}
