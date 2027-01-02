//! A server as devices and agents know it: over HTTP.

#[allow(dead_code, reason = "it can do more than is asked of it here")]
#[path = "../../lihua-sync/tests/support/outlook.rs"]
mod outlook;
mod running;
#[path = "../../lihua-sync/tests/support/mod.rs"]
mod support;

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use lihua_core::{
    DraftFile, DraftKind, Hosts, Level, Microsoft, Person, Server,
    notice::Told,
    store::{Answer, Change, Changed, Command, Order, Page, Write},
};
use lihua_server::axum::{Json, Router, extract::Path, http::HeaderMap, routing::post, serve};
use lihua_sync::{
    SignIn,
    protocol::{
        About, Added, AgentToken, Answers, Bell, Code, Enter, Entered, Join, Knock, Letters, NewAgent, Orders, Ringer,
        Tokens, Wanted, Who,
    },
};
use outlook::{Outlook, PEOPLE};
use reqwest::{Client, Method, StatusCode};
use running::{Device, Mailbox, Running};
use serde_json::{Value, json};
use support::{MEI, Manner, letter};
use tempfile::TempDir;
use tokio::{
    net::TcpListener,
    sync::mpsc,
    time::{sleep, timeout},
};

impl Running {
    /// Lets a device in with the password of a mailbox.
    async fn sign_in(&self, mailbox: &Mailbox, code: Option<&str>) -> Result<Device, (StatusCode, Value)> {
        let Entered { token, .. } =
            self.guest().try_ask(Method::POST, "/v1/sign-in", mailbox.enter("Phone", code)).await?;
        Ok(Device { at: self.at, token })
    }
}

impl Device {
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
        let Answers { answers, at } = self.post("/v1/commands", Orders { orders: vec![order], zone: None }).await;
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
    let kind = |refused: (StatusCode, Value)| refused.1["kind"].as_str().unwrap().to_owned();
    assert_eq!(kind(server.sign_in(&hua, None).await.err().unwrap()), "uninvited");
    assert_eq!(kind(server.sign_in(&hua, Some("aaaaa-aaaaa")).await.err().unwrap()), "wrongCode");
    assert_eq!(hua.smtp.logins(), 0);
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    hua.smtp.is(Manner::LetsNobodyIn);
    let (status, why) = server.sign_in(&hua, Some(&code)).await.err().unwrap();
    assert_eq!((status, &why["kind"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!("password")));
    assert!(why["detail"].as_str().unwrap().contains("wrong password"), "{why}");
    hua.smtp.is(Manner::Takes);
    let phone = server.sign_in(&hua, Some(&code)).await.unwrap();
    assert!(phone.accounts().await.into_values().eq(["hua@lihua.example"]));
    // The invitation was for one, and so is one that two come with at the same time.
    assert_eq!(kind(server.sign_in(&mei, Some(&code)).await.err().unwrap()), "wrongCode");
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    let (tom, amy) = (Mailbox::new("tom@pens.example"), Mailbox::new("amy@pens.example"));
    let (one, other) = tokio::join!(server.sign_in(&tom, Some(&code)), server.sign_in(&amy, Some(&code)));
    assert!(one.is_ok() != other.is_ok(), "one of them is let in");

    // The same mailbox is the same person, on whatever device and by whatever address of theirs.
    // Their letters still leave by the server they chose.
    let other = Server::Hosts(Hosts { smtp: mei.hosts().smtp, ..hua.hosts() });
    let alias = Enter { email: "letters@lihua.example".into(), server: Some(other), ..hua.enter("Phone", None) };
    let Entered { token, .. } = server.guest().post("/v1/sign-in", alias).await;
    let laptop = Device { token, ..phone.clone() };
    assert!(laptop.accounts().await.into_values().eq(["hua@lihua.example"]));
    let account = laptop.look(None).await.0.into_iter().rfind(|it| it.kind == "account").unwrap();
    assert_eq!(field(&account, "server"), &json!(hua.server()));
    // One that signs nobody in is as unknown here to whoever has no invitation.
    let desk = Mailbox::new("desk@lihua.example");
    laptop.post::<Added>("/v1/accounts", desk.sign_in()).await;
    let logins = desk.smtp.logins();
    assert_eq!(kind(server.sign_in(&desk, None).await.err().unwrap()), "uninvited");
    assert_eq!(desk.smtp.logins(), logins);
    let Code { code, .. } = laptop.post("/v1/codes", ()).await;
    let join = || Join { code: code.to_uppercase().replace('-', " "), device: "Tablet".into() };
    let Entered { token, .. } = server.guest().post("/v1/pair", join()).await;
    let tablet = Device { token, ..laptop.clone() };
    let again = server.guest().try_ask::<Entered>(Method::POST, "/v1/pair", join()).await;
    assert_eq!(kind(again.err().unwrap()), "wrongCode");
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

    // It all is there after the server was away. Once it is open to all, nobody needs an invitation.
    server.stop().await;
    let server = Running::start(dir.path(), usize::MAX).await;
    let tablet = Device { at: server.at, ..tablet };
    assert_eq!(
        BTreeSet::from_iter(tablet.accounts().await.into_values()),
        BTreeSet::from([hua.email, desk.email].map(String::from))
    );
    let phone = server.sign_in(&mei, None).await.unwrap();
    assert!(phone.accounts().await.into_values().eq(["mei@pens.example"]));
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn it_takes_in_only_so_many_and_only_so_fast() {
    let dir = TempDir::new().unwrap();
    let server = Running::start(dir.path(), 1).await;
    let (hua, mei) = (Mailbox::new("hua@lihua.example"), Mailbox::new("mei@pens.example"));
    let is_open = async || server.guest().get::<About>("/v1").await.open;
    assert!(is_open().await);
    server.sign_in(&hua, None).await.unwrap();
    // It is full. Whoever lives there still comes with another device, and somebody new with an invitation.
    assert!(!is_open().await);
    server.sign_in(&hua, None).await.unwrap();
    assert_eq!(server.sign_in(&mei, None).await.err().unwrap().1["kind"], "uninvited");
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    server.sign_in(&mei, Some(&code)).await.unwrap();

    // One who tries again and again has to wait, whatever they say about where they come from.
    let knock = async |hops: String| {
        let request = Client::new().post(format!("http://{}/v1/pair", server.at)).header("X-Forwarded-For", hops);
        let join = Join { code: "aaaaa-aaaaa".into(), device: "Phone".into() };
        request.json(&join).send().await.unwrap().status()
    };
    for n in 1..=50 {
        assert_eq!(knock(format!("2606:4700:4700::{n}")).await, StatusCode::FORBIDDEN);
    }
    assert_eq!(knock("1.1.1.1, 2606:4700:4700::51, 10.0.0.2".into()).await, StatusCode::TOO_MANY_REQUESTS);
    // The others need not.
    assert_eq!(knock("2606:4700:4700::51, 1.1.1.1".into()).await, StatusCode::FORBIDDEN);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn microsoft_says_whose_a_mailbox_is() {
    let dir = TempDir::new().unwrap();
    let server = Running::new(dir.path()).await;
    let [hua, mei] = ["hua@outlook.example", "mei@outlook.example"].map(Outlook::of);
    hua.receive(&letter("1@pens.example", MEI, "Friday", "Does Friday work?"));
    // Somebody comes, and says that they are `who`.
    let come = async |with: &Outlook, who: &Outlook, code: Option<&str>| {
        let microsoft = Microsoft { tenant: PEOPLE.into(), user: who.user() };
        let enter = Enter {
            email: "whoever@pens.example".into(),
            name: "Li Hua".into(),
            password: with.token(),
            server: Some(Server::Microsoft { microsoft }),
            code: code.map(str::to_owned),
            device: "Phone".into(),
            moving: None,
            who: Who::Anybody,
        };
        let entered = server.guest().try_ask::<Entered>(Method::POST, "/v1/sign-in", enter).await;
        entered.map(|it| Device { at: server.at, token: it.token }).map_err(|(_, why)| why["kind"].clone())
    };
    assert_eq!(come(&hua, &hua, None).await.err().unwrap(), "uninvited");
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    let phone = come(&hua, &hua, Some(&code)).await.unwrap();
    let is_friday = |it: &Changed| it.kind == "message" && field(it, "subject") == "Friday";
    let (there, after) = phone.look(None).await;
    if !there.iter().any(is_friday) {
        phone.wait_for(after, is_friday).await;
    }

    // They are known on another device, and nobody passes for them.
    let laptop = come(&hua, &hua, None).await.unwrap();
    let accounts = laptop.accounts().await;
    assert!(accounts == phone.accounts().await && accounts.into_values().eq(["hua@outlook.example"]));
    assert_eq!(come(&mei, &hua, None).await.err().unwrap(), "uninvited");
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

    // Mail that comes is told at once, and its words when they are asked for. The
    // server may have to fetch them first.
    hua.imap.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Does Friday work?"));
    let (message, after) = phone.wait_for(after, |it| it.kind == "message").await;
    assert_eq!(field(&message, "subject"), "Friday");
    let wanted = Wanted { ids: vec![message.id.clone(), "msg_nowhere".into()], whole: false, wait: 20 };
    let Letters { letters, later, coming, .. } = phone.post("/v1/letters", wanted).await;
    assert_eq!((letters.len(), &*letters[&message.id].text), (1, "Does Friday work?"));
    assert!(later.is_empty() && coming.is_empty(), "there are no others to be had");

    // An answer goes out once its file is there, and only once.
    let file = DraftFile { id: "fil_drawing".into(), name: "drawing.txt".into(), size: Some(7), picture: None };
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
        answer: None,
        signature: None,
        remind_at: None,
    };
    let write = || Command::Write { over: None, write: write.clone(), reason: None };
    let (answers, _) = phone.order("cmd_write", write()).await;
    assert_eq!(answers, [Answer::Needs(vec!["fil_drawing".into()])]);
    let put = async |id: &str, name: &str, from: u64, part: &'static str| {
        let answer = phone.send(Method::PUT, &format!("/v1/files/{id}?name={name}&from={from}&size=7"), part).await;
        (answer.status(), answer.text().await.unwrap())
    };
    let got = |bytes: u64| (StatusCode::OK, format!(r#"{{"bytes":{bytes}}}"#));
    assert_eq!(put("fil_drawing", "../../drawing.txt", 0, "A ho").await, got(4));
    assert_eq!(put("fil_drawing", "../../drawing.txt", 0, "A ho").await, got(4), "the answer was lost");
    assert_eq!(put("fil_drawing", "../../drawing.txt", 4, "use").await, got(7));
    assert_eq!(put("..%2Fkey", "key", 0, "A house").await.0, StatusCode::BAD_REQUEST);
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
    assert!(taken.len() == 1 && taken[0].contains("drawing.txt") && taken[0].contains("A house"), "{taken:?}");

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
async fn phones_are_called_when_there_is_something_to_tell() {
    // A push service, where one phone is not known any more.
    let (note, mut calls) = mpsc::unbounded_channel();
    let call = async move |Path(phone): Path<String>, headers: HeaderMap, body: String| {
        let status = if phone == "lost" { StatusCode::GONE } else { StatusCode::CREATED };
        note.send((phone, headers, body)).unwrap();
        status
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let service = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async { serve(listener, Router::new().route("/{phone}", post(call))).await });

    let dir = TempDir::new().unwrap();
    let server = Running::new(dir.path()).await;
    let hua = Mailbox::new("hua@lihua.example");
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    let phone = server.sign_in(&hua, Some(&code)).await.unwrap();
    let Ringer { key, hangs } = phone.get("/v1/bell").await;
    assert!(!hangs);
    let mut phones = vec![];
    for name in ["lost", "found"] {
        let phone = server.sign_in(&hua, None).await.unwrap();
        let bell = Bell::Web(format!("{service}/{name}"));
        phone.try_ask::<()>(Method::PUT, "/v1/bell", bell).await.unwrap();
        phones.push(phone);
    }

    // What was there before is no news.
    let gone_through = |it: &Changed| it.kind == "account" && field(it, "synced_at").is_i64();
    let (known, after) = phone.look(None).await;
    if !known.iter().any(gone_through) {
        phone.wait_for(after, gone_through).await;
    }
    let mut who = vec![];
    for (id, calls_of_it) in [("1@pens.example", 2), ("2@pens.example", 1), ("3@pens.example", 1)] {
        hua.imap.put(&["INBOX"], &letter(id, MEI, "Friday", "Does Friday work?"));
        for _ in 0..calls_of_it {
            let (phone, headers, body) = timeout(Duration::from_secs(30), calls.recv()).await.unwrap().unwrap();
            let signed = headers["authorization"].to_str().unwrap();
            assert!(signed.starts_with("vapid t=") && signed.ends_with(&format!(", k={key}")), "{signed}");
            assert_eq!((&headers["topic"], &*body), (&"mail".parse().unwrap(), ""), "it tells nobody on the way");
            who.push(phone);
        }
    }
    who[..2].sort();
    assert_eq!(who, ["found", "lost", "found", "found"]);
    // The one that did not ring is to get another.
    for (phone, rings) in phones.iter().zip([false, true]) {
        assert_eq!(phone.get::<Ringer>("/v1/bell").await.hangs, rings);
    }
    server.stop().await;

    // Phones take calls only from whom they got the key of.
    let server = Running::new(dir.path()).await;
    let phone = Device { at: server.at, ..phone };
    assert_eq!(phone.get::<Ringer>("/v1/bell").await.key, key);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_iphone_is_called_and_asks_what_there_is() {
    // The publisher's server, which hears from Apple that one of them is gone.
    let (note, mut knocks) = mpsc::unbounded_channel();
    let knock = async move |Json(knock): Json<Knock>| {
        let status = if knock.phone == "dead" { StatusCode::GONE } else { StatusCode::NO_CONTENT };
        note.send(knock).unwrap();
        status
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let publisher = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async { serve(listener, Router::new().route("/v1/knocks", post(knock))).await });

    let dir = TempDir::new().unwrap();
    let server = Running::with(dir.path(), 0, &publisher).await;
    let hua = Mailbox::new("hua@lihua.example");
    let Code { code, .. } = lihua_server::invite(dir.path()).unwrap();
    let phone = server.sign_in(&hua, Some(&code)).await.unwrap();
    // Strangers come straight in, and nobody is asked what they look like.
    let change = ["screener", "remoteImages"].map(|it| (it.to_owned(), json!(false))).into_iter().collect();
    phone.order("cmd_settings", Command::SetSettings { change }).await;
    let old = server.sign_in(&hua, None).await.unwrap();
    for (phone, name) in [(&phone, "80c7a1"), (&old, "dead")] {
        phone.try_ask::<()>(Method::PUT, "/v1/bell", Bell::Apple(name.into())).await.unwrap();
    }
    let gone_through = |it: &Changed| it.kind == "account" && field(it, "synced_at").is_i64();
    let (known, after) = phone.look(None).await;
    if !known.iter().any(gone_through) {
        phone.wait_for(after, gone_through).await;
    }

    hua.imap.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Does Friday work?"));
    let mut called = vec![];
    for _ in 0..2 {
        called.push(timeout(Duration::from_secs(30), knocks.recv()).await.unwrap().unwrap());
    }
    called.sort_by(|a, b| a.phone.cmp(&b.phone));
    let id = called[0].id.clone();
    assert_eq!(called, ["80c7a1", "dead"].map(|it| Knock { phone: it.into(), id: id.clone(), loud: true }));

    // It brings along how its app says things, and what it still shows.
    let mut phrases = json!({ "locale": "en-US", "buttons": { "reply": "Reply", "done": "Done" }, "answers": {} });
    for name in
        "mail stranger code due unanswered untitled asks moves cancels accepted tentative declined notSent unsure undone"
            .split(' ')
    {
        phrases[name] = json!(name);
    }
    let asks = async || {
        let asked = json!({ "id": id, "phrases": phrases, "lying": ["thr_nowhere"] });
        phone.post::<Told>("/v1/notices", asked).await
    };
    let told = asks().await;
    let notice = &told.notice;
    assert_eq!([&*notice.title, &notice.subject, &notice.text], ["Mei", "Friday", "Does Friday work?"]);
    assert_eq!(notice.buttons.iter().map(|it| &*it.label).collect::<Vec<_>>(), ["Reply", "Done"]);
    assert!(told.face.unwrap().starts_with("iVBOR") && told.when.is_none() && !notice.back);
    assert_eq!((told.over, told.unread), (vec!["thr_nowhere".into()], 1));
    // It was dealt with elsewhere, before the phone has asked.
    let done = Command::Act { change: Change::Done, threads: vec![(&*id).into()], reason: None };
    phone.order("cmd_done", done).await;
    let since = told.change;
    let told = asks().await;
    assert_eq!((told.over, told.unread), (vec!["thr_nowhere".into(), id.clone()], 0));
    assert!(told.change > since);

    let hangs = async |phone: &Device| phone.get::<Ringer>("/v1/bell").await.hangs;
    assert!(hangs(&phone).await && !hangs(&old).await);
    // This one is not the publisher's, so it calls nobody for others.
    let refused = server.guest().try_ask::<()>(Method::POST, "/v1/knocks", &called[0]).await;
    assert_eq!(refused.err().unwrap().0, StatusCode::BAD_REQUEST);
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
    let codex = NewAgent { name: " Codex ".into(), level: Level::Read };
    let AgentToken { id, token, .. } = phone.post("/v1/tokens", codex).await;
    let codex = Device { token, ..phone.clone() };
    // The user sees whether it has come yet.
    let come = async || {
        let Tokens { tokens } = phone.get("/v1/tokens").await;
        tokens.iter().any(|it| it.agent && it.id == id && it.used.is_some())
    };
    assert!(!come().await);
    let answer = codex.send(Method::POST, "/mcp", "").await;
    assert_eq!((answer.status(), &*answer.text().await.unwrap()), (StatusCode::OK, "codex"));
    assert!(come().await);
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
    let server = Running::start(dir.path(), usize::MAX).await;
    let [home, work, club] = ["hua@lihua.example", "hua@work.example", "hua@club.example"].map(Mailbox::new);
    let people = || std::fs::read_dir(dir.path().join("people")).unwrap().count();
    let come = async |mailbox: &Mailbox, who| {
        let enter = Enter { who, ..mailbox.enter("Laptop", None) };
        let entered = server.guest().try_ask::<Entered>(Method::POST, "/v1/sign-in", enter).await;
        entered.map(|Entered { token, .. }| Device { at: server.at, token }).map_err(|(_, why)| why["kind"].clone())
    };
    // Whoever has been here before is not made somebody new without a word.
    assert_eq!(come(&home, Who::Known).await.err(), Some(json!("stranger")));
    let phone = come(&home, Who::Anybody).await.unwrap();
    let Added { id: second, .. } = phone.post("/v1/accounts", work.sign_in()).await;
    let first = phone.accounts().await.into_keys().find(|id| *id != second).unwrap();
    assert_eq!(phone.accounts().await[&second], work.email);

    // Only the first mailbox signs them in, until they allow another one to.
    let signs_in = |account: &str, on: bool| {
        let change = [("signsIn".to_owned(), json!(on))].into_iter().collect();
        Command::UpdateAccount { id: account.into(), change }
    };
    assert_eq!(come(&work, Who::Anybody).await.err(), Some(json!("shut")));
    let (answers, _) = phone.order("cmd_none", signs_in(&first, false)).await;
    assert!(matches!(&answers[0], Answer::Refused(_)), "nobody would get in: {answers:?}");
    phone.order("cmd_both", signs_in(&second, true)).await;
    assert_eq!(come(&work, Who::Known).await.unwrap().accounts().await.len(), 2);
    phone.order("cmd_second", signs_in(&first, false)).await;
    assert_eq!(come(&home, Who::Anybody).await.err(), Some(json!("shut")));
    assert_eq!(people(), 1);

    // Mei has the first one too, and comes with it for herself. It is hers from then on.
    let mei = come(&home, Who::New).await.unwrap();
    assert!(mei.accounts().await.into_values().eq([home.email]));
    let (answers, _) = phone.order("cmd_first", signs_in(&first, true)).await;
    assert!(matches!(&answers[0], Answer::Refused(_)), "it signs her in: {answers:?}");
    assert_eq!(come(&home, Who::Anybody).await.unwrap().accounts().await.len(), 1);

    // The phone hangs up while the password is tried. What it asked for is done all the same.
    let (_, after) = phone.look(None).await;
    club.smtp.is(Manner::Dawdles);
    let tried = async {
        while club.imap.commands("LOGIN").is_empty() {
            sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::select! {
        _ = phone.post::<Added>("/v1/accounts", club.sign_in()) => panic!("the mail service has not answered yet"),
        () = tried => {}
    }
    club.smtp.is(Manner::Takes);
    let (third, _) = phone.wait_for(after, |it| it.kind == "account" && field(it, "email") == club.email).await;

    // The one that signs them in stays until they allow another one to. Whoever comes with it later is a stranger.
    let remove = Command::RemoveAccount { id: second.clone() };
    let (answers, _) = phone.order("cmd_last", remove.clone()).await;
    assert!(matches!(&answers[0], Answer::Refused(_)), "no other was allowed to: {answers:?}");
    phone.order("cmd_third", signs_in(&third.id, true)).await;
    phone.order("cmd_remove", remove).await;
    // To sign in to it again, where nobody has heard of that yet, does not bring it back.
    let again = SignIn { id: Some(second), ..work.sign_in() };
    let refused = phone.try_ask::<Added>(Method::POST, "/v1/accounts", again).await.err().unwrap();
    assert_eq!(refused.0, StatusCode::NOT_FOUND);
    assert_eq!(come(&work, Who::Known).await.err(), Some(json!("stranger")));
    let laptop = come(&club, Who::Anybody).await.unwrap();
    let told = laptop.look(None).await.0;
    let on = told.iter().filter(|it| field(it, "signs_in") == 1).filter_map(|it| field(it, "email").as_str());
    assert_eq!((on.collect(), laptop.accounts().await.len()), (BTreeSet::from([club.email]), 2));

    // Nothing would let Mei in any more if one that signs Hua in took the place of hers, or were her only one.
    let refused = async |new| mei.try_ask::<Added>(Method::POST, "/v1/accounts", new).await.err().unwrap().0;
    assert_eq!(refused(SignIn { email: home.email.into(), ..club.sign_in() }).await, StatusCode::BAD_REQUEST);
    let hers = mei.accounts().await.into_keys().next().unwrap();
    mei.order("cmd_only", Command::RemoveAccount { id: hers }).await;
    assert_eq!(refused(club.sign_in()).await, StatusCode::BAD_REQUEST);
    assert_eq!(mei.status(Method::DELETE, "/v1/person").await, StatusCode::NO_CONTENT);

    assert_eq!(people(), 1);
    assert_eq!(laptop.status(Method::DELETE, "/v1/person").await, StatusCode::NO_CONTENT);
    assert_eq!((people(), phone.status(Method::GET, "/v1/changes").await), (0, StatusCode::UNAUTHORIZED));
    server.stop().await;
}
