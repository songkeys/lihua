use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use lihua_core::{
    self as core, Attachment, DraftFile, Held, Level, Look, Message, Person, Place, Problem, ProblemKind, Signature,
    Store, Thread,
    body::{self, Document},
    compose,
    notice::{Phrases, Sender},
    paper::{self, Paper},
    sample,
    store::{self, Actor, Change, Command, Filter, Part, Standing, Sweep, View, Whose},
    subject, when,
};
use lihua_sync::{
    Face, Machine, MicrosoftPage, SignIn, Unsubscribed,
    protocol::{Enter, Who},
    providers,
};
use qrcode::{QrCode, render::svg};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(target_os = "ios")]
use crate::visits;
use crate::{OPEN, command, finish, tell};

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Call {
    /// Opens what there is to open: the user's mail, or the sample they were
    /// looking at. Says which, or that there is neither.
    Open,
    /// With the letter the app greets with, which whoever looks around has
    /// read by then.
    OpenSample {
        chinese: bool,
        subject: String,
        greeting: String,
    },
    CloseSample,
    /// The server this mail is a copy of, and whether it can be heard.
    Following,
    Accounts,
    Counts {
        account: Option<String>,
    },
    Threads(Page),
    Search(Search),
    Thread {
        id: String,
    },
    /// A conversation as the list has it, without its letters.
    Head {
        id: String,
    },
    /// The ways to deal with it right where the user is told of it.
    Ways {
        id: String,
    },
    /// Whether the letter of that time is here, which a server may have told an iPhone of.
    Knows {
        id: String,
        at: i64,
    },
    Original {
        message: String,
        images: bool,
    },
    /// Letters as a page that can be printed.
    Paper(Paper),
    /// Changes something.
    Order {
        command: Command,
    },
    /// Puts away what a sweep is for, as far as it was there when the user looked.
    Sweep {
        what: Sweep,
        account: Option<String>,
        look: Look,
    },
    /// What is in Spam or Trash now, for an order to empty it.
    Thrown {
        place: Place,
        account: Option<String>,
    },
    Contacts {
        text: String,
    },
    /// Whose letters may be looked for: people, and a company by its domain.
    Correspondents {
        text: String,
        limit: u32,
    },
    /// What is known about whoever goes by an address.
    Contact {
        address: String,
    },
    /// The files that came from them and went to them.
    FilesWith {
        address: String,
    },
    /// The domain they write from, if everybody there can be turned away.
    Company {
        address: String,
    },
    /// The senders the user has turned away, or wants to hear from first.
    Senders {
        standing: Standing,
    },
    /// What is here of the looks of whoever writes from an address.
    Face {
        address: String,
        company: bool,
    },
    /// What somebody writes with.
    Stamp {
        address: String,
    },
    /// Has a person shown by a picture, which comes as base 64, or by none.
    ChooseFace {
        address: String,
        picture: Option<String>,
    },
    /// Which address of the user's somebody knows them by.
    KnownTo {
        address: String,
    },
    Drafts,
    /// What a letter says, as it goes out.
    Written {
        body: String,
    },
    /// The first words of that, past those that greet whoever it goes to.
    Opening {
        body: String,
        to: Vec<Person>,
    },
    /// What the user ends their letters with.
    Signatures,
    /// Keeps one that they wrote, as Markdown or as HTML of their own.
    SignWith {
        id: Option<String>,
        body: String,
        html: bool,
        files: Vec<DraftFile>,
    },
    /// What Markdown says there, for them to go on with as HTML.
    SmallPrint {
        body: String,
    },
    /// How one stands under a letter: what its words are as HTML, or HTML of
    /// the user's own as a page.
    Signed {
        body: String,
        html: bool,
        files: Vec<DraftFile>,
    },
    Reply {
        message: String,
        all: bool,
    },
    Forward {
        message: String,
    },
    /// Says to the organizer of a meeting whether the user comes.
    Answer {
        message: String,
        answer: core::Answer,
    },
    /// What agents did, and what they read for it too if that is wanted.
    Activity {
        readings: bool,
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
    /// What the user of this machine is called.
    User,
    /// Draws a code that a phone reads with its camera.
    Qr {
        text: String,
    },
    /// Keeps how the app says things, for a phone to tell of mail while it is not open.
    LeavePhrases {
        phrases: Phrases,
    },
    /// What Apple knows this iPhone by.
    #[cfg(target_os = "ios")]
    Registered {
        token: String,
    },
    /// Whether a shell finds the `lihua` command that comes with the app.
    Command,
    InstallCommand,
}

#[derive(Deserialize)]
struct Search {
    text: String,
    account: Option<String>,
    deleted: bool,
    limit: u32,
}

impl Search {
    fn find(&self) -> Answer {
        let searched = OPEN.lock().unwrap().as_ref().map(|open| open.searched.clone());
        let store = searched.as_ref().map(|store| store.lock().unwrap());
        let store = store.as_ref().and_then(|store| store.as_ref()).ok_or("no mailbox is open")?;
        let Search { text, account, deleted, limit } = self;
        let search = |text| {
            let (account_id, deleted, limit) = (account.as_deref(), *deleted, *limit);
            let search = store::Search { text, account_id, deleted, limit, named: &[] };
            store.search(&Actor::User, search)
        };
        // The last word may be on its way to one that can be read, as `has:pd` is.
        let last = text.rfind(char::is_whitespace).map_or(0, |at| at + 1);
        json(search(text).or_else(|error| if last < text.len() { search(&text[..last]) } else { Err(error) }))
    }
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
    /// The address of a page at Microsoft for whoever has this one to sign in on. It sends
    /// them back by the link, or without one to this computer.
    MicrosoftPage {
        email: String,
        link: Option<String>,
    },
    /// Gives what signs them in, once they are back from it: by this link, or else when
    /// this computer hears of it.
    FromMicrosoft {
        link: Option<String>,
    },
    /// Has nobody wait for them any longer.
    LeaveMicrosoft,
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
        who: Who,
    },
    /// The same with a code from a device that is linked already.
    Join {
        server: String,
        code: String,
    },
    /// Moves the mail that this computer has had to itself to a Lihua server. The
    /// app hears how far it is.
    MoveIn {
        server: String,
        code: Option<String>,
        who: Who,
    },
    /// Unlinks it, and deletes the copy it has.
    Leave {
        anyway: bool,
    },
    /// The same after the server has deleted everything too.
    MoveOut,
    /// Has nothing here, for whoever works on Lihua to begin as somebody new
    /// does, or opens what there was before that.
    BeginAnew {
        on: bool,
    },
    /// Makes a code for another device.
    NewCode,
    /// The devices and agents that the server lets in.
    Tokens,
    LetAgentIn {
        name: String,
        level: Level,
    },
    Revoke {
        id: String,
    },
    /// Asks for the picture of a person or the logo of a company.
    FindFace {
        address: String,
        company: bool,
    },
    /// The face of whoever wrote, for the system to show. Nothing waits for long
    /// that nobody has looked for yet.
    Portrait {
        sender: Sender,
    },
    /// Does what a button of a notification says, while the phone shows something else.
    #[cfg(target_os = "ios")]
    Deal {
        id: String,
        way: lihua_core::Way,
        /// When the letter came, if only the server may have it yet.
        at: Option<i64>,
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
    /// Has a picture as such a file that a letter shows from an address.
    FetchPicture {
        address: String,
    },
    /// Copies such a file to where the user wants it.
    SaveFile {
        id: String,
        to: PathBuf,
    },
    /// Copies all of these into a folder, where none takes the place of another.
    SaveFiles {
        ids: Vec<String>,
        to: PathBuf,
    },
    /// Copies a file into the store, for a draft to take along.
    Attach {
        path: PathBuf,
    },
    /// Fetches all of these messages, of which not everything is here.
    Download {
        messages: Vec<String>,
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
    part: Option<Part>,
    priority: Option<bool>,
    limit: u32,
}

/// A message with its body ready to show.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    #[serde(flatten)]
    message: Message,
    /// Its conversation is called something else, and not only for want of a "Re:".
    own_subject: bool,
    /// Clean HTML for the native text view, and what it quotes.
    html: String,
    history: String,
    /// It can be shown as it was sent: it is a page, and all of it is here.
    page: bool,
    designed: bool,
    remote_images: bool,
    /// Nobody should learn that it was opened: it is spam, or was deleted, as
    /// spam often is, or is from somebody who waits to be let in.
    doubtful: bool,
}

type Answer = Result<Value, String>;

pub fn call(request: &str) -> Result<String, String> {
    let call = serde_json::from_str(request).map_err(|e| format!("bad call {request}: {e}"))?;
    let answer = match call {
        Call::Open => {
            // It may be a server that has to let go of this device.
            std::thread::spawn(clear_tries);
            open()
        }
        Call::OpenSample { chinese, subject, greeting } => open_sample(chinese, &subject, &greeting),
        Call::CloseSample => close_sample(),
        Call::Provider { email } => Ok(json!(providers::for_email(&email))),
        Call::User => Ok(json!(lihua_sync::user())),
        Call::Qr { text } => qr(&text),
        Call::Stamp { address } => Ok(json!(lihua_sync::stamp(&address))),
        Call::Command => Ok(json!(command::place())),
        Call::InstallCommand => command::install().map(Value::from).map_err(text),
        Call::Search(search) => search.find(),
        // The letter that greets comes up as the last mailbox closes.
        Call::Face { .. } if OPEN.lock().unwrap().is_none() => Ok(json!(Face::default())),
        call => {
            let mut open = OPEN.lock().unwrap();
            let open = open.as_mut().ok_or("no mailbox is open")?;
            let look = matches!(call, Call::Refresh);
            let before = open.store.total_changes();
            let answer = answer(&mut open.store, call);
            match &open.engine {
                Some(engine) if look => engine.refresh(),
                Some(engine) if open.store.total_changes() != before => engine.poke(),
                _ => {}
            }
            answer
        }
    };
    answer.map(|value| value.to_string())
}

pub fn search(search: &str) -> Result<String, String> {
    let search: Search = serde_json::from_str(search).map_err(|e| format!("bad search {search}: {e}"))?;
    search.find().map(|found| found.to_string())
}

pub fn request(request: &str) -> Result<String, String> {
    // Its own store: the one that is open answers the app meanwhile.
    let here = || OPEN.lock().unwrap().as_ref().map(|open| open.store.dir().to_owned()).ok_or("no mailbox is open");
    let me = &Machine::Own;
    let answer = match serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))? {
        Request::FindServer { email } => told(providers::guess(&email)),
        Request::SignIn { account } => sign_in(account),
        Request::MicrosoftPage { email, link } => told(MicrosoftPage::of(&email, link).map(show_page)),
        Request::FromMicrosoft { link } => from_microsoft(link.as_deref()),
        Request::LeaveMicrosoft => {
            leave_page();
            Ok(Value::Null)
        }
        Request::RemoveAccount { id } => told(remove_account(&here()?, &id)),
        Request::About { server } => {
            told(lihua_sync::about(&server).map(|(server, about)| json!({ "server": server, "open": about.open })))
        }
        Request::Enter { server, account, code, who } => enter(&server, account, code, who),
        Request::Join { server, code } => moved(|dir| lihua_sync::join(dir, &server, &code)),
        Request::MoveIn { server, code, who } => move_in(&here()?, &server, code, who),
        Request::Leave { anyway } => leave(&here()?, anyway),
        Request::MoveOut => {
            let dir = here()?;
            lihua_sync::move_out(&dir).map_err(problem).and_then(|()| leave(&dir, true))
        }
        Request::BeginAnew { on } => begin_anew(on),
        Request::NewCode => told(lihua_sync::new_code(&here()?)),
        Request::Tokens => told(lihua_sync::tokens(&here()?)),
        Request::LetAgentIn { name, level } => told(lihua_sync::let_agent_in(&here()?, &name, level)),
        Request::Revoke { id } => told(lihua_sync::revoke(&here()?, &id)),
        Request::FindFace { address, company } => told(lihua_sync::find_face(here()?, &address, company)),
        Request::Portrait { sender } => told(portrait(here()?, &sender)),
        #[cfg(target_os = "ios")]
        Request::Deal { id, way, at } => {
            visits::deal(&id, way, at);
            Ok(Value::Null)
        }
        Request::FetchFiles { ids } => told(lihua_sync::fetch_files(here()?, me, &ids)),
        Request::File { id } => told(lihua_sync::file(here()?, me, &id)),
        Request::FetchPicture { address } => told(lihua_sync::fetch_picture(here()?, &address)),
        Request::SaveFile { id, to } => told(save_file(here()?, &id, &to)),
        Request::SaveFiles { ids, to } => told(save_files(&here()?, &ids, &to)),
        Request::Attach { path } => told(Store::open(here()?).and_then(|store| store.attach(&path))),
        Request::Download { messages } => told(lihua_sync::download(here()?, me, &messages)),
        Request::Unsubscribe { message } => told(unsubscribe(here()?, &message)),
        Request::Finish => {
            finish();
            Ok(Value::Null)
        }
    };
    let answer = answer.map_or_else(|problem| json!({ "problem": problem }), |answer| json!({ "answer": answer }));
    Ok(answer.to_string())
}

/// The page at Microsoft that the user signs in on now.
static PAGE: Mutex<Option<Arc<MicrosoftPage>>> = Mutex::new(None);

fn show_page(page: MicrosoftPage) -> String {
    leave_page();
    let address = page.address.clone();
    *PAGE.lock().unwrap() = Some(Arc::new(page));
    address
}

fn leave_page() {
    if let Some(page) = PAGE.lock().unwrap().take() {
        page.leave();
    }
}

fn from_microsoft(link: Option<&str>) -> Result<Value, Problem> {
    let page = PAGE.lock().unwrap().clone();
    let back = page.as_ref().map_or(Ok(None), |page| link.map_or_else(|| page.wait(), |link| page.came(link)));
    // Nobody comes back twice.
    PAGE.lock().unwrap().take_if(|now| page.is_some_and(|page| Arc::ptr_eq(now, &page)));
    back.map(|back| json!(back))
}

/// Tries the password, and keeps the account when both servers take it.
fn sign_in(new: SignIn) -> Result<Value, Problem> {
    let dir = store::data_dir().map_err(problem)?;
    lihua_sync::sign_in(&mut Store::open(&dir).map_err(problem)?, &Machine::Own, new)?;
    moved(|_| Ok(()))
}

fn enter(server: &str, account: SignIn, code: Option<String>, who: Who) -> Result<Value, Problem> {
    let SignIn { email, name, password, server: at, .. } = account;
    let device = lihua_sync::device();
    let with = Enter { email, name, password, server: Some(at), code, device, moving: None, who };
    moved(|dir| lihua_sync::enter(dir, server, &with))
}

/// Has mail of the user's own come here, and shows it.
fn moved(come: impl FnOnce(&Path) -> lihua_sync::Result<()>) -> Result<Value, Problem> {
    let dir = store::data_dir().map_err(problem)?;
    come(&dir).map_err(problem)?;
    let open = OPEN
        .lock()
        .unwrap()
        .as_ref()
        .filter(|open| open.store.dir() == dir)
        .map(|open| open.engine.as_ref().map(|engine| engine.refresh()));
    if open.is_none() {
        crate::open(&dir).map_err(problem)?;
        // The sample has served its purpose.
        let _ = std::fs::remove_dir_all(dir.join("sample"));
    }
    Ok(json!({ "mailbox": Whose::Own }))
}

/// Moves the mail of this computer to a server. What is here can be read
/// meanwhile, and goes on as before if it does not work.
fn move_in(dir: &Path, server: &str, code: Option<String>, who: Who) -> Result<Value, Problem> {
    finish();
    let moved = lihua_sync::move_in(dir, server, code, who, |event| tell(&event));
    reopen().and_then(|mailbox| moved.map(|()| mailbox).map_err(problem))
}

/// Unlinks this computer. What is here can be read until that is done, and
/// stays if it does not work.
fn leave(dir: &Path, anyway: bool) -> Result<Value, Problem> {
    finish();
    let left = lihua_sync::leave(dir, anyway, || *OPEN.lock().unwrap() = None);
    reopen().and_then(|mailbox| left.map(|()| mailbox).map_err(problem))
}

/// What there was stays as it is. It is opened again the next time that Lihua
/// starts, too.
fn begin_anew(on: bool) -> Result<Value, Problem> {
    finish();
    *OPEN.lock().unwrap() = None;
    store::keep_in(None);
    clear_tries();
    if on {
        let dir = store::data_dir().map_err(problem)?;
        store::keep_in(Some(dir.join(ANEW).join(lihua_core::now().to_string())));
    }
    reopen()
}

/// Where each time that somebody begins anew has a folder.
const ANEW: &str = "anew";

/// Deletes those that are over. Lihua may have been quit in one of them.
fn clear_tries() {
    let all = store::data_dir().and_then(|dir| Ok(std::fs::read_dir(dir.join(ANEW))?));
    for one in all.into_iter().flatten().flatten().collect::<Vec<_>>() {
        // What does not go now goes the next time.
        let _ = clear(&one.path());
    }
}

/// Deletes a folder with mail, the passwords that the keychain has for it, and
/// what lets this device in at its server.
fn clear(dir: &Path) -> lihua_sync::Result<()> {
    // Another version of Lihua may have made it.
    if let Ok(store) = Store::open(dir) {
        if store.followed()?.is_some() {
            drop(store);
            // Only with what is in the folder can the server be told, so that
            // stays until it has answered.
            lihua_sync::leave(dir, false, || {})?;
        } else {
            for account in store.accounts()? {
                remove_account(dir, &account.id)?;
            }
        }
    }
    Ok(std::fs::remove_dir_all(dir).map_err(lihua_core::Error::from)?)
}

fn reopen() -> Result<Value, Problem> {
    open().map_err(|text| Problem { kind: ProblemKind::Other, host: None, said: None, text })
}

fn remove_account(dir: &Path, id: &str) -> lihua_sync::Result<()> {
    lihua_sync::remove_account(&mut Store::open(dir)?, &Machine::Own, id)
}

fn portrait(dir: PathBuf, sender: &Sender) -> core::Result<Option<String>> {
    // Apple's systems give it a shape of their own.
    let cut = !cfg!(any(target_os = "macos", target_os = "ios"));
    let portrait = lihua_sync::portrait(&Store::open(dir)?, sender, cut, Duration::from_secs(3))?;
    Ok(portrait.map(|png| format!("data:image/png;base64,{}", STANDARD.encode(png))))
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

/// Copies several once all of them are here, so that it is all or nothing.
fn save_files(dir: &Path, ids: &[String], to: &Path) -> lihua_sync::Result<()> {
    let files = ids.iter().map(|id| lihua_sync::file(dir, &Machine::Own, id));
    for file in files.collect::<lihua_sync::Result<Vec<_>>>()? {
        store::copy_into(to, &file)?;
    }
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

fn open() -> Answer {
    let Some((mailbox, dir)) = store::find().map_err(text)? else {
        return Ok(json!({ "mailbox": null }));
    };
    crate::open(&dir).map_err(text)?;
    Ok(json!({ "mailbox": mailbox }))
}

fn open_sample(chinese: bool, subject: &str, greeting: &str) -> Answer {
    crate::open(&sample::open(chinese, Some((subject, greeting))).map_err(text)?).map_err(text)?;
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
        | Call::User
        | Call::Qr { .. }
        | Call::Stamp { .. }
        | Call::Command
        | Call::InstallCommand
        | Call::Search(_) => unreachable!("answered before"),
        Call::Following => json(store.following()),
        Call::Accounts => json(store.accounts()),
        Call::Counts { account } => json(store.counts(account.as_deref())),
        Call::Threads(page) => json(store.threads(&Filter {
            view: page.view,
            account_id: page.account,
            part: page.part,
            priority: page.priority,
            limit: page.limit,
            ..Filter::default()
        })),
        Call::Thread { id } => thread(store, &id),
        Call::Head { id } => json(store.thread(&id)),
        Call::Ways { id } => json(store.ways(&id)),
        Call::Knows { id, at } => json(store.knows(&id, at)),
        Call::Original { message, images } => original(store, &message, images),
        Call::Paper(paper) => printed(store, &paper),
        Call::Order { command } => json(store.order::<Value>(me, command)),
        Call::Sweep { what, account, look } => {
            let threads = store.sweep(what, account.as_deref(), look).map_err(text)?;
            json(store.order::<Value>(me, Command::Act { change: Change::Done, threads, reason: None }))
        }
        Call::Thrown { place, account } => json(store.thrown(place, account.as_deref())),
        Call::Contacts { text } => json(store.contacts(&text, 6)),
        Call::Correspondents { text, limit } => json(store.correspondents(&text, limit)),
        Call::Contact { address } => json(store.contact(&address)),
        Call::FilesWith { address } => json(store.files_with(&address)),
        Call::Company { address } => json(store.company(&address)),
        Call::Senders { standing } => json(store.senders(standing)),
        Call::Face { address, company } => json(lihua_sync::face(store, &address, company)),
        Call::ChooseFace { address, picture } => {
            let picture = picture.map(|it| STANDARD.decode(it)).transpose().map_err(text)?;
            json(lihua_sync::choose_face(store, &address, picture.as_deref()))
        }
        Call::KnownTo { address } => json(store.known_to(&address)),
        Call::Drafts => json(store.drafts_at_hand()),
        Call::Written { body } => Ok(json!(compose::markdown(&body).html())),
        Call::Opening { body, to } => Ok(json!(compose::markdown(&body).snippet(&to))),
        Call::Signatures => signatures(store),
        Call::SignWith { id, body, html, files } => json(store.sign_with(id, &body, html, files)),
        Call::SmallPrint { body } => Ok(json!(compose::small_print(&body))),
        Call::Signed { body, html: false, .. } => Ok(json!(compose::written(&body))),
        Call::Signed { body, files, .. } => Ok(signed(store, body, files)),
        Call::Reply { message, all } => json(store.message(&message).and_then(|message| store.reply(&message, all))),
        Call::Forward { message } => json(store.message(&message).and_then(|message| store.forward(&message))),
        Call::Answer { message, answer } => {
            json(store.message(&message).and_then(|message| store.answer(&message, answer)))
        }
        Call::Activity { readings: true, limit } => json(store.agents_at_work(limit)),
        Call::Activity { readings: false, limit } => json(store.activity(me, true, limit)),
        Call::Agents => json(store.agents()),
        Call::Settings => json(store.settings()),
        Call::LeavePhrases { phrases } => {
            let left = store.leave_phrases(&phrases);
            // What tells in the place of Lihua takes them from there.
            #[cfg(target_os = "ios")]
            crate::bell::hang();
            json(left)
        }
        #[cfg(target_os = "ios")]
        Call::Registered { token } => {
            crate::bell::registered(token);
            Ok(Value::Null)
        }
        Call::When { text } => json(store.zone().and_then(|zone| when::parse(&text, lihua_core::now(), &zone))),
        Call::Refresh => Ok(Value::Null),
    }
}

/// A conversation with everything the reader shows about it.
fn thread(store: &Store, id: &str) -> Answer {
    let thread = store.thread(id).map_err(text)?;
    let mut messages = store.messages(id).map_err(text)?;
    if thread.place == Place::Spam {
        // Whoever sent it would only learn that somebody reads it.
        messages.iter_mut().for_each(|message| message.unsubscribe = None);
    }
    let messages = messages.into_iter().map(|message| show(message, &thread));
    Ok(json!({
        "messages": messages.collect::<Vec<_>>(),
        "thread": thread,
        "drafts": store.thread_drafts(id).map_err(text)?,
        "activity": store.thread_activity(id, 20).map_err(text)?,
    }))
}

/// How the text of a letter mentions a picture that came with it.
const PICTURE: &str = "src=\"cid:";

fn show(mut message: Message, thread: &Thread) -> Shown {
    if let Some(meeting) = &mut message.meeting {
        meeting.notes = Document::from_text(&meeting.notes).html();
    }
    let document = Document::of(&message).without_title(&message.subject);
    let files: HashMap<_, _> = pictures(&message.attachments).collect();
    let local = |html: String| {
        let mut parts = html.split(PICTURE);
        let mut local = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            match part.split_once('"').and_then(|(id, rest)| Some((files.get(id)?, rest))) {
                Some((path, rest)) => local.extend(["src=\"", &file_url(path), "\"", rest]),
                None => local.extend([PICTURE, part]),
            }
        }
        local
    };
    let about = subject::read(&message.subject).1;
    Shown {
        own_subject: thread.meeting.is_none() && !about.is_empty() && about != subject::read(&thread.subject).1,
        html: local(document.html()),
        history: local(document.history_html()),
        page: message.html.is_some() && message.held == Held::Whole,
        designed: document.designed,
        remote_images: document.remote_images,
        doubtful: matches!(thread.place, Place::Screener | Place::Spam | Place::Trash),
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

fn pictures(attachments: &[Attachment]) -> impl Iterator<Item = (&str, &str)> {
    attachments.iter().filter_map(|a| Some((a.content_id.as_deref()?, a.path.as_deref()?)))
}

fn original(store: &Store, id: &str, images: bool) -> Answer {
    let message = store.message(id).map_err(text)?;
    let laid_out = Document::of(&message).laid_out;
    let html = message.html.unwrap_or_default();
    let attachments = message.attachments;
    Ok(json!(body::original(&html, laid_out, images, move |cid| picture(&attachments, cid))))
}

/// The address that a page has a picture from which its letter carries.
fn picture(attachments: &[Attachment], cid: &str) -> Option<String> {
    let file = attachments.iter().find(|a| a.content_id.as_deref() == Some(cid))?;
    let data = STANDARD.encode(std::fs::read(file.path.as_ref()?).ok()?);
    // With its id, for the page to say which one the user presses.
    Some(format!("data:{};file={};base64,{data}", file.mime, file.id))
}

/// All signatures, each with what it says in one line.
fn signatures(store: &Store) -> Answer {
    let all = store.signatures().map_err(text)?;
    let shown = all.iter().map(|signature| {
        let mut shown = json!(signature);
        shown["line"] = json!(signature.document().snippet(&[]));
        shown
    });
    Ok(shown.collect())
}

/// The user may load what they put in there themselves.
fn signed(store: &Store, body: String, files: Vec<DraftFile>) -> Value {
    let paths: HashMap<_, _> = files.iter().filter_map(|it| Some((it.id.clone(), store.file(&it.id).ok()?))).collect();
    let picture = move |id: &str| {
        let path = paths.get(id)?;
        let data = STANDARD.encode(std::fs::read(path).ok()?);
        Some(format!("data:{};base64,{data}", compose::mime_of(&path.to_string_lossy())))
    };
    let html = compose::signed(&Signature { id: String::new(), body, html: true, files });
    json!(body::original(&html, true, true, picture))
}

fn printed(store: &Store, paper: &Paper) -> Answer {
    let messages = paper.letters.iter().map(|letter| store.message(&letter.message));
    let messages = messages.collect::<lihua_core::Result<Vec<_>>>().map_err(text)?;
    Ok(json!(paper::printed(paper, &messages, picture)))
}

fn json<T: Serialize>(result: lihua_core::Result<T>) -> Answer {
    serde_json::to_value(result.map_err(text)?).map_err(text)
}

/// A drawing that a camera reads as `says`, with the light edge around it that
/// it takes to find one. It is in ink on white, also in the dark: few cameras
/// know it the other way round. Each of its squares is five points wide.
fn qr(says: &str) -> Answer {
    let code = QrCode::new(says).map_err(text)?;
    Ok(json!(code.render().dark_color(svg::Color("#152439")).module_dimensions(5, 5).build()))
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
