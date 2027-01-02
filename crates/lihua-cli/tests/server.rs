//! `lihua server run`, an agent that comes to it over HTTP, and computers that
//! are linked to it.

#[cfg(unix)]
#[path = "../../lihua-sync/tests/support/outlook.rs"]
#[allow(dead_code, reason = "only its page is of use here")]
mod outlook;
#[path = "../../lihua-sync/tests/support/mod.rs"]
mod support;

use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Child, Command, Stdio},
};

use lihua_core::Store;
use serde_json::{Value, json};
use support::{
    MEI, Manner, Post, aged, letter, plain,
    services::{Imap, Service},
};
use tempfile::TempDir;

/// Runs until the test is over, however it ends, and looks after the mail of
/// somebody who has come with their phone.
struct Server {
    program: Child,
    at: String,
    phone: String,
    dir: TempDir,
    service: (Imap, Post),
}

impl Server {
    fn start() -> Server {
        let dir = TempDir::new().unwrap();
        let run = ["server", "run", "--listen", "127.0.0.1:0", "--any-address"];
        let mut program = lihua(&dir).args(run).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let at = address(program.stderr.take().unwrap());
        let mut invitation = BufReader::new(program.stdout.take().unwrap()).lines().map(Result::unwrap);
        let code = invitation.find_map(|line| Some(line.split_once("  It is good once")?.0.to_owned())).unwrap();

        let (imap, smtp) = (Imap::new(Service::Gmail), Post::new(Manner::Takes));
        let page = "--part\r\nContent-Type: text/plain\r\n\r\nSee the file.\r\n--part\r\nContent-Type: application/pdf\r\n\
            Content-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename=\"plan.pdf\"\r\n\r\nJVBERv8=\r\n--part--";
        let headers = "MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"part\"\r\nSubject:";
        imap.put(&["INBOX"], &letter("1@pens.example", MEI, "The plan", page).replacen("Subject:", headers, 1));
        imap.put(&["INBOX"], &aged(40, &letter("2@pens.example", MEI, "Ink", "Vermilion, two bottles")));
        let email = "hua@lihua.example";
        let reach = json!({ "username": email, "imap": plain(imap.at), "smtp": plain(smtp.at), "keepsSent": true });
        let enter = json!({
            "email": email, "name": "Li Hua", "password": "letters", "server": reach, "code": code, "device": "Phone"
        });
        let mut server = Server { program, at, phone: String::new(), dir, service: (imap, smtp) };
        server.phone = server.told("/v1/sign-in", &enter)["token"].as_str().unwrap().to_owned();
        server
    }

    fn ask(&self, path: &str, token: &str, body: &Value) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.at).unwrap();
        let body = body.to_string();
        let length = body.len();
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: mail.lihua.example\r\nConnection: close\r\nAuthorization: Bearer {token}\r\n\
             Accept: application/json, text/event-stream\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, if body.is_empty() { Value::Null } else { serde_json::from_str(body).expect(&answer) })
    }

    /// What it answers the phone.
    fn told(&self, path: &str, body: &Value) -> Value {
        let (status, answer) = self.ask(path, &self.phone, body);
        assert_eq!(status, 200, "{answer}");
        answer
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

fn lihua(dir: &TempDir) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lihua"));
    command.env("LIHUA_DATA_DIR", dir.path());
    command
}

/// Where the server listens, by its log. The rest of the log goes along with the test's own output.
fn address(log: impl Read + Send + 'static) -> String {
    let mut lines = BufReader::new(log).lines().map(Result::unwrap);
    let at = lines.find_map(|line| line.split_once("http://").map(|(_, at)| at.to_owned())).unwrap();
    std::thread::spawn(move || lines.for_each(|line| eprintln!("{line}")));
    at
}

/// Asks again until there is something to see: the server may still be fetching it.
fn until_there(mut look: impl FnMut() -> String, what: &str) -> String {
    for _ in 0..100 {
        let seen = look();
        if seen.contains(what) {
            return seen;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("there is still no {what} in: {}", look());
}

/// Has the next command ask the server again, as it does when it comes a little later.
fn later(dir: &TempDir) {
    Store::open(dir.path()).unwrap().heard(Some(0), None).unwrap();
}

/// The first id of a kind in what a command says.
fn id<'a>(kind: &str, said: &'a str) -> &'a str {
    said.split_whitespace().find(|word| word.starts_with(kind)).unwrap_or_else(|| panic!("{said}"))
}

#[test]
fn an_agent_works_in_the_mail_of_a_server() {
    let mut server = Server::start();
    let token = server.told("/v1/tokens", &json!({ "name": "claude", "level": "send" }));
    let token = token["token"].as_str().unwrap();
    let mcp = |method: &str, params: Value| {
        let (status, answer) =
            server.ask("/mcp", token, &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }));
        assert_eq!(status, 200, "{answer}");
        answer["result"].clone()
    };
    let client = json!({ "name": "test", "version": "1" });
    let hello = mcp("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": client }));
    assert_eq!(hello["serverInfo"]["name"], "lihua");
    let call = |tool: &str, arguments: Value| {
        let result = mcp("tools/call", json!({ "name": tool, "arguments": arguments }));
        (result["isError"] == true, result["content"].clone())
    };
    let (_, content) = call("status", json!({}));
    assert!(content[0]["text"].as_str().unwrap().starts_with("You are the agent claude."), "{content}");
    let list = || call("search_mail", json!({ "query": "plan" })).1[0]["text"].as_str().unwrap().to_owned();
    let listed = until_there(list, "thr_");

    // It gets files, and not the ones of the server.
    let thread = id("thr_", &listed);
    let (_, shown) = call("read_thread", json!({ "id": thread }));
    let file = id("att_", shown[0]["text"].as_str().unwrap());
    let (_, content) = call("get_attachment", json!({ "id": file }));
    assert!(content[0]["text"].as_str().unwrap().starts_with("plan.pdf (application/pdf"), "{content}");
    assert_eq!(content[1]["resource"]["blob"], "JVBERv8=", "{content}");
    let key = server.dir.path().join("server/key");
    let (refused, why) = call("write_draft", json!({ "reply_to": thread, "body": "Here", "attach": [key] }));
    assert!(refused && why[0]["text"].as_str().unwrap().contains("cannot see your files"), "{why}");

    // What an old letter says is not here. The mail service finds it, and it can be read all the same.
    let (_, found) = call("search_mail", json!({ "query": "bottles" }));
    let found = found[0]["text"].as_str().unwrap();
    assert!(found.contains("What letters say is kept here since ") && found.contains("The mail service"), "{found}");
    let (_, shown) = call("read_thread", json!({ "id": id("thr_", found) }));
    assert!(shown[0]["text"].as_str().unwrap().contains("two bottles"), "{shown}");

    // The time it means is the time where the user is, by what their devices say.
    let travel = |id: &str, zone: &str| {
        let order = json!({ "id": id, "agent": null, "age": 0, "command": { "do": "setSettings", "change": {} } });
        server.told("/v1/commands", &json!({ "orders": [order], "zone": zone }));
    };
    travel("cmd_there", "Pacific/Kiritimati");
    let (_, moved) = call("file_threads", json!({ "ids": [thread], "to": "later", "until": "2040-01-04 9:00" }));
    travel("cmd_back", "UTC");
    let (_, listed) = call("list_mail", json!({ "place": "later" }));
    assert!(listed[0]["text"].as_str().unwrap().contains("later, until 2040-01-03 19:00"), "{moved}{listed}");

    // Without a token nobody gets that far.
    assert_eq!(server.ask("/mcp", &server.phone, &json!({})).0, 401);

    // More people can be asked in while it runs.
    let invited = lihua(&server.dir).args(["server", "invite", "--json"]).output().unwrap();
    let invited: Value = serde_json::from_slice(&invited.stdout).unwrap();
    assert_eq!(invited["code"].as_str().unwrap().len(), 11);

    if cfg!(unix) {
        let told = Command::new("kill").arg(server.program.id().to_string()).status().unwrap();
        assert!(told.success() && server.program.wait().unwrap().success(), "it stops when it is told to");
    }
}

#[test]
fn linked_computers_have_the_mail_of_their_server() {
    let server = Server::start();
    // What an agent there says, and what is said beside that or against it.
    let run = |dir: &TempDir, arguments: &[&str]| -> (String, String) {
        let output = lihua(dir).args(["--as", "claude"]).args(arguments).output().unwrap();
        (String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
    };
    let [laptop, desk] = [(); 2].map(|()| {
        let dir = TempDir::new().unwrap();
        let code = server.told("/v1/codes", &json!(null))["code"].as_str().unwrap().to_owned();
        let joined = run(&dir, &["join", &server.at, &code]).0;
        assert!(joined.starts_with("Your mail is here: hua@lihua.example\n"), "{joined}");
        dir
    });
    assert!(run(&laptop, &["status"]).0.contains(&format!("looked after by the server at http://{}", server.at)));
    let listed = until_there(|| run(&laptop, &["search", "plan", "--ids"]).0, "thr_");
    let thread = listed.trim();
    let (shown, _) = run(&laptop, &["show", thread]);
    assert!(shown.contains("See the file."), "{shown}");
    let (path, why) = run(&laptop, &["attachment", id("att_", &shown)]);
    assert_eq!(fs::read(path.trim()).expect(&why), b"%PDF\xff");

    // What is done at one is done at the other.
    assert!(run(&laptop, &["done", thread, "--reason", "it is read"]).0.starts_with("Done: "));
    let place = |dir| run(dir, &["search", "plan in:done", "--ids"]).0;
    assert_eq!(id("thr_", &until_there(|| place(&desk), "thr_")), thread);

    // Whoever waits for a letter is told when it is here.
    let said = laptop.path().join("said");
    let mut waits = lihua(&laptop);
    waits.args(["--as", "claude", "watch", "--once", "from:mei four"]).stdout(File::create(&said).unwrap());
    let mut waits = waits.spawn().unwrap();
    server.service.0.put(&["INBOX"], &letter("3@pens.example", MEI, "Tea", "At four?"));
    until_there(|| format!("{:?}", waits.try_wait()), "ExitStatus");
    let said = fs::read_to_string(said).unwrap();
    assert!(said.lines().count() == 1 && said.contains("Tea"), "{said}");

    // Whatever a command finds new is told, though every command looks first.
    let sync = || {
        later(&desk);
        run(&desk, &["sync"]).0
    };
    until_there(sync, "1 new.");

    // Without the server there is still something to read, and how old it is.
    drop(server);
    later(&laptop);
    let (shown, note) = run(&laptop, &["show", thread]);
    assert!(shown.contains("See the file.") && note.contains("The mail here is not up to date since"), "{note}");
    let (done, why) = run(&laptop, &["inbox", thread]);
    assert!(done.is_empty() && why.contains("does not answer"), "{done}{why}");
    assert!(run(&laptop, &["leave", "--anyway"]).1.contains("only the user can do this"));
}

/// Somebody at a terminal, with none of the signs of an agent around them.
#[cfg(unix)]
fn at_terminal(dir: &TempDir, arguments: &[&str]) -> rexpect::session::PtySession {
    let mut command = lihua(dir);
    let microsoft = std::env::var_os("LIHUA_MICROSOFT").map(|at| ("LIHUA_MICROSOFT", at));
    command.env_clear().envs(microsoft).env("LIHUA_DATA_DIR", dir.path()).env("TERM", "dumb").args(arguments);
    rexpect::session::spawn_command(command, Some(30_000)).unwrap()
}

#[cfg(unix)]
#[test]
fn the_user_signs_in_and_lets_others_in_at_a_terminal() {
    let server = Server::start();
    let [laptop, desk] = [(); 2].map(|()| TempDir::new().unwrap());
    let told = |dir: &TempDir, arguments: &[&str]| at_terminal(dir, arguments).exp_eof().unwrap();
    let asked = |signing: &mut rexpect::session::PtySession, password: &str| {
        signing.exp_string("The password for hua@lihua.example: ").unwrap();
        signing.send_line(password).unwrap();
    };
    let here = "Your mail is here: hua@lihua.example";

    let (at, (imap, smtp)) = (format!("http://{}", server.at), &server.service);
    let [from, to] = [imap.at, smtp.at].map(|at| at.to_string());
    let sign_in = ["sign-in", "hua@lihua.example", "--server", &at, "--imap", &from, "--smtp", &to, "--no-tls"];
    let mut signing = at_terminal(&laptop, &sign_in);
    smtp.is(Manner::LetsNobodyIn);
    asked(&mut signing, "wrong");
    signing.exp_string("refused the user name or password").unwrap();
    smtp.is(Manner::Takes);
    asked(&mut signing, "letters");
    assert!(signing.exp_eof().unwrap().contains(here));

    // Another computer comes, is taken out, and comes back.
    let link = told(&laptop, &["devices", "add"]);
    assert!(told(&desk, &["join", link.split_whitespace().next().unwrap()]).contains(here));
    let devices = told(&laptop, &["devices"]);
    let other = devices.lines().find(|line| line.contains("last used")).expect(&devices);
    told(&laptop, &["devices", "remove", id("tok_", other)]);
    later(&desk);
    let mut back = at_terminal(&desk, &["sign-in", "hua@lihua.example"]);
    asked(&mut back, "letters");
    assert!(back.exp_eof().unwrap().contains("This computer is linked."));

    // An agent gets as far as the user says, for as long as they like.
    let token = told(&laptop, &["agents", "token", "Claude", "--level", "read"]);
    let call = json!({ "name": "status", "arguments": {} });
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": call });
    let (_, answer) = server.ask("/mcp", id("lha_", &token), &call);
    let status = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(status.starts_with("You are the agent claude. You may list, search and read."), "{status}");
    assert!(told(&laptop, &["--as", "claude", "agents", "level", "claude", "send"]).contains("only the user"));
    told(&laptop, &["agents", "remove", "claude"]);
    assert_eq!(server.ask("/mcp", id("lha_", &token), &call).0, 401);
}

#[cfg(unix)]
#[test]
fn the_user_signs_in_at_microsoft_in_a_browser_elsewhere() {
    // The server has to find it too.
    let _hua = outlook::Outlook::of("hua@outlook.example");
    let (server, laptop) = (Server::start(), TempDir::new().unwrap());
    let at = format!("http://{}", server.at);
    let code = lihua_server::invite(&server.dir.path().join("server")).unwrap().code;
    let sign_in = ["sign-in", "desk@outlook.com", "--server", &at, "--invitation", &code, "--name", "Hua of the pens"];
    let mut signing = at_terminal(&laptop, &sign_in);
    let (_, page) = signing.exp_regex(r"http://127[^\r]+authorize[^\r]+").unwrap();
    // On the page they take another mailbox than they said.
    let back = outlook::way_back(&page.replace("desk%40outlook.com", "hua%40outlook.example"));
    signing.send_line(&back).unwrap();
    let said = signing.exp_eof().unwrap();
    assert!(said.contains("Your mail is here: hua@outlook.example"), "{said}");
    let status = at_terminal(&laptop, &["status", "--json"]).exp_eof().unwrap();
    assert!(status.contains(r#""name": "Hua of the pens""#), "{status}");
}
