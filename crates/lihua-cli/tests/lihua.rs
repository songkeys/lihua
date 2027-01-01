//! The command as people and agents run it, on the sample mailbox.

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Output, Stdio},
};

use lihua_core::{Held, Problem, ProblemKind, Role, Store, mime, store::Letter};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Home(TempDir);

impl Home {
    fn new() -> Home {
        Home(TempDir::new().unwrap())
    }

    /// The command, run by the agent "tester".
    fn lihua(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_lihua"));
        command.env("LIHUA_DATA_DIR", self.0.path()).env("LANG", "en_US.UTF-8").env_remove("LC_ALL");
        command.args(["--demo", "--as", "tester"]);
        command
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.lihua().args(arguments).output().unwrap()
    }

    fn text(&self, arguments: &[&str]) -> String {
        let output = self.run(arguments);
        assert!(output.status.success(), "{arguments:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    }

    fn json(&self, arguments: &[&str]) -> Value {
        serde_json::from_str(&self.text(&[arguments, &["--json"]].concat())).unwrap()
    }
}

#[test]
fn what_an_agent_files_is_logged_and_can_be_taken_back() {
    let home = Home::new();
    let ids = home.text(&["search", "from:parcel in:inbox", "--ids"]);
    let id = ids.lines().next().unwrap();

    assert!(home.text(&["done", id, "--reason", "it is here"]).starts_with("Done: "));
    assert_eq!(home.json(&["show", id])[0]["thread"]["place"], "done");
    let last = &home.json(&["log", "-n", "1"])[0];
    assert_eq!((&last["agent"], &last["reason"]), (&json!("tester"), &json!("it is here")));

    home.text(&["undo"]);
    assert_eq!(home.json(&["show", id])[0]["thread"]["place"], "inbox");
    assert_eq!(home.run(&["undo"]).status.code(), Some(1), "there is nothing left to take back");
}

#[test]
fn the_user_sees_what_an_agent_read() {
    let home = Home::new();
    home.text(&["list", "--folder", "Receipts"]);
    let id = home.text(&["search", "has:pdf", "from:mei", "--ids"]);
    let shown = home.json(&["show", id.trim()]);
    let (letter, file) = (&shown[0]["thread"]["subject"], &shown[0]["messages"][0]["attachments"][0]);
    home.text(&["attachment", file["id"].as_str().unwrap()]);
    assert_eq!(home.run(&["search", " "]).status.code(), Some(1), "that looks for nothing");

    let store = Store::open(home.0.path().join("sample")).unwrap();
    let log = store.agents_at_work(4).unwrap();
    let read: Vec<_> = log.iter().map(|entry| json!([entry.agent, entry.verb, entry.subject])).collect();
    let by = |verb: &str, what: &Value| json!(["tester", verb, what]);
    let first = [by("search", &json!("has:pdf from:mei")), by("list", &json!("Receipts"))];
    assert_eq!(read, [&[by("fetch", &file["name"]), by("open", letter)], &first[..]].concat());
    let changed = home.json(&["log"]);
    assert!(changed.as_array().unwrap().iter().all(|entry| entry["agent"] != "tester"), "that changes nothing");
}

#[test]
fn a_file_takes_the_place_of_no_other() {
    let home = Home::new();
    let id = home.text(&["search", "has:pdf", "from:mei", "--ids"]);
    let shown = home.json(&["show", id.trim()]);
    // The first one is a picture in the text.
    let file = shown[0]["messages"][0]["attachments"][1]["id"].as_str().unwrap();
    let folder = home.0.path().join("Signs");
    let saved = home.text(&["attachment", file, file, "--to", folder.to_str().unwrap()]);
    let names: Vec<_> = saved.lines().map(|path| Path::new(path).file_name().unwrap().to_str().unwrap()).collect();
    assert_eq!(names, ["Harbour signs, both options.pdf", "Harbour signs, both options 2.pdf"]);
    assert!(saved.lines().all(|path| Path::new(path).exists()));
}

#[test]
fn a_folder_is_known_by_its_name() {
    let home = Home::new();
    let ids = home.text(&["search", "from:cornerbakery", "--ids"]);
    let id = ids.trim();
    assert!(home.text(&["move", id, "--to", "receipts"]).starts_with("Moved to Receipts: "));
    assert!(home.text(&["list", "--folder", "RECEIPTS"]).contains("Corner Bakery"));
    let output = home.run(&["move", id, "--to", "Taxes"]);
    assert!(String::from_utf8(output.stderr).unwrap().contains("Pen pals, Receipts, Travel"));
    home.text(&["move", id, "--from", "Receipts"]);
    assert_eq!(home.json(&["show", id])[0]["thread"]["folders"], json!([]));
    home.text(&["move", id, "--to", "Taxes", "--new"]);
    assert_eq!(home.json(&["show", id])[0]["thread"]["folders"], json!(["Taxes"]));
}

#[test]
fn mail_nobody_has_read_yet_is_not_put_away() {
    let home = Home::new();
    let ids = home.text(&["search", "from:tom subject:beijing", "--ids"]);
    let (id, count) = ids.trim().split_once('.').unwrap();
    let seen = format!("{id}.{}", count.parse::<u32>().unwrap() - 1);
    let output = home.run(&["done", &seen]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stdout).unwrap().contains("read it again first"));
    // Nor is it answered.
    let output = home.run(&["reply", &seen, "--body", "Fine"]);
    assert!(String::from_utf8(output.stderr).unwrap().contains("read it again first"));
}

#[test]
fn everybody_at_a_domain_is_blocked_by_its_name() {
    let home = Home::new();
    let waiting = ["search", "from:parcelpost.example in:inbox", "--ids"];
    assert_eq!(home.text(&waiting).lines().count(), 2);
    let said = home.text(&["block", "@parcelpost.example"]);
    assert!(said.starts_with("Mail from everybody at parcelpost.example is spam from now on"), "{said}");
    assert_eq!(home.text(&waiting).lines().count(), 0);

    let said = home.text(&["undo"]);
    assert!(said.starts_with("Taken back: 5 changes"), "{said}");
    assert_eq!(home.text(&waiting).lines().count(), 2);
}

#[test]
fn an_agents_letter_leaves_after_a_minute() {
    let home = Home::new();
    let id = home.text(&["search", "from:leslie table manners", "--ids"]);
    let letter = ["--body", "Wait for the oldest to start.", "--bcc", "tom@whitfield.example", "--reason", "You asked"];
    let draft = home.json(&[&["reply", id.trim()], &letter[..]].concat());
    assert_eq!((&draft["state"], &draft["reason"]), (&json!("waiting"), &json!("You asked")));
    assert!(home.text(&["drafts"]).contains("bcc tom@whitfield.example"), "nobody is written to unnoticed");
    let drafts = home.json(&["drafts"]);
    assert_eq!(drafts.as_array().unwrap().len(), 1, "an agent sees its own drafts only");
    assert_eq!(drafts[0]["to"][0]["address"], "leslie@grant.example");

    let draft = drafts[0]["id"].as_str().unwrap();
    assert!(home.text(&["edit", draft, "--remind", "3d"]).contains("if nobody has answered"));
    let early = home.run(&["send", draft, "--at", "5d"]);
    assert!(String::from_utf8(early.stderr).unwrap().contains("the reminder would come before"));
    let sent = home.json(&["edit", draft, "--remind", "never", "--send"]);
    assert_eq!(sent["state"], "queued");
    assert!(sent["at"].as_i64().unwrap() > lihua_core::now() + 50_000);
    assert_eq!(home.json(&["drafts"])[0]["reason"], "You asked");
    assert!(home.text(&["unsend", draft]).contains("waits for the user"));
}

#[test]
fn an_answer_to_all_may_give_away_a_blind_copy() {
    let home = Home::new();
    let id = home.text(&["search", "from:leslie subject:tram", "--ids"]);
    let caution = "does not name the user";
    let alone = home.text(&["reply", id.trim(), "--body", "Gladly."]);
    assert!(alone.contains("to Leslie Grant") && !alone.contains(caution), "{alone}");
    let all = home.text(&["reply", id.trim(), "--all", "--body", "Gladly.", "--send"]);
    assert!(all.contains("leaves") && all.contains(caution), "{all}");
    let named = home.text(&["search", "from:leslie subject:reading group what next", "--ids"]);
    let all = home.text(&["reply", named.trim(), "--all", "--body", "Gladly."]);
    assert!(all.contains("Peter Novak") && !all.contains(caution), "{all}");
}

#[test]
fn an_agent_puts_a_picture_where_the_letter_shows_it() {
    let home = Home::new();
    let [harbour, plan] = ["the harbour.gif", "plan.gif"].map(|name| {
        let path = home.0.path().join(name);
        std::fs::write(&path, b"GIF89a\x40\x01\xf0\0\0\0\0").unwrap();
        path.to_string_lossy().into_owned()
    });
    let body = format!("The view:\n\n![the harbour](<{harbour}> \"At six\")\n\nAnd [the plan]({plan}).");
    let letter = ["compose", "--from", "personal", "--to", "mei@pens.example", "--body", &body];
    let refused = home.run(&[&letter[..], &["--attach", &plan]].concat());
    assert!(String::from_utf8(refused.stderr).unwrap().contains("attach it as well"));

    let draft = home.json(&[&letter[..], &["--attach", &plan, "--attach", &harbour]].concat());
    let (id, picture) = (draft["id"].as_str().unwrap(), draft["files"][1]["id"].as_str().unwrap());
    let shown = format!("The view:\n\n![the harbour]({picture}?width=320 \"At six\")\n\nAnd [the plan]({plan}).");
    assert_eq!(draft["body"], shown, "the plan is only linked to, and goes along beside the text");
    let edited = home.json(&["edit", id, "--body", "Without the view"]);
    assert_eq!(edited["files"].as_array().unwrap().len(), 1, "{edited}");
    assert_eq!(edited["files"][0]["name"], "plan.gif");
}

#[test]
fn an_agent_answers_an_invitation_for_the_user() {
    let home = Home::new();
    let listed = home.text(&["list", "--invitations"]);
    assert!(listed.contains("Reading group: Lu Xun") && listed.contains("every month, next Sun"), "{listed}");
    assert!(listed.contains("The user's answer: none yet"), "{listed}");
    let id = home.text(&["search", "is:invitation from:mei", "--ids"]);
    let shown = home.text(&["show", id.trim()]);
    assert!(shown.contains("Invitation: The pier, with the paper signs\nWhen: "), "{shown}");
    // Another one may have come since that nobody has seen, with another time.
    let seen = id.trim().replace(".1", ".0");
    let output = home.run(&["answer", &seen, "yes"]);
    assert!(String::from_utf8(output.stderr).unwrap().contains("read it again first"));

    let sent = home.json(&["answer", id.trim(), "maybe", "--body", "Only if it stays dry."]);
    assert_eq!(sent["state"], "queued");
    let draft = &home.json(&["drafts"])[0];
    assert_eq!((&draft["answer"], &draft["body"]), (&json!("tentative"), &json!("Only if it stays dry.")));
    assert_eq!(draft["subject"], "Maybe: The pier, with the paper signs");
    let about_no_meeting = home.text(&["search", "from:cornerbakery", "--ids"]);
    let output = home.run(&["answer", about_no_meeting.trim(), "yes"]);
    assert!(String::from_utf8(output.stderr).unwrap().contains("about no meeting"));
}

#[test]
fn a_letter_that_waits_for_a_connection_says_so() {
    let home = Home::new();
    let id = home.text(&["search", "from:leslie table manners", "--ids"]);
    let draft = home.json(&["reply", id.trim(), "--body", "Yes", "--send"])["id"].as_str().unwrap().to_owned();
    // Its minute is over while the user is on a train.
    let mut store = Store::open(home.0.path().join("sample")).unwrap();
    let text = "cannot find mail.lihua.example".to_owned();
    let offline = Problem { kind: ProblemKind::Unknown, host: Some("mail.lihua.example".into()), said: None, text };
    store.draft_waits(&draft, &offline).unwrap();

    let told = home.text(&["drafts"]);
    assert!(told.contains("waits for a connection") && told.contains("cannot find mail.lihua.example"), "{told}");
    let error = &home.json(&["status"])["drafts"][0]["error"];
    let shape = json!({ "kind": "unknown", "host": "mail.lihua.example", "said": null, "text": offline.text });
    assert_eq!(error, &shape);
}

#[test]
fn a_search_says_how_far_back_it_goes() {
    let home = Home::new();
    assert!(!home.text(&["search", "from:parcel"]).contains("still being fetched"));
    let mut store = Store::open(home.0.path().join("sample")).unwrap();
    let account = store.accounts().unwrap().remove(0).id;
    // So far only its header is here.
    let noon = 1_577_880_000_000;
    let header = b"From: Ann <ann@old.example>\r\nMessage-ID: <1@old.example>\r\nSubject: Nibs\r\n";
    let mail = mime::read(header, noon, Held::Nothing).unwrap();
    store.list(&account, &[Letter { old: true, ..Letter::new(Role::Archive, &mail) }]).unwrap();
    let found = home.text(&["search", "nibs"]);
    let note = "Mail in Personal from before 2020-01-01 is still being fetched.";
    assert!(found.contains("Ann") && found.trim_end().ends_with(note), "{found}");
    assert!(home.text(&["status"]).contains("Mail from before 2020-01-01 is still being fetched."));
    assert!(home.json(&["status"])["accounts"].as_array().unwrap().iter().any(|account| account["reaches"] == noon));
}

#[test]
fn an_agent_without_a_shell_uses_the_same_commands() {
    let home = Home::new();
    let mut server = home.lihua().arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(server.stdout.take().unwrap()).lines();
    let mut stdin = server.stdin.take().unwrap();
    let mut ask = |id: u32, method: &str, params: Value| -> Value {
        writeln!(stdin, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).unwrap();
        serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap()
    };
    let client = json!({ "name": "test", "version": "1" });
    ask(1, "initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": client }));
    let listed = ask(2, "tools/call", json!({ "name": "search_mail", "arguments": { "query": "from:parcel" } }));
    let text = listed["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("Parcel Post") && !text.contains('\x1b'));
    let refused = ask(3, "tools/call", json!({ "name": "read_thread", "arguments": { "id": "thr_nowhere" } }));
    assert_eq!(refused["result"]["isError"], true);
    drop(stdin);
    assert!(server.wait().unwrap().success());
}
