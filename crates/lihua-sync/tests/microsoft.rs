//! Mail at Microsoft, against something that behaves like it.

#[path = "support/outlook.rs"]
mod outlook;
mod support;

use std::{io::Read as _, net::TcpStream, thread, time::Duration};

use lihua_core::{
    DraftFile, DraftState, Event, Place, ProblemKind, Server,
    store::{Actor, Change, Search},
};
use lihua_sync::{Machine, MicrosoftPage, SignIn, check, flush, search, sign_in};
use outlook::{Outlook, PEOPLE};
use serde_json::json;
use support::{Desk, MEI, aged, letter, post, reply, send};

const DAY: i64 = 24 * 3_600_000;

/// How somebody signs in with this token.
fn with(token: String) -> SignIn {
    let server = json!({ "microsoft": { "tenant": "", "user": "" } });
    SignIn {
        id: None,
        email: "whoever@pens.example".into(),
        name: "Li Hua".into(),
        password: token,
        server: serde_json::from_value(server).unwrap(),
    }
}

/// Asks for something as a browser does. Gives all of the answer.
fn browse(address: &str) -> String {
    let (host, path) = address.strip_prefix("http://").unwrap().split_once('/').unwrap();
    let mut stream = TcpStream::connect(host).unwrap();
    std::io::Write::write_all(&mut stream, format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).unwrap();
    let mut answer = vec![0; 64 << 10];
    let length = stream.read(&mut answer).unwrap();
    String::from_utf8(answer[..length].to_vec()).unwrap()
}

/// Signs in on the page. Gives the address that Microsoft sends the browser to then.
fn way_back(page: &MicrosoftPage) -> String {
    let answer = browse(&page.address);
    answer.split("Location: ").nth(1).unwrap().split("\r\n").next().unwrap().to_owned()
}

#[test]
fn somebody_signs_in_in_their_browser() {
    let hua = Outlook::of("browser@outlook.example");
    let page = MicrosoftPage::of("browser@outlook.example", None).unwrap();
    let signed_in = thread::scope(|scope| {
        let waiting = scope.spawn(|| page.wait());
        let back = way_back(&page);
        // Whoever else on this computer finds the door does not have the word.
        let forged = format!("{}?code=theirs&state=guessed", back.split('?').next().unwrap());
        assert!(browse(&forged).starts_with("HTTP/1.1 404"));
        assert!(browse(&back).contains("Lihua"), "it says that they are done there");
        waiting.join().unwrap().unwrap().unwrap()
    });
    assert_eq!((&*signed_in.email, &*signed_in.name), ("browser@outlook.example", "Li Hua"));
    let Server::Microsoft { microsoft } = check(signed_in, &Machine::Own).unwrap().server else { unreachable!() };
    assert_eq!((microsoft.tenant, microsoft.user), (PEOPLE.into(), hua.user()));

    let ends_with_nobody = |how: &dyn Fn(&MicrosoftPage)| {
        let page = MicrosoftPage::of("browser@outlook.example", None).unwrap();
        thread::scope(|scope| {
            let waiting = scope.spawn(|| page.wait());
            how(&page);
            waiting.join().unwrap().unwrap().is_none()
        })
    };
    assert!(ends_with_nobody(&MicrosoftPage::leave));
    // They are back, but it is still being asked who they are.
    assert!(ends_with_nobody(&|page| {
        let back = way_back(page);
        hua.is_slow(|| {
            browse(&back);
            page.leave();
        });
    }));
    // They press Cancel there.
    let no = |page: &MicrosoftPage| drop(browse(&way_back(page).replace("code=", "error=access_denied&not=")));
    assert!(ends_with_nobody(&no));
}

#[test]
fn on_a_phone_they_come_back_by_a_link_into_the_app() {
    let hua = Outlook::of("phone@outlook.example");
    let page = MicrosoftPage::of("phone@outlook.example", Some("lihua://approved".into())).unwrap();
    let back = way_back(&page);
    assert!(back.starts_with("lihua://approved?"));
    // Any app and any page can open such a link.
    assert!(page.came("lihua://approved?code=theirs&state=guessed").unwrap().is_none());
    assert!(page.came(&back.replace("code=", "error=access_denied&not=")).unwrap().is_none());
    let signed_in = page.came(&back).unwrap().unwrap();
    let Server::Microsoft { microsoft } = signed_in.server else { unreachable!() };
    assert_eq!((&*signed_in.email, microsoft.user), ("phone@outlook.example", hua.user()));
}

#[test]
fn only_whoever_has_a_mailbox_there_gets_in() {
    let problem =
        |outlook: &Outlook| check(with(outlook.token()), &Machine::Own).map(|it| it.email).map_err(|it| it.kind);
    assert_eq!(problem(&Outlook::of("one@outlook.example")).unwrap(), "one@outlook.example");
    // Whoever signs in with an address from elsewhere has one that gets no mail.
    let hidden = Outlook::with("two@pens.example", Some("outlook_0123456789ABCDEF@outlook.com"), PEOPLE);
    assert_eq!(problem(&hidden), Err(ProblemKind::NoMailbox));
    assert_eq!(problem(&Outlook::with("three@company.example", None, "company")), Err(ProblemKind::NoMailbox));
    assert_eq!(
        problem(&Outlook::with("four@company.example", Some("four"), "company")).unwrap(),
        "four@company.example"
    );
    let refused = check(with("nonsense".into()), &Machine::Own).err().unwrap();
    assert_eq!(
        (refused.kind, &*refused.said.unwrap()),
        (ProblemKind::Expired, "AADSTS70000: The grant is not valid any more.")
    );
}

#[test]
fn a_mailbox_stays_with_whoever_it_is_of() {
    let mut desk = Desk::at_microsoft("whose");
    let (id, somebody) = (Some(desk.account.id.clone()), Outlook::of("somebody@outlook.example"));
    let taken = sign_in(&mut desk.store, &desk.machine, SignIn { id: id.clone(), ..with(somebody.token()) });
    assert_eq!(taken.unwrap_err().kind, ProblemKind::SomebodyElse);
    assert_eq!(sign_in(&mut desk.store, &desk.machine, SignIn { id, ..with(desk.other.token()) }), Ok(desk.account.id));
}

#[test]
fn both_sides_have_the_same_mail() {
    let mut desk = Desk::at_microsoft("same");
    desk.other.receive(&letter("a", MEI, "Lunch", "On Friday?"));
    desk.other.put("sentitems", lihua_core::now() - DAY, &letter("b", "hua@lihua.example", "Before", "I wrote it."));
    desk.start_and_sync();
    assert_eq!((desk.about("Lunch"), desk.told()), (Some((Place::Inbox, true, 1)), 0));
    assert_eq!(desk.about("Before"), Some((Place::Done, false, 1)));

    // What the user does here is done there.
    desk.act(Change::Read, "Lunch");
    desk.act(Change::Pin, "Lunch");
    desk.until_told();
    let there = |desk: &Desk<Outlook>, folder: &str| {
        desk.other.about(folder, "Lunch").pop().map(|message| (message.read, message.flagged))
    };
    assert_eq!(there(&desk, "inbox"), Some((true, true)));
    let undo = desk.act(Change::Done, "Lunch");
    desk.until_told();
    assert_eq!((there(&desk, "archive"), there(&desk, "inbox")), (Some((true, true)), None));
    desk.undo(&undo);
    desk.act(Change::Unpin, "Lunch");
    desk.until_told();
    assert_eq!(there(&desk, "inbox"), Some((true, false)));

    // And the other way round.
    desk.other.mark("Lunch", json!({ "isRead": false, "flag": { "flagStatus": "flagged" } }));
    desk.refresh();
    desk.until("it is unread and pinned", |desk| desk.thread("Lunch").is_some_and(|it| it.unread && it.pinned));
    desk.other.relocate("Lunch", "deleteditems");
    desk.refresh();
    desk.until("it is in the trash", |desk| desk.about("Lunch") == Some((Place::Trash, true, 1)));
    desk.other.delete("Lunch");
    desk.other.receive(&reply("c", "b", MEI, "Re: Before", "And I answer."));
    desk.refresh();
    desk.until("the user is told", |desk| desk.told() == 1);
    desk.until("it is gone", |desk| desk.about("Lunch").is_none());
    assert_eq!(desk.about("Before"), Some((Place::Inbox, true, 2)));
}

#[test]
fn what_the_user_deletes_for_good_leaves_the_folder() {
    let mut desk = Desk::at_microsoft("emptied");
    let thrown = ["One", "Two", "Three"];
    for (i, subject) in thrown.iter().enumerate() {
        desk.other.put("deleteditems", lihua_core::now() - DAY, &letter(&format!("t{i}"), MEI, subject, "Hi"));
    }
    desk.other.put("junkemail", lihua_core::now() - DAY, &letter("s", MEI, "Sale", "Buy"));
    desk.other.receive(&letter("a", MEI, "Lunch", "On Friday?"));
    desk.start_and_sync();
    // Somebody was faster with one of them.
    desk.other.delete("Two");
    desk.act(Change::Trash, "Lunch");
    desk.empty(Place::Trash);
    assert_eq!(desk.threads().iter().map(|thread| &*thread.subject).collect::<Vec<_>>(), ["Sale"]);
    desk.until_told();
    assert_eq!(["One", "Two", "Three", "Lunch"].map(|it| desk.other.has("deleteditems", it)), [false; 4]);
    assert!(desk.other.has("junkemail", "Sale"));
    desk.empty(Place::Spam);
    desk.until_told();
    desk.look_again();
    assert_eq!((desk.other.has("junkemail", "Sale"), desk.threads().len(), desk.account().error), (false, 0, None));
}

#[test]
fn what_is_too_old_to_be_listed_is_deleted_with_the_rest() {
    let mut desk = Desk::at_microsoft("emptied-old");
    let now = lihua_core::now();
    for i in 0..600_i64 {
        let raw = letter(&format!("t{i}"), MEI, &format!("Thrown away {i}"), "Hi");
        desk.other.put("deleteditems", now - i * DAY / 10, &raw);
    }
    // It was there before any of them, and nobody had thrown it away until now.
    desk.other.put("inbox", now - 90 * DAY, &letter("a", MEI, "Lunch", "On Friday?"));
    desk.start_and_sync();
    desk.act(Change::Trash, "Lunch");
    desk.until_told();
    let listed = desk.threads().len();
    assert!(listed < 601 && desk.account().older_trash > 0);

    desk.empty(Place::Trash);
    assert_eq!((desk.threads().len(), desk.account().older_trash), (0, 0));
    desk.until("nothing is left of it", |desk| desk.other.count("deleteditems") == 0);
    desk.look_again();
    assert_eq!((desk.threads().len(), desk.account().older_trash, desk.trouble()), (0, 0, None));
}

#[test]
fn folders_are_the_same_too() {
    let mut desk = Desk::at_microsoft("folders");
    desk.other.receive(&letter("a", MEI, "Plan", "All of it."));
    desk.start_and_sync();
    desk.act(Change::File { folder: "Work/2026".into(), new: true }, "Plan");
    desk.until_told();
    assert!(desk.other.has("Work/2026", "Plan"));

    desk.rename("Work/2026", "Work/Next year");
    desk.until_told();
    desk.other.rename("Work", "Office");
    desk.refresh();
    desk.until("it is called the same here", |desk| desk.account().folders == ["Office", "Office/Next year"]);
    assert_eq!(desk.other.folders(), desk.account().folders);

    // Microsoft would delete whatever is in it.
    desk.delete("Office");
    let refused =
        |event: &Event| matches!(event, Event::FolderRefused { error, .. } if error.kind == ProblemKind::HasOthers);
    desk.until("it is not deleted", |desk| desk.events().iter().any(refused));
    desk.delete("Office/Next year");
    desk.until("its letter leaves", |desk| desk.other.has("archive", "Plan"));
    // Another connection looks whether all have.
    desk.look_again();
    desk.until_told();
    assert_eq!((desk.other.folders(), desk.other.has("archive", "Plan")), (vec!["Office".to_owned()], true));
    assert_eq!(desk.about("Plan").unwrap().0, Place::Done);
}

/// A file of the user's, to go with a letter.
fn file(desk: &mut Desk<Outlook>, name: &str, size: usize) -> DraftFile {
    let path = desk.dir().join(name);
    std::fs::write(&path, vec![b'x'; size]).unwrap();
    desk.store.attach(&path).unwrap()
}

#[test]
fn a_letter_leaves_once_and_so_does_a_large_one() {
    let mut desk = Desk::at_microsoft("leaves");
    desk.start_and_sync();
    let (own, mei) = (desk.account.email.clone(), Outlook::of("leaves-mei@outlook.example"));
    let small = desk.send("leaves-mei@outlook.example", "Small", "Hello.");
    desk.until_sent(&small);
    desk.look_again();
    assert_eq!(desk.about("Small"), Some((Place::Done, false, 1)));
    let [sent, got] = [desk.other.about("sentitems", "Small"), mei.about("inbox", "Small")].map(|mut it| it.remove(0));
    assert!(sent.header().contains("Bcc: hidden@pens.example") && !got.header().contains("Bcc"));

    // One to the user is what Microsoft made of it, with another date.
    let sizes = [("Notes.txt", 11), ("Photo.jpg", 5 << 19), ("Plan.pdf", 5 << 20)];
    let files: Vec<DraftFile> = sizes.map(|(name, size)| file(&mut desk, name, size)).into();
    let large = send(&mut desk.store, &desk.account.id, &own, "Large", "With three files.", files);
    desk.poke();
    desk.until_sent(&large);
    desk.refresh();
    desk.until("it is back", |desk| desk.about("Large") == Some((Place::Inbox, false, 1)));
    let there = desk.other.about("inbox", "Large").remove(0);
    let mut files = there.files();
    files.sort();
    let sizes = sizes.map(|(name, size)| (name.to_owned(), size));
    assert_eq!((there.text().trim(), &*files), ("With three files.", &sizes[..]));
    assert!(desk.other.about("outbox", "Large").is_empty());

    desk.other.may_send(0);
    let files = vec![file(&mut desk, "Again.pdf", 5 << 20)];
    let kept = send(&mut desk.store, &desk.account.id, &own, "One too many", "Hello again.", files);
    desk.poke();
    desk.until("the user hears of it", |desk| desk.sending(&kept) == (DraftState::Failed, Some(ProblemKind::Refused)));
    assert!(desk.other.about("outbox", "One too many").is_empty(), "it does not lie about there");
    desk.other.may_send(9);
    post(&mut desk.store, &kept, None);
    desk.poke();
    desk.until_sent(&kept);
}

#[test]
fn a_draft_is_in_outlook_as_well() {
    let mut desk = Desk::at_microsoft("draft");
    desk.start_and_sync();
    let draft = desk.write(None, "Plan", "First words.");
    desk.until("it is there", |desk| desk.other.has("drafts", "Plan"));
    desk.write(Some(&draft), "Plan", "Second words.");
    let says = |desk: &Desk<Outlook>, words: &str| {
        desk.other.about("drafts", "Plan").iter().map(|it| it.text().trim() == words).collect::<Vec<_>>() == [true]
    };
    desk.until("only the last version is there", |desk| says(desk, "Second words."));
    desk.other.edit("Plan", "Second words.", "Third words.");
    desk.refresh();
    desk.until("it is changed here", |desk| {
        let drafts = desk.store.drafts().unwrap();
        drafts.len() == 1 && drafts[0].id == draft.id && drafts[0].body == "Third words."
    });
    desk.other.delete("Plan");
    desk.refresh();
    desk.until("it is gone here", |desk| desk.store.drafts().unwrap().is_empty());
}

#[test]
fn half_a_draft_is_none() {
    let mut desk = Desk::at_microsoft("half");
    desk.start_and_sync();
    desk.other.breaks_off();
    let files = vec![file(&mut desk, "Notes.txt", 11), file(&mut desk, "Plan.pdf", 5 << 20)];
    desk.write_with(None, "Plan", "Here it is.", files);
    desk.until("the connection breaks", |desk| desk.other.is_away());
    desk.other.is_back();
    desk.refresh();
    desk.until("all of it is there", |desk| desk.other.has("drafts", "Plan"));
    assert_eq!(desk.other.about("drafts", "Plan")[0].files().len(), 2);
    assert_eq!(desk.store.drafts().unwrap().len(), 1);
}

#[test]
fn old_mail_comes_bit_by_bit() {
    let mut desk = Desk::at_microsoft("old");
    let now = lihua_core::now() / 1000 * 1000 + 900;
    for i in 0..1100_i64 {
        let raw = aged(i / 4, &letter(&format!("o{i}"), MEI, &format!("Old {i}"), &format!("Word{i} is in it.")));
        // Three come in the same second, one after the other.
        let received = now - i / 3 * 21_600_000 - i % 3 * 300;
        desk.other.put(if i % 10 == 0 { "archive" } else { "inbox" }, received, &raw);
    }
    desk.start_and_sync();
    assert_eq!(desk.threads().len(), 1100);

    // What has changed is not to be had any more, so all of it is looked at again.
    desk.other.relocate("Old 7", "archive");
    desk.other.relocate("Old 701", "deleteditems");
    desk.other.receive(&letter("new", MEI, "New", "Hello."));
    desk.other.forget_changes();
    desk.look_again();
    let place = |desk: &Desk<Outlook>, subject: &str| desk.about(subject).map(|it| it.0);
    let places = ["Old 7", "Old 701", "New"].map(|subject| place(&desk, subject));
    assert_eq!(places, [Some(Place::Done), Some(Place::Trash), Some(Place::Inbox)]);
    desk.other.delete("Old 701");
    desk.other.forget_changes();
    desk.look_again();
    assert_eq!((place(&desk, "Old 701"), desk.threads().len()), (None, 1100));
}

#[test]
fn microsoft_finds_what_the_server_does_not_keep() {
    let mut desk = Desk::at_microsoft("search");
    // They do not come at full seconds.
    let now = lihua_core::now() / 1000 * 1000 + 500;
    for i in 0..1200_i64 {
        let (folder, words) = match i % 100 {
            0 => ("archive", "Der Vertrag \"liegt\" bei."),
            _ => ("inbox", "Der Vertrag fehlt."),
        };
        let raw = aged(40 + i / 10, &letter(&format!("o{i}"), MEI, &format!("Old {i}"), words));
        desk.other.put(folder, now - (400 + i) * DAY / 10, &raw);
    }
    desk.serve(30);
    assert!(flush(desk.dir(), &desk.machine, Duration::from_secs(20)).unwrap());
    let find = |text: &str| {
        let wanted = Search { text, limit: 1000, ..Search::default() };
        let (found, asked) = search(&desk.store, &desk.machine, &Actor::User, wanted).unwrap();
        assert!(asked.iter().all(|it| it.trouble.is_none()));
        found.threads.len()
    };
    let found = ["vertrag", "vertr liegt", "in:done vertrag", "nirgends"].map(find);
    assert_eq!(found, [1000, 12, 12, 0]);
}

#[test]
fn whoever_is_put_off_asks_again() {
    let mut desk = Desk::at_microsoft("busy");
    desk.other.receive(&letter("a", MEI, "Lunch", "On Friday?"));
    desk.other.is_busy(3);
    desk.start_and_sync();
    desk.other.is_busy(1);
    desk.act(Change::Done, "Lunch");
    desk.until_told();
    assert!(desk.other.has("archive", "Lunch"));
    assert_eq!(desk.trouble(), None);
}

#[test]
fn a_letter_is_not_empty_because_microsoft_has_trouble() {
    let mut desk = Desk::at_microsoft("trouble");
    desk.other.put("archive", lihua_core::now() - 90 * DAY, &aged(90, &letter("a", MEI, "Old", "But not forgotten.")));
    desk.other.has_trouble(1);
    desk.start();
    desk.until("it was asked", |desk| desk.other.is_well());
    desk.stop();
    desk.start();
    let says = |desk: &Desk<Outlook>| desk.thread("Old").map(|it| desk.store.messages(&it.id).unwrap().remove(0).text);
    desk.until("what it says is here", |desk| says(desk).as_deref() == Some("But not forgotten."));
}

#[test]
fn the_newest_token_is_the_one_that_is_kept() {
    let mut desk = Desk::at_microsoft("token");
    // It is over so soon that there is a new one for every question.
    desk.other.tokens_last(300);
    desk.other.receive(&letter("a", MEI, "One", "Hello."));
    desk.start_and_sync();
    desk.stop();
    desk.other.receive(&letter("b", MEI, "Two", "Hello."));
    desk.start();
    desk.until("it still gets in", |desk| desk.about("Two").is_some());

    desk.other.lock_out();
    desk.other.receive(&letter("c", MEI, "Three", "Hello."));
    desk.refresh();
    desk.until("the user has to sign in", |desk| desk.trouble() == Some(ProblemKind::Expired));
    let new = SignIn { id: Some(desk.account.id.clone()), ..with(desk.other.token()) };
    sign_in(&mut desk.store, &desk.machine, new).unwrap();
    desk.refresh();
    desk.until("it is in step again", |desk| desk.about("Three").is_some() && desk.trouble().is_none());
}
