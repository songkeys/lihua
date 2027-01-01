//! A Microsoft with mailboxes in it, which behaves as the real one did in December
//! 2026, as far as Lihua talks to it. The first test that wants it makes it, and it
//! is there for all tests of a process, each with somebody else's mailbox.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{LazyLock, Mutex},
    thread,
};

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use jiff::Timestamp;
use lihua_core::{Held, Microsoft, Server, mime, now};
use percent_encoding::percent_decode_str;
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::{Desk, Manner, Post};

/// All personal accounts are with this company.
pub const PEOPLE: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";
/// The most it says about a folder in one part.
const PAGE: usize = 512;
/// The most it finds.
const FOUND: usize = 275;
/// The most it takes at once.
const LARGE: usize = 4 << 20;
/// Where it keeps what was deleted for a while.
const DELETED: &str = "F-recoverableitemsdeletions=";

static AT: LazyLock<String> = LazyLock::new(|| {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    // SAFETY: a test comes here before anything else, so nobody looks for it yet.
    unsafe { std::env::set_var("LIHUA_MICROSOFT", &at) };
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(|| serve(BufReader::new(stream)));
        }
    });
    at
});
static PERSONS: Mutex<Vec<Person>> = Mutex::new(vec![]);

struct Person {
    /// What they sign in with.
    email: String,
    /// The address of their mailbox, if they have one.
    mailbox: Option<String>,
    tenant: String,
    folders: Vec<Folder>,
    messages: Vec<Message>,
    files: Vec<File>,
    /// Goes up with everything that happens.
    clock: u32,
    /// Tokens from before this one let nobody in.
    since: u32,
    /// How long a token is good for, in seconds.
    lasts: u32,
    /// How many more letters they may send today.
    may_send: u32,
    /// So many questions are put off.
    busy: u32,
    /// So many times it cannot say what is in a letter, and that is its own fault.
    trouble: u32,
    /// The connection breaks in the middle of the next file.
    breaks: bool,
    /// Nobody gets through to it.
    away: bool,
    /// Links to what has changed that are older than this are void.
    forgets: u32,
}

#[derive(Clone)]
struct Folder {
    id: String,
    /// What every mailbox has goes by this too.
    known: &'static str,
    name: String,
    parent: String,
}

#[derive(Clone)]
pub struct Message {
    id: String,
    folder: String,
    raw: Vec<u8>,
    received: i64,
    pub read: bool,
    pub flagged: bool,
    draft: bool,
    /// When it got into the folder, when it was last marked read or unread, and when
    /// something else about it has changed.
    came: u32,
    marked: u32,
    changed: u32,
    /// Where it was before, and until when.
    was_in: Vec<(String, u32)>,
}

/// A file on its way there.
struct File {
    about: Value,
    message: String,
    data: Vec<u8>,
}

/// Why it does not do something.
type No = (u16, &'static str);

/// Somebody's mailbox, as they see it in Outlook.
pub struct Outlook(usize);

/// Asks for something as a browser does. Gives all of the answer.
pub fn browse(address: &str) -> String {
    let (host, path) = address.strip_prefix("http://").unwrap().split_once('/').unwrap();
    let mut stream = TcpStream::connect(host).unwrap();
    stream.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).unwrap();
    let mut answer = vec![0; 64 << 10];
    let length = stream.read(&mut answer).unwrap();
    String::from_utf8(answer[..length].to_vec()).unwrap()
}

/// Signs in on a page of Microsoft's. Gives the address that it sends the browser to then.
pub fn way_back(page: &str) -> String {
    let answer = browse(page);
    answer.split("Location: ").nth(1).unwrap().split("\r\n").next().unwrap().to_owned()
}

impl Desk<Outlook> {
    /// Somebody who has their mail at Microsoft.
    pub fn at_microsoft(test: &str) -> Desk<Outlook> {
        let email = format!("{test}-{}@outlook.example", lihua_core::now());
        let other = Outlook::of(&email);
        let microsoft = Microsoft { tenant: PEOPLE.into(), user: other.user() };
        let (smtp, token) = (Post::new(Manner::Refuses), other.token());
        Desk::with(&email, Server::Microsoft { microsoft }, other, smtp, token)
    }
}

impl Outlook {
    /// Somebody with a mailbox of their own.
    pub fn of(email: &str) -> Outlook {
        Outlook::with(email, Some(email), PEOPLE)
    }

    pub fn with(email: &str, mailbox: Option<&str>, tenant: &str) -> Outlook {
        LazyLock::force(&AT);
        let folder = |(known, name): (&'static str, &str)| Folder {
            id: format!("F-{known}="),
            known,
            name: name.into(),
            parent: if known == "msgfolderroot" { "".into() } else { "F-msgfolderroot=".into() },
        };
        let folders = [
            ("msgfolderroot", "Top of Information Store"),
            ("inbox", "Posteingang"),
            ("drafts", "Entwürfe"),
            ("sentitems", "Gesendet"),
            ("deleteditems", "Papierkorb"),
            ("junkemail", "Junk"),
            ("archive", "Archiv"),
            ("outbox", "Postausgang"),
        ];
        let person = Person {
            email: email.into(),
            mailbox: mailbox.map(str::to_owned),
            tenant: tenant.into(),
            folders: folders.map(folder).into(),
            messages: vec![],
            files: vec![],
            clock: 1,
            since: 0,
            lasts: 3600,
            may_send: 100,
            busy: 0,
            trouble: 0,
            breaks: false,
            away: false,
            forgets: 0,
        };
        let mut persons = PERSONS.lock().unwrap();
        persons.push(person);
        Outlook(persons.len() - 1)
    }

    /// It answers nobody before this is done.
    pub fn is_slow<T>(&self, then: impl FnOnce() -> T) -> T {
        self.on(|_| then())
    }

    fn on<T>(&self, then: impl FnOnce(&mut Person) -> T) -> T {
        then(&mut PERSONS.lock().unwrap()[self.0])
    }

    pub fn user(&self) -> String {
        format!("user-{}", self.0)
    }

    /// What lets Lihua in for them.
    pub fn token(&self) -> String {
        self.on(|person| person.token(self.0, "again"))
    }

    /// They have changed their password: whoever is in has to sign in again.
    pub fn lock_out(&self) {
        self.on(|person| person.since = person.tick());
    }

    pub fn tokens_last(&self, seconds: u32) {
        self.on(|person| person.lasts = seconds);
    }

    pub fn may_send(&self, letters: u32) {
        self.on(|person| person.may_send = letters);
    }

    pub fn is_busy(&self, questions: u32) {
        self.on(|person| person.busy = questions);
    }

    pub fn has_trouble(&self, letters: u32) {
        self.on(|person| person.trouble = letters);
    }

    pub fn is_well(&self) -> bool {
        self.on(|person| person.trouble == 0)
    }

    /// The connection breaks before the next file is all there.
    pub fn breaks_off(&self) {
        self.on(|person| person.breaks = true);
    }

    pub fn is_away(&self) -> bool {
        self.on(|person| person.away)
    }

    pub fn is_back(&self) {
        self.on(|person| person.away = false);
    }

    /// It does not know any more what has changed until now.
    pub fn forget_changes(&self) {
        self.on(|person| person.forgets = person.tick());
    }

    /// Something comes from outside.
    pub fn receive(&self, raw: &str) {
        self.put("inbox", now(), raw);
    }

    /// Something is in a folder that has come at this time.
    pub fn put(&self, folder: &str, at: i64, raw: &str) {
        self.on(|person| {
            let folder = person.folder(folder).unwrap();
            person.add(folder, raw.as_bytes().to_vec(), at, false);
        });
    }

    /// What there is about something.
    pub fn about(&self, folder: &str, subject: &str) -> Vec<Message> {
        self.on(|person| {
            let folder = person.folder(folder).unwrap_or_default();
            let is_it = |message: &&Message| message.folder == folder && message.mail().subject == subject;
            person.messages.iter().filter(is_it).cloned().collect()
        })
    }

    pub fn count(&self, folder: &str) -> usize {
        self.on(|person| {
            let folder = person.folder(folder).unwrap();
            person.messages.iter().filter(|message| message.folder == folder).count()
        })
    }

    pub fn has(&self, folder: &str, subject: &str) -> bool {
        self.about(folder, subject).len() == 1
    }

    /// Does something to what is about this.
    fn change(&self, subject: &str, with: impl FnOnce(&mut Person, &str) -> Result<Vec<u8>, No>) {
        self.on(|person| {
            let is_it = |message: &&Message| message.folder != DELETED && message.mail().subject == subject;
            let id = person.messages.iter().find(is_it).unwrap().id.clone();
            with(person, &id).unwrap();
        });
    }

    pub fn mark(&self, subject: &str, how: Value) {
        self.change(subject, |person, id| person.ask("PATCH", &format!("/me/messages/{id}"), "", &how));
    }

    pub fn relocate(&self, subject: &str, to: &str) {
        self.change(subject, |person, id| {
            let to = json!({ "destinationId": person.folder(to).unwrap() });
            person.ask("POST", &format!("/me/messages/{id}/move"), "", &to)
        });
    }

    pub fn delete(&self, subject: &str) {
        self.change(subject, |person, id| person.ask("DELETE", &format!("/me/messages/{id}"), "", &Value::Null));
    }

    /// Goes on with a draft.
    pub fn edit(&self, subject: &str, words: &str, with: &str) {
        self.change(subject, |person, id| {
            let clock = person.tick();
            let message = person.message(id)?;
            let raw = String::from_utf8_lossy(&message.raw).replace(words, with);
            (message.raw, message.changed) = (raw.into_bytes(), clock);
            Ok(vec![])
        });
    }

    /// The folders of the user's own.
    pub fn folders(&self) -> Vec<String> {
        self.on(|person| {
            let own = person.folders.iter().filter(|folder| folder.known.is_empty());
            own.map(|folder| person.path(&folder.id)).collect()
        })
    }

    pub fn rename(&self, folder: &str, name: &str) {
        self.on(|person| {
            let id = person.folder(folder).unwrap();
            person.folders.iter_mut().find(|folder| folder.id == id).unwrap().name = name.into();
        });
    }
}

impl Message {
    fn mail(&self) -> mime::Incoming {
        mime::read(&self.raw, self.received, Held::Whole).unwrap()
    }

    pub fn text(&self) -> String {
        self.mail().text
    }

    pub fn files(&self) -> Vec<(String, usize)> {
        self.mail().files.into_iter().map(|file| (file.name, file.data.len())).collect()
    }

    pub fn header(&self) -> String {
        String::from_utf8_lossy(&self.raw).split("\r\n\r\n").next().unwrap().to_owned()
    }

    /// What it says about it to whoever asks for these fields.
    fn said(&self, wanted: &str) -> Value {
        let mail = self.mail();
        let person = |it: &lihua_core::Person| json!({ "emailAddress": { "name": it.name, "address": it.address } });
        let header = self.header().replace("\r\n ", " ").replace("\r\n\t", " ");
        let field = |line: &str| line.split_once(": ").map(|(name, value)| json!({ "name": name, "value": value }));
        let all = json!({
            "receivedDateTime": second(self.received),
            "lastModifiedDateTime": second(self.received + i64::from(self.changed)),
            "isRead": self.read,
            "isDraft": self.draft,
            "flag": { "flagStatus": if self.flagged { "flagged" } else { "notFlagged" } },
            "parentFolderId": self.folder,
            "internetMessageHeaders": header.lines().filter_map(field).collect::<Vec<_>>(),
            "internetMessageId": format!("<{}>", mail.rfc_id),
            "from": person(&mail.from),
            "toRecipients": mail.to.iter().map(person).collect::<Vec<_>>(),
            "ccRecipients": mail.cc.iter().map(person).collect::<Vec<_>>(),
            "subject": mail.subject,
        });
        let mut said = json!({ "id": self.id, "@odata.etag": format!("W/\"{}.{}\"", self.id, self.changed) });
        for name in wanted.split(',') {
            if let Some(value) = all.get(name) {
                said[name] = value.clone();
            }
        }
        if wanted.contains("internetMessageHeaders") {
            let size = self.raw.len().to_string();
            said["singleValueExtendedProperties"] = json!([{ "id": "Integer 0xe08", "value": size }]);
        }
        said
    }
}

/// It does not tell the part of a second, but goes by it.
fn second(at: i64) -> String {
    Timestamp::from_second(at / 1000).unwrap().to_string()
}

fn millis(at: &str) -> i64 {
    at.parse::<Timestamp>().unwrap().as_millisecond()
}

impl Person {
    fn tick(&mut self) -> u32 {
        self.clock += 1;
        self.clock
    }

    fn token(&mut self, number: usize, what: &str) -> String {
        format!("{what}.{number}.{}", self.tick())
    }

    /// The id of a folder, by its id, by Microsoft's name for it or by its path.
    fn folder(&self, name: &str) -> Option<String> {
        let is_it = |it: &&Folder| it.id == name || it.known == name && !name.is_empty() || self.path(&it.id) == name;
        self.folders.iter().find(is_it).map(|folder| folder.id.clone())
    }

    fn path(&self, id: &str) -> String {
        let folder = self.folders.iter().find(|folder| folder.id == id).unwrap();
        match &*folder.parent {
            "" | "F-msgfolderroot=" => folder.name.clone(),
            parent => format!("{}/{}", self.path(parent), folder.name),
        }
    }

    fn add(&mut self, folder: String, raw: Vec<u8>, received: i64, draft: bool) -> &mut Message {
        let came = self.tick();
        let (read, id) = (draft, format!("AAk-{came}_="));
        let (flagged, marked, changed, was_in) = (false, came, came, vec![]);
        self.messages.push(Message { id, folder, raw, received, read, flagged, draft, came, marked, changed, was_in });
        self.messages.last_mut().unwrap()
    }

    fn message(&mut self, id: &str) -> Result<&mut Message, No> {
        self.messages.iter_mut().find(|message| message.id == id).ok_or((404, "ErrorItemNotFound"))
    }

    /// A letter leaves: a copy is in Sent Items, and whoever it goes to gets one, with
    /// another date and without a word of who else has got it.
    fn send(&mut self, raw: &[u8], others: &mut Vec<(String, Vec<u8>)>) -> Result<(), No> {
        self.may_send = self.may_send.checked_sub(1).ok_or((429, "ErrorExceededMessageLimit"))?;
        let mail = mime::read(raw, now(), Held::Whole).unwrap();
        let text = String::from_utf8(raw.to_vec()).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let head = head.replace("\r\n ", " ");
        let date = (Timestamp::now() + jiff::SignedDuration::from_secs(2)).strftime("%a, %d %b %Y %H:%M:%S +0000");
        let head = head.lines().filter(|line| !line.starts_with("Bcc: ")).map(|line| match line.split_once(": ") {
            Some(("Date", _)) => format!("Date: {date}\r\n"),
            _ => format!("{line}\r\n"),
        });
        let copy = format!("{}\r\n{body}", head.collect::<String>());
        let to = mail.to.iter().chain(&mail.cc).chain(&mail.bcc);
        others.extend(to.map(|person| (person.address.clone(), copy.clone().into_bytes())));
        Ok(())
    }

    /// Answers one question about this mailbox.
    fn ask(&mut self, method: &str, path: &str, prefer: &str, body: &Value) -> Result<Vec<u8>, No> {
        let url = Url::parse("http://graph").unwrap().join(path).unwrap();
        let with: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let with = |name: &str| with.get(name).map_or("", |value| &**value);
        let segments: Vec<String> =
            url.path_segments().unwrap().map(|it| percent_decode_str(it).decode_utf8_lossy().into_owned()).collect();
        let segments: Vec<&str> = segments.iter().map(|it| &**it).collect();
        let named = |name: &str| body[name].as_str().unwrap_or_default().to_owned();
        let no_folder = (404, "ErrorFolderNotFound");
        if self.mailbox.is_none() && segments.len() > 1 {
            return Err((404, "MailboxNotEnabledForRESTAPI"));
        }
        let said = match (method, &segments[1..]) {
            ("GET", []) => json!({ "mail": self.email, "userPrincipalName": self.email }),
            ("GET", ["mailFolders", "delta"]) => {
                let folder = |folder: &Folder| {
                    let there = || self.messages.iter().filter(|message| message.folder == folder.id);
                    json!({ "id": folder.id, "displayName": folder.name, "parentFolderId": folder.parent, "isHidden": false,
                        "totalItemCount": there().count(), "unreadItemCount": there().filter(|it| !it.read).count() })
                };
                let changes = format!("{}/v1.0/me/mailFolders/delta?$token=1", *AT);
                json!({ "value": self.folders[1..].iter().map(folder).collect::<Vec<_>>(), "@odata.deltaLink": changes })
            }
            ("GET", ["mailFolders", folder]) => {
                let mailbox = self.mailbox.as_ref().unwrap().replace('@', "%40");
                let context = format!("{}/v1.0/$metadata#users('{mailbox}')/mailFolders/$entity", *AT);
                json!({ "id": self.folder(folder).ok_or(no_folder)?, "@odata.context": context })
            }
            ("POST", ["mailFolders", parent, "childFolders"]) => {
                let (parent, name) = (self.folder(parent).ok_or(no_folder)?, named("displayName"));
                if self.folders.iter().any(|folder| folder.parent == parent && folder.name == name) {
                    return Err((409, "ErrorFolderExists"));
                }
                let id = format!("F{}=", self.tick());
                self.folders.push(Folder { id: id.clone(), known: "", name, parent });
                json!({ "id": id })
            }
            ("POST" | "PATCH", ["mailFolders", id]) | ("POST", ["mailFolders", id, "move"]) => {
                let to = self.folder(&named("destinationId"));
                let folder = self.folders.iter_mut().find(|folder| folder.id == *id).ok_or(no_folder)?;
                match to {
                    Some(to) => folder.parent = to,
                    None => folder.name = named("displayName"),
                }
                json!({})
            }
            ("DELETE", ["mailFolders", id]) => {
                let inside: Vec<_> = self.folders.iter().filter(|folder| folder.parent == *id).cloned().collect();
                for folder in inside {
                    self.ask("DELETE", &format!("/me/mailFolders/{}", folder.id), "", &Value::Null)?;
                }
                self.folders.retain(|folder| folder.id != *id);
                self.messages.retain(|message| message.folder != *id);
                Value::Null
            }
            ("GET", ["mailFolders", folder, "messages", "delta"]) => {
                self.delta(&self.folder(folder).ok_or(no_folder)?, &with, prefer)?
            }
            ("GET", ["mailFolders", folder, "messages"]) => {
                let folder = self.folder(folder).ok_or(no_folder)?;
                let until = with("$filter").strip_prefix("receivedDateTime lt ").map_or(i64::MAX, millis);
                let mut there: Vec<_> = self.messages.iter().filter(|message| message.folder == folder).collect();
                there.retain(|message| message.received < until);
                there.sort_by_key(|message| std::cmp::Reverse(message.received));
                let (skip, top) = (with("$skip").parse().unwrap_or(0), with("$top").parse().unwrap());
                let page = there.iter().skip(skip).take(top).map(|message| message.said(with("$select")));
                let mut said = json!({ "value": page.collect::<Vec<_>>() });
                if there.len() > skip + top {
                    let path = path.split("&$skip=").next().unwrap();
                    said["@odata.nextLink"] = json!(format!("{}/v1.0{path}&$skip={}", *AT, skip + top));
                }
                said
            }
            ("GET", ["messages"]) => {
                // Lihua asks for what came between two seconds and has these words.
                let words = with("$search").trim_matches('"').replace("\\\"", "\"");
                let [since, until] = ["received>=", "received<"]
                    .map(|what| millis(words.split(what).nth(1).unwrap().split(' ').next().unwrap()));
                let has = |message: &&Message| {
                    let text = format!("{} {}", message.mail().subject, message.text()).to_lowercase();
                    let mut all = words.split('"').skip(1).step_by(2);
                    all.all(|words| text.contains(&words.trim_end_matches('*').to_lowercase()))
                };
                let is_in =
                    |message: &&Message| message.folder != DELETED && (since..until).contains(&message.received);
                let mut found: Vec<_> = self.messages.iter().filter(is_in).filter(has).collect();
                found.sort_by_key(|message| std::cmp::Reverse(message.received));
                let mut said: Vec<_> = found.iter().take(FOUND).map(|it| it.said(with("$select"))).collect();
                // Here it calls them by names that change, whatever it is asked to do.
                said.iter_mut().for_each(|it| it["id"] = json!(it["id"].as_str().unwrap().replacen("AAk", "AQM", 1)));
                json!({ "value": said })
            }
            ("POST", ["translateExchangeIds"]) => {
                assert_eq!([named("sourceIdType"), named("targetIdType")], ["restId", "restImmutableEntryId"]);
                let names: Vec<_> = body["inputIds"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                if names.is_empty() || !names.iter().all(|name| name.starts_with("AQM")) {
                    return Err((400, "InvalidArgument"));
                }
                let one = |name: &&str| json!({ "sourceId": name, "targetId": name.replacen("AQM", "AAk", 1) });
                json!({ "value": names.iter().map(one).collect::<Vec<_>>() })
            }
            ("GET", ["messages", id, "$value"]) => return Ok(self.message(id)?.raw.clone()),
            ("GET", ["messages", id]) => self.message(id)?.said(with("$select")),
            ("PATCH", ["messages", id]) => {
                let clock = self.tick();
                let message = self.message(id)?;
                if let Some(read) = body["isRead"].as_bool() {
                    (message.read, message.marked) = (read, clock);
                }
                if let Some(flag) = body["flag"]["flagStatus"].as_str() {
                    (message.flagged, message.changed) = (flag == "flagged", clock);
                }
                json!({})
            }
            ("POST", ["messages", id, "move"]) => {
                let to = self.folder(&named("destinationId")).ok_or(no_folder)?;
                self.shift(id, to)?;
                self.message(id)?.said("lastModifiedDateTime")
            }
            ("DELETE", ["messages", id]) => {
                if self.message(id)?.folder == DELETED {
                    return Err((403, "ErrorCannotDeleteObject"));
                }
                self.shift(id, DELETED.into())?;
                Value::Null
            }
            ("POST", ["messages", id, "attachments"]) => {
                let message = self.message(id)?.id.clone();
                let data = STANDARD.decode(named("contentBytes")).unwrap();
                self.files.push(File { about: body.clone(), message, data });
                self.attach(self.files.len() - 1);
                Value::Null
            }
            ("POST", ["messages", id, "attachments", "createUploadSession"]) => {
                if body["AttachmentItem"]["size"].as_u64().unwrap() < 3 << 20 {
                    return Err((400, "ErrorAttachmentSizeShouldNotBeLessThanMinimumSize"));
                }
                let message = self.message(id)?.id.clone();
                self.files.push(File { about: body["AttachmentItem"].clone(), message, data: vec![] });
                json!({ "uploadUrl": format!("{}/upload/{}/{}", *AT, self.email, self.files.len() - 1) })
            }
            _ => panic!("nobody has asked this before: {method} {path}"),
        };
        Ok(said.to_string().into_bytes())
    }

    fn shift(&mut self, id: &str, to: String) -> Result<(), No> {
        let clock = self.tick();
        let message = self.message(id)?;
        let from = std::mem::replace(&mut message.folder, to);
        message.was_in.push((from, clock));
        message.came = clock;
        Ok(())
    }

    /// What is in a folder, one part after the other, or what has changed there since.
    fn delta<'w>(&self, folder: &str, with: &impl Fn(&str) -> &'w str, prefer: &str) -> Result<Value, No> {
        let most = prefer.split("odata.maxpagesize=").nth(1).map_or(PAGE, |most| most.parse().unwrap()).min(PAGE);
        // The links say what was asked for the first time.
        let (since, begun, skip, wanted) = match with("$token") {
            "" => (0, self.clock, 0, with("$select").to_owned()),
            token => {
                let [since, begun, skip, wanted] = token.split('.').collect::<Vec<_>>()[..] else { panic!("{token}") };
                let [since, begun, skip] = [since, begun, skip].map(|number| number.parse::<u32>().unwrap());
                (since, if begun == 0 { self.clock } else { begun }, skip as usize, wanted.to_owned())
            }
        };
        if since > 0 && since < self.forgets {
            return Err((410, "SyncStateNotFound"));
        }
        let mut there: Vec<_> = self.messages.iter().collect();
        there.sort_by_key(|message| std::cmp::Reverse(message.received));
        let entries: Vec<Value> = there
            .into_iter()
            .filter_map(|message| {
                if message.folder != folder {
                    let left = message.was_in.iter().any(|(from, at)| from == folder && *at > since);
                    return (since > 0 && left)
                        .then(|| json!({ "id": message.id, "@removed": { "reason": "deleted" } }));
                }
                match () {
                    () if message.came > since || message.changed > since => Some(message.said(&wanted)),
                    () if message.marked > since => Some(json!({ "id": message.id, "isRead": message.read })),
                    () => None,
                }
            })
            .collect();
        let link = |token: String| json!(format!("{}/v1.0/me/mailFolders/{folder}/messages/delta?$token={token}", *AT));
        let mut said = json!({ "value": entries.iter().skip(skip).take(most).collect::<Vec<_>>() });
        if entries.len() > skip + most {
            said["@odata.nextLink"] = link(format!("{since}.{begun}.{}.{wanted}", skip + most));
        } else {
            said["@odata.deltaLink"] = link(format!("{begun}.0.0.{wanted}"));
        }
        Ok(said)
    }

    /// Puts a file that is all there into its letter.
    fn attach(&mut self, number: usize) {
        let File { about, message, data } = &self.files[number];
        let (about, message, data) = (about.clone(), message.clone(), data.clone());
        let clock = self.tick();
        let message = self.message(&message).unwrap();
        let raw = String::from_utf8(message.raw.clone()).unwrap();
        let boundary = raw.split("boundary=\"").nth(1).unwrap().split('"').next().unwrap();
        let (before, after) = raw.rsplit_once(&format!("--{boundary}--")).unwrap();
        let place = if about["isInline"] == true { "inline" } else { "attachment" };
        let id = about["contentId"].as_str().map_or(String::new(), |id| format!("Content-ID: <{id}>\r\n"));
        let (name, kind) = (about["name"].as_str().unwrap(), about["contentType"].as_str().unwrap());
        let file = format!(
            "--{boundary}\r\nContent-Type: {kind}; name=\"{name}\"\r\n{id}Content-Disposition: {place}; \
             filename=\"{name}\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
            STANDARD.encode(data)
        );
        (message.raw, message.changed) = (format!("{before}{file}--{boundary}--{after}").into_bytes(), clock);
    }
}

struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |value| &**value)
    }

    fn form(&self) -> HashMap<String, String> {
        let form = format!("http://form/?{}", String::from_utf8_lossy(&self.body));
        Url::parse(&form).unwrap().query_pairs().into_owned().collect()
    }
}

fn serve(mut stream: BufReader<TcpStream>) -> Option<()> {
    loop {
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            if stream.read_line(&mut head).ok()? == 0 {
                return None;
            }
        }
        let (first, rest) = head.split_once("\r\n")?;
        let headers = rest.lines().filter_map(|line| line.split_once(": "));
        let headers: HashMap<_, _> = headers.map(|(name, value)| (name.to_lowercase(), value.to_owned())).collect();
        let mut body = vec![0; headers.get("content-length").map_or(0, |length| length.parse().unwrap())];
        stream.read_exact(&mut body).ok()?;
        let [method, path] = [0, 1].map(|at| first.split(' ').nth(at).unwrap().to_owned());
        let (status, more, said) = answer(&Request { method, path, headers, body })?;
        let head = format!("HTTP/1.1 {status} So\r\n{more}Content-Length: {}\r\n\r\n", said.len());
        stream.get_mut().write_all(&[head.as_bytes(), &said].concat()).ok()?;
    }
}

/// What it says, if anybody gets to hear it.
fn answer(request: &Request) -> Option<(u16, String, Vec<u8>)> {
    if request.method != "GET" && request.method != "DELETE" && request.header("content-length").is_empty() {
        return Some((411, String::new(), b"<h2>Length Required</h2>".to_vec()));
    }
    let refused = |(status, code): No| {
        // It has nobody wait longer than a test can.
        let wait = if status == 429 { "Retry-After: 1\r\n" } else { "" };
        let said = json!({ "error": { "code": code, "message": format!("{code}, it says.") } });
        Some((status, wait.to_owned(), said.to_string().into_bytes()))
    };
    if let Some(with) = request.path.strip_prefix("/common/oauth2/v2.0/authorize") {
        return Some((302, format!("Location: {}\r\n", back(with)), vec![]));
    }
    if request.path == "/common/oauth2/v2.0/token" {
        return Some(match let_in(&request.form()) {
            Some(tokens) => (200, String::new(), tokens.to_string().into_bytes()),
            None => {
                let why = "AADSTS70000: The grant is not valid any more. Trace ID: 1 Correlation ID: 2";
                let said = json!({ "error": "invalid_grant", "error_description": why });
                (400, String::new(), said.to_string().into_bytes())
            }
        });
    }
    let mut persons = PERSONS.lock().unwrap();
    if let Some(file) = request.path.strip_prefix("/upload/") {
        assert_eq!(request.header("authorization"), "", "the address says who may");
        let (email, number) = file.split_once('/').unwrap();
        let person = persons.iter_mut().find(|person| person.email == email).unwrap();
        person.away |= std::mem::take(&mut person.breaks);
        if person.away {
            return None;
        }
        let (number, range) = (number.parse::<usize>().unwrap(), request.header("content-range"));
        let file = &mut person.files[number];
        assert_eq!(file.data.len().to_string(), range["bytes ".len()..].split('-').next().unwrap());
        file.data.extend(&request.body);
        let is_whole = file.about["size"] == file.data.len();
        assert!(is_whole || request.body.len().is_multiple_of(320 << 10), "it wants multiples of 320 KB");
        if is_whole {
            person.attach(number);
        }
        return Some((if is_whole { 201 } else { 200 }, String::new(), vec![]));
    }

    let token = request.header("authorization").strip_prefix("Bearer now.").unwrap_or_default();
    let numbers: Vec<usize> = token.split('.').filter_map(|number| number.parse().ok()).collect();
    let [number, given] = numbers[..] else { return refused((401, "InvalidAuthenticationToken")) };
    let person = &mut persons[number];
    if person.away {
        return None;
    }
    if (given as u32) < person.since {
        return refused((401, "InvalidAuthenticationToken"));
    }
    if person.busy > 0 {
        person.busy -= 1;
        return refused((429, "ApplicationThrottled"));
    }
    if person.trouble > 0 && request.path.ends_with("/$value") {
        person.trouble -= 1;
        return refused((500, "ErrorInternalServerError"));
    }
    let path = request.path.strip_prefix("/v1.0").unwrap();
    let is_mime = request.header("content-type") == "text/plain";
    let is_steady = request.header("prefer").contains("IdType=\"ImmutableId\"");
    assert!(is_steady || path.contains("$search="), "names change without it");
    if request.body.len() > LARGE {
        return refused((413, "ErrorMessageSizeExceeded"));
    }
    let raw = || STANDARD.decode(&request.body).unwrap();
    let (mut letters, body) = (vec![], serde_json::from_slice::<Value>(&request.body).unwrap_or_default());
    let said = match (path, path.strip_suffix("/send").and_then(|path| path.strip_prefix("/me/messages/"))) {
        ("/me/sendMail", _) => person.send(&raw(), &mut letters).map(|()| {
            person.add("F-sentitems=".into(), raw(), now(), false).read = true;
            vec![]
        }),
        (_, Some(id)) => person.message(id).map(|message| message.raw.clone()).and_then(|raw| {
            person.send(&raw, &mut letters)?;
            person.shift(id, "F-sentitems=".into())?;
            person.message(id)?.draft = false;
            Ok(vec![])
        }),
        (_, None) if is_mime => {
            let folder = person.folder(path.split('/').nth(3).unwrap()).unwrap();
            let put = person.add(folder, raw(), now(), true);
            Ok(put.said("lastModifiedDateTime").to_string().into_bytes())
        }
        ("/$batch", _) => {
            let one = |ask: &Value| {
                let [method, path] = ["method", "url"].map(|name| ask[name].as_str().unwrap());
                let prefer = ask["headers"]["Prefer"].as_str().unwrap();
                match person.ask(method, path, prefer, &ask["body"]) {
                    Ok(said) => {
                        let said: Value = serde_json::from_slice(&said).unwrap();
                        json!({ "id": ask["id"], "status": 200, "body": said })
                    }
                    Err((status, code)) => {
                        json!({ "id": ask["id"], "status": status, "body": { "error": { "code": code, "message": "" } } })
                    }
                }
            };
            let asks = body["requests"].as_array().unwrap();
            assert!(asks.len() <= 20, "it takes no more in one request");
            // They come in any order.
            Ok(json!({ "responses": asks.iter().rev().map(one).collect::<Vec<_>>() }).to_string().into_bytes())
        }
        _ => person.ask(&request.method, path, request.header("prefer"), &body),
    };
    for (address, raw) in letters {
        if let Some(person) = persons.iter_mut().find(|person| person.mailbox.as_deref() == Some(&*address)) {
            person.add("F-inbox=".into(), raw, now(), false);
        }
    }
    said.map_or_else(refused, |said| Some((200, String::new(), said)))
}

/// Where somebody goes who has signed in on its page.
fn back(with: &str) -> String {
    let page = Url::parse(&format!("http://page/{with}")).unwrap();
    let with: HashMap<String, String> = page.query_pairs().into_owned().collect();
    let mut persons = PERSONS.lock().unwrap();
    let number = persons.iter().position(|person| person.email == with["login_hint"]).unwrap();
    let code = format!("{}.{}", persons[number].token(number, "code"), with["code_challenge"]);
    let mut back = Url::parse(&with["redirect_uri"]).unwrap();
    // It goes by what is registered there: any port of their computer, and one link into the app.
    let known = [("http", Some("localhost")), ("lihua", Some("approved"))];
    assert!(known.contains(&(back.scheme(), back.host_str())), "it does not know {back}");
    assert_eq!(with["code_challenge_method"], "S256");
    back.query_pairs_mut().append_pair("code", &code).append_pair("state", &with["state"]);
    back.into()
}

fn let_in(form: &HashMap<String, String>) -> Option<Value> {
    let (what, with) = match &*form["grant_type"] {
        "refresh_token" => ("again", &form["refresh_token"]),
        _ => ("code", &form["code"]),
    };
    let mut parts = with.strip_prefix(what)?.split('.').skip(1);
    let [number, given] = [(); 2].map(|()| parts.next().and_then(|number| number.parse::<usize>().ok()));
    let (number, given) = (number?, given?);
    if what == "code" && parts.next()? != URL_SAFE_NO_PAD.encode(Sha256::digest(&form["code_verifier"])) {
        return None;
    }
    let mut persons = PERSONS.lock().unwrap();
    let person = &mut persons[number];
    if (given as u32) < person.since {
        return None;
    }
    let claims = json!({ "tid": person.tenant, "oid": format!("user-{number}"), "name": "Li Hua",
        "preferred_username": person.email });
    let [access, refresh] = ["now", "again"].map(|what| person.token(number, what));
    let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
    Some(json!({ "access_token": access, "refresh_token": refresh, "expires_in": person.lasts,
        "id_token": format!("e30.{claims}.e30") }))
}
