use std::path::PathBuf;

use base64::Engine as _;
use lihua_core::{
    Account, Attachment, Kind, Level, Message, Settings, Store,
    body::{self, Document},
    sample,
    store::{Actor, Change, Filter, ThreadRef, View, Write, data_dir},
    when,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::OPEN;

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Call {
    /// Opens what there is to open: the user's mail, or the sample they were
    /// looking at. Says which, or that there is neither.
    Open,
    OpenSample { chinese: bool },
    CloseSample,
    Accounts,
    Counts { account: Option<String> },
    Threads(Page),
    Search { text: String, account: Option<String>, limit: u32 },
    Thread { id: String },
    Original { message: String, images: bool },
    Act { change: Doing, threads: Vec<String> },
    FinishOlder { before: i64, account: Option<String> },
    Undo { id: String },
    Welcome { address: String },
    Block { address: String },
    Sort { address: String, kind: Kind },
    Contacts { text: String },
    Drafts,
    Draft { id: String },
    Reply { message: String, all: bool },
    Forward { message: String },
    Write { id: Option<String>, write: Write },
    Send { id: String, at: Option<i64> },
    Decline { id: String, feedback: String },
    Unsend { id: String },
    Discard { id: String },
    Activity { agents: bool, limit: u32 },
    Agents,
    AgentLevel { name: String, level: Level },
    ForgetAgent { name: String },
    Settings,
    SetSettings { settings: Settings },
    UpdateAccount { account: Account },
    RemoveAccount { id: String },
    /// Reads a time as a person writes it.
    When { text: String },
    Refresh,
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
        call => {
            let mut open = OPEN.lock().unwrap();
            let open = open.as_mut().ok_or("no mailbox is open")?;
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
    let _ = request;
    Err("not yet".into())
}

fn sample_dir() -> Result<PathBuf, String> {
    Ok(data_dir().map_err(text)?.join("sample"))
}

fn open() -> Answer {
    let dir = data_dir().map_err(text)?;
    if dir.join("lihua.db").exists() && !Store::open(&dir).and_then(|s| s.accounts()).map_err(text)?.is_empty() {
        crate::open(dir).map_err(text)?;
        return Ok(json!({ "mailbox": "own" }));
    }
    let sample = sample_dir()?;
    if sample.join("lihua.db").exists() {
        crate::open(sample).map_err(text)?;
        return Ok(json!({ "mailbox": "sample" }));
    }
    Ok(json!({ "mailbox": null }))
}

fn open_sample(chinese: bool) -> Answer {
    let dir = sample_dir()?;
    let mut store = Store::open(&dir).map_err(text)?;
    if store.accounts().map_err(text)?.is_empty() {
        sample::fill(&mut store, chinese).map_err(text)?;
    }
    drop(store);
    crate::open(dir).map_err(text)?;
    Ok(json!({ "mailbox": "sample" }))
}

fn close_sample() -> Answer {
    *OPEN.lock().unwrap() = None;
    let dir = sample_dir()?;
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(text)?;
    }
    open()
}

fn answer(store: &mut Store, call: Call) -> Answer {
    let me = &Actor::User;
    match call {
        Call::Open | Call::OpenSample { .. } | Call::CloseSample => unreachable!("answered before"),
        Call::Accounts => json(store.accounts()),
        Call::Counts { account } => json(store.counts(account.as_deref())),
        Call::Threads(page) => json(store.threads(&Filter {
            view: page.view,
            account_id: page.account,
            machines: page.machines,
            unread: page.unread,
            limit: page.limit,
            offset: page.offset,
        })),
        Call::Search { text, account, limit } => json(store.search(&text, account.as_deref(), limit)),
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
        Call::RemoveAccount { id } => json(store.remove_account(&id)),
        Call::When { text } => json(when::parse(&text, lihua_core::now())),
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
    let document = match &message.html {
        Some(html) => Document::from_html(html),
        None => Document::from_text(&message.text),
    };
    let local = |mut html: String| {
        for (id, path) in pictures(&message.attachments) {
            html = html.replace(&format!("src=\"cid:{id}\""), &format!("src=\"file://{path}\""));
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
