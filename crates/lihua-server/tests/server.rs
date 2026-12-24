//! A server as devices and agents know it: over HTTP.

#[path = "../../lihua-sync/tests/support/mod.rs"]
mod support;

use std::{collections::BTreeMap, net::SocketAddr, path::Path, time::Duration};

use lihua_core::{
    DraftFile, DraftKind, Person, Server,
    store::{Answer, Change, Changed, Command, Order, Page, Write},
};
use lihua_server::{
    Caller, House, Options,
    axum::{Extension, Router, routing::post},
};
use lihua_sync::{
    SignIn,
    protocol::{Answers, Code, Enter, Entered, Id, Join, Letters, NewAgent, Orders, Tokens, Wanted},
};
use reqwest::{Client, Method, StatusCode};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use support::{
    MEI, Manner, Post, letter, plain,
    services::{Imap, Service},
};
use tempfile::TempDir;
use tokio::{net::TcpListener, sync::oneshot, task::JoinHandle};

struct Running {
    at: SocketAddr,
    stop: oneshot::Sender<()>,
    ended: JoinHandle<std::io::Result<()>>,
}

impl Running {
    /// Starts a server that takes new people by invitation.
    async fn new(dir: &Path) -> Running {
        // The HTTP client wants it, though nothing here is encrypted.
        #[expect(deprecated, reason = "it is the one Lihua uses")]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let options = Options { dir: dir.into(), key: None, open: false, anywhere: true };
        let house = House::open(&options).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (at, (stop, stopped)) = (listener.local_addr().unwrap(), oneshot::channel());
        // In place of the tools: it says who has come.
        let agents = Router::new().route("/", post(async |Extension(caller): Extension<Caller>| caller.agent));
        let ended = tokio::spawn(lihua_server::serve(house, listener, agents, async { _ = stopped.await }));
        Running { at, stop, ended }
    }

    async fn stop(self) {
        self.stop.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(3), self.ended).await.expect("it stops soon").unwrap().unwrap();
    }

    fn guest(&self) -> Device {
        Device { at: self.at, token: String::new() }
    }

    /// Lets a device in with the password of a mailbox.
    async fn sign_in(&self, mailbox: &Mailbox, code: Option<&str>) -> Result<Device, (StatusCode, Value)> {
        let enter = Enter {
            email: mailbox.email.into(),
            name: "Li Hua".into(),
            password: "letters".into(),
            server: Some(mailbox.server()),
            code: code.map(str::to_owned),
            device: "Phone".into(),
        };
        let Entered { token } = self.guest().try_ask(Method::POST, "/v1/sign-in", enter).await?;
        Ok(Device { at: self.at, token })
    }
}

/// An account at a mail service.
struct Mailbox {
    email: &'static str,
    imap: Imap,
    smtp: Post,
}

impl Mailbox {
    fn new(email: &'static str) -> Mailbox {
        Mailbox { email, imap: Imap::new(Service::Gmail), smtp: Post::new(Manner::Takes) }
    }

    fn server(&self) -> Server {
        let (imap, smtp) = (plain(self.imap.at), plain(self.smtp.at));
        Server { username: self.email.into(), imap, smtp, keeps_sent: true }
    }
}

#[derive(Clone)]
struct Device {
    at: SocketAddr,
    token: String,
}

impl Device {
    async fn send(&self, method: Method, path: &str, body: impl Into<reqwest::Body>) -> reqwest::Response {
        let request = Client::new().request(method, format!("http://{}{path}", self.at));
        let request = request.bearer_auth(&self.token).header("Content-Type", "application/json");
        request.body(body).send().await.unwrap()
    }

    async fn try_ask<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: impl Serialize,
    ) -> Result<T, (StatusCode, Value)> {
        let answer = self.send(method, path, serde_json::to_vec(&body).unwrap()).await;
        let (status, text) = (answer.status(), answer.text().await.unwrap());
        let value = if text.is_empty() { json!(null) } else { serde_json::from_str(&text).expect(&text) };
        if status.is_success() { Ok(serde_json::from_value(value).unwrap()) } else { Err((status, value)) }
    }

    async fn post<T: DeserializeOwned>(&self, path: &str, body: impl Serialize) -> T {
        self.try_ask(Method::POST, path, body).await.unwrap()
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> T {
        self.try_ask(Method::GET, path, ()).await.unwrap()
    }

    async fn status(&self, method: Method, path: &str) -> StatusCode {
        self.send(method, path, "").await.status()
    }

    /// Reads all there is to tell, and gives where it goes on.
    async fn look(&self, after: Option<String>) -> (Vec<Changed>, String) {
        let (mut after, mut changes) = (after, vec![]);
        loop {
            let query = after.map(|after| format!("?after={after}")).unwrap_or_default();
            let page: Page = self.get(&format!("/v1/changes{query}")).await;
            changes.extend(page.changes);
            if !page.more {
                return (changes, page.next);
            }
            after = Some(page.next);
        }
    }

    /// Waits for a change that is `like` this, and gives where it goes on.
    async fn wait_for(&self, mut after: String, like: impl Fn(&Changed) -> bool) -> (Changed, String) {
        for _ in 0..30 {
            let page: Page = self.get(&format!("/v1/changes?after={after}&wait=1")).await;
            after = page.next;
            if let Some(changed) = page.changes.into_iter().find(&like) {
                return (changed, after);
            }
        }
        panic!("it does not come");
    }

    async fn order(&self, id: &str, command: Command) -> (Vec<Answer>, i64) {
        let order = Order { id: id.into(), agent: None, age: 0, command: json!(command) };
        let Answers { answers, at } = self.post("/v1/commands", Orders { orders: vec![order] }).await;
        (answers, at)
    }

    /// The addresses of the accounts there are, by their ids.
    async fn accounts(&self) -> BTreeMap<String, String> {
        let mut accounts = BTreeMap::new();
        for changed in self.look(None).await.0.into_iter().filter(|it| it.kind == "account") {
            accounts.insert(changed.id.clone(), field(&changed, "email").as_str().unwrap().to_owned());
        }
        accounts
    }
}

fn field<'a>(changed: &'a Changed, name: &str) -> &'a Value {
    changed.now.as_ref().map_or(&Value::Null, |now| &now[name])
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_has_the_password_is_let_in() {
    let dir = TempDir::new().unwrap();
    let server = Running::new(dir.path()).await;
    let (hua, mei) = (Mailbox::new("hua@lihua.example"), Mailbox::new("mei@pens.example"));

    // Nobody tries a password through here without an invitation.
    let (status, why) = server.sign_in(&hua, None).await.err().unwrap();
    assert_eq!((status, hua.smtp.logins()), (StatusCode::FORBIDDEN, 0), "{why}");
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    hua.smtp.is(Manner::LetsNobodyIn);
    let (status, why) = server.sign_in(&hua, Some(&code)).await.err().unwrap();
    assert_eq!((status, &why["kind"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!("password")));
    assert!(why["detail"].as_str().unwrap().contains("wrong password"), "{why}");
    hua.smtp.is(Manner::Takes);
    let phone = server.sign_in(&hua, Some(&code)).await.unwrap();
    assert!(phone.accounts().await.into_values().eq(["hua@lihua.example"]));
    // The invitation was for one.
    assert_eq!(server.sign_in(&mei, Some(&code)).await.err().unwrap().0, StatusCode::FORBIDDEN);

    // The same mailbox is the same person, on whatever device.
    let laptop = server.sign_in(&hua, None).await.unwrap();
    let Code { code, .. } = laptop.post("/v1/codes", ()).await;
    let join = || Join { code: code.to_uppercase().replace('-', " "), device: "Tablet".into() };
    let Entered { token } = server.guest().post("/v1/pair", join()).await;
    let tablet = Device { token, ..laptop.clone() };
    let again = server.guest().try_ask::<Entered>(Method::POST, "/v1/pair", join()).await;
    assert_eq!(again.err().unwrap().0, StatusCode::BAD_REQUEST);
    let Tokens { tokens } = tablet.get("/v1/tokens").await;
    assert_eq!(
        tokens.iter().map(|it| (&*it.name, it.this)).collect::<Vec<_>>(),
        [("Phone", false), ("Phone", false), ("Tablet", true)]
    );

    // One that is lost is let in no more.
    let lost = format!("/v1/tokens/{}", tokens[0].id);
    assert_eq!(tablet.status(Method::DELETE, &lost).await, StatusCode::NO_CONTENT);
    let answer = phone.send(Method::GET, "/v1/changes", "").await;
    assert_eq!(
        (answer.status(), &answer.headers()["www-authenticate"]),
        (StatusCode::UNAUTHORIZED, &"Bearer".parse().unwrap())
    );
    assert_eq!(server.guest().status(Method::GET, "/v1/changes").await, StatusCode::UNAUTHORIZED);

    // It all is there after the server was away.
    server.stop().await;
    let server = Running::new(dir.path()).await;
    let tablet = Device { at: server.at, ..tablet };
    assert!(tablet.accounts().await.into_values().eq(["hua@lihua.example"]));
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_hears_of_mail_and_answers_it() {
    let dir = TempDir::new().unwrap();
    let server = Running::new(dir.path()).await;
    let hua = Mailbox::new("hua@lihua.example");
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    let phone = server.sign_in(&hua, Some(&code)).await.unwrap();
    let account = phone.accounts().await.into_keys().next().unwrap();
    let (_, after) = phone.look(None).await;

    // Mail that comes is told at once, and its words when they are asked for.
    hua.imap.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Does Friday work?"));
    let (message, after) = phone.wait_for(after, |it| it.kind == "message").await;
    assert_eq!(field(&message, "subject"), "Friday");
    let wanted = Wanted { ids: vec![message.id.clone(), "msg_nowhere".into()], whole: false };
    let Letters { letters, later } = phone.post("/v1/letters", wanted).await;
    assert_eq!((letters.len(), &*letters[&message.id].text, later.len()), (1, "Does Friday work?", 0));

    // An answer goes out once its file is there, and only once.
    let file = DraftFile { id: "fil_drawing".into(), name: "drawing.txt".into(), size: 7 };
    let write = Write {
        account_id: account.clone(),
        from: hua.email.into(),
        kind: DraftKind::Reply,
        message_id: Some(message.id.clone()),
        to: vec![Person::new("Mei", "mei@pens.example")],
        cc: vec![],
        bcc: vec![],
        subject: "Re: Friday".into(),
        body: "It does.".into(),
        files: vec![file],
    };
    let write = || Command::Write { over: None, write: write.clone() };
    let (answers, _) = phone.order("cmd_write", write()).await;
    assert_eq!(answers, [Answer::Needs(vec!["fil_drawing".into()])]);
    let up = phone.send(Method::PUT, "/v1/files/fil_drawing?name=../../drawing.txt", "A house").await;
    assert_eq!(up.status(), StatusCode::NO_CONTENT);
    assert_eq!(phone.send(Method::PUT, "/v1/files/..%2Fkey?name=key", "").await.status(), StatusCode::BAD_REQUEST);
    let (answers, _) = phone.order("cmd_write", write()).await;
    let Answer::Done(draft) = &answers[0] else { panic!("{answers:?}") };
    let change = [("undoSendSeconds".to_owned(), json!(0))].into_iter().collect();
    phone.order("cmd_settings", Command::SetSettings { change }).await;
    let send = Command::Send { draft: draft["version"].as_str().unwrap().into(), at: Some(0), reason: None };
    phone.order("cmd_send", send.clone()).await;
    // The first answer was lost on the way, so the device asks again.
    let (answers, _) = phone.order("cmd_send", send).await;
    assert!(matches!(answers[0], Answer::Done(_)), "{answers:?}");
    let sent = |it: &Changed| it.kind == "draft" && field(it, "state") == "sent";
    let (_, after) = phone.wait_for(after, sent).await;
    let taken = hua.smtp.taken();
    assert!(taken.len() == 1 && taken[0].contains("drawing.txt"), "{taken:?}");

    // What one device does, the others hear.
    let laptop = server.sign_in(&hua, None).await.unwrap();
    let thread = field(&message, "thread_id").as_str().unwrap().to_owned();
    let done = Command::Act { change: Change::Done, threads: vec![(&*thread).into()], reason: None };
    let ((_, at), (told, after)) = tokio::join!(
        laptop.order("cmd_done", done),
        phone.wait_for(after, |it| it.kind == "thread" && field(it, "place") == "done")
    );
    assert_eq!(told.id, thread);
    let page: Page = phone.get(&format!("/v1/changes?after={after}")).await;
    assert!(page.at >= at);

    // How the servers are reached changes only with a password that was tried.
    let change = [("server".to_owned(), json!(Mailbox::new("mei@pens.example").server()))].into_iter().collect();
    let (answers, _) = phone.order("cmd_server", Command::UpdateAccount { id: account, change }).await;
    assert!(matches!(&answers[0], Answer::Refused(_)), "{answers:?}");

    // A device that knows of another feed starts over.
    let answer = phone.try_ask::<Page>(Method::GET, "/v1/changes?after=feed_old.7", ()).await;
    assert_eq!(answer.err().unwrap().0, StatusCode::GONE);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn files_come_from_the_mail_service_when_somebody_wants_them() {
    let dir = TempDir::new().unwrap();
    let server = Running::new(dir.path()).await;
    let hua = Mailbox::new("hua@lihua.example");
    let drawing = "A house\r\n".repeat(100);
    let parts = format!(
        "--part\r\nContent-Type: text/plain\r\n\r\nSee the file.\r\n--part\r\nContent-Type: text/csv; name=\"house.csv\"\r\nContent-Disposition: attachment; filename=\"house.csv\"\r\n\r\n{drawing}--part--"
    );
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    let phone = server.sign_in(&hua, Some(&code)).await.unwrap();
    let (_, after) = phone.look(None).await;
    let raw = letter("1@pens.example", MEI, "The house", &parts);
    let headers = "MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"part\"\r\nSubject:";
    hua.imap.put(&["INBOX"], &raw.replacen("Subject:", headers, 1));
    let (file, _) = phone.wait_for(after, |it| it.kind == "attachment").await;
    assert_eq!(field(&file, "name"), "house.csv");
    let got = phone.send(Method::GET, &format!("/v1/files/{}", file.id), "").await;
    assert_eq!((got.status(), got.text().await.unwrap().trim_end()), (StatusCode::OK, drawing.trim_end()));
    assert_eq!(phone.status(Method::GET, "/v1/files/att_nowhere").await, StatusCode::NOT_FOUND);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn agents_have_a_door_of_their_own() {
    let dir = TempDir::new().unwrap();
    let server = Running::new(dir.path()).await;
    let hua = Mailbox::new("hua@lihua.example");
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    let phone = server.sign_in(&hua, Some(&code)).await.unwrap();
    let Entered { token } = phone.post("/v1/tokens", NewAgent { name: " Codex ".into() }).await;
    let codex = Device { token, ..phone.clone() };
    let answer = codex.send(Method::POST, "/mcp", "").await;
    assert_eq!((answer.status(), &*answer.text().await.unwrap()), (StatusCode::OK, "codex"));
    // Neither gets in by the other's.
    assert_eq!(codex.status(Method::GET, "/v1/changes").await, StatusCode::UNAUTHORIZED);
    assert_eq!(phone.status(Method::POST, "/mcp").await, StatusCode::UNAUTHORIZED);

    // The user forgets it, wherever they are.
    phone.order("cmd_forget", Command::ForgetAgent { name: "codex".into() }).await;
    assert_eq!(codex.status(Method::POST, "/mcp").await, StatusCode::UNAUTHORIZED);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn accounts_and_people_come_and_go() {
    let dir = TempDir::new().unwrap();
    let server = Running::new(dir.path()).await;
    let (home, work) = (Mailbox::new("hua@lihua.example"), Mailbox::new("hua@work.example"));
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    let phone = server.sign_in(&home, Some(&code)).await.unwrap();
    let new = SignIn {
        id: None,
        email: work.email.into(),
        name: "Li Hua".into(),
        password: "letters".into(),
        server: work.server(),
    };
    let Id { id: second } = phone.post("/v1/accounts", new).await;
    let mut accounts = phone.accounts().await;
    assert_eq!((accounts.remove(&second).as_deref(), accounts.len()), (Some(work.email), 1));
    // It is not what they sign in with.
    assert_eq!(server.sign_in(&work, None).await.err().unwrap().0, StatusCode::FORBIDDEN);

    // Until the first one is gone. Whoever has that mailbox next is a stranger.
    let first = accounts.into_keys().next().unwrap();
    phone.order("cmd_remove", Command::RemoveAccount { id: first }).await;
    assert_eq!(server.sign_in(&home, None).await.err().unwrap().0, StatusCode::FORBIDDEN);
    let laptop = server.sign_in(&work, None).await.unwrap();
    assert!(laptop.accounts().await.into_values().eq([work.email]));

    let people = || std::fs::read_dir(dir.path().join("people")).unwrap().count();
    assert_eq!(people(), 1);
    assert_eq!(laptop.status(Method::DELETE, "/v1/person").await, StatusCode::NO_CONTENT);
    assert_eq!((people(), phone.status(Method::GET, "/v1/changes").await), (0, StatusCode::UNAUTHORIZED));
    server.stop().await;
}
