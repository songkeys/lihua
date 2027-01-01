//! Mail that was there long before Lihua. It comes bit by bit, the newest first,
//! and nothing waits for it.

mod support;

use std::{thread::sleep, time::Duration};

use lihua_core::{
    Account, Draft, DraftState, Held, Message, Person, Place, mime,
    store::{Actor, Change, Command, Mailbox, Search, Write},
};
use lihua_sync::{Machine, download, flush, search};
use support::{
    Desk, MEI, Wire, aged, letter, order, post,
    services::{Imap, Service, TRASH},
    undo_send,
};

const DAY: i64 = 24 * 60 * 60 * 1000;

/// Puts letters into mailboxes, the first of them the newest: one for each of so
/// many days.
fn put_days(service: &Imap, mailboxes: &[&str], days: i64) {
    for i in (1..=days).rev() {
        let raw = letter(&format!("{i}@pens.example"), MEI, &format!("Letter {i}"), &format!("Day {i}"));
        service.put(mailboxes, &aged(i, &raw));
    }
}

fn message(desk: &Desk, subject: &str) -> Message {
    let thread = desk.thread(subject).unwrap_or_else(|| panic!("no letter about {subject}"));
    desk.store.messages(&thread.id).unwrap().remove(0)
}

/// Whether a command asks what old letters say.
fn reads(command: &str) -> bool {
    command.contains("BODY.PEEK[]<")
}

#[test]
fn years_of_mail_come_without_a_wait() {
    let gmail = Imap::new(Service::Gmail);
    put_days(&gmail, &["INBOX"], 1_200);
    gmail.put(&["INBOX"], &letter("0@pens.example", MEI, "Letter 0", "Day 0"));
    let wire = Wire::to(gmail.at);
    let mut desk = Desk::through("years", wire.at, gmail.at);
    desk.start();
    desk.until("the newest are listed", |desk| desk.account().synced_at.is_some());

    // What comes meanwhile does not wait, and a broken connection takes nothing
    // back.
    gmail.put(&["INBOX"], &letter("new@pens.example", MEI, "News", "Hello"));
    desk.refresh();
    desk.until("the user hears of it", |desk| desk.told() == 1);
    desk.until("some have been read", |_| gmail.commands("UID FETCH").iter().filter(|said| reads(said)).count() > 5);
    assert!(desk.account().reaches.is_some());
    wire.cut();
    sleep(Duration::from_millis(100));
    wire.mend();
    desk.refresh();
    for _ in 0..4 {
        let before = desk.account().reaches;
        desk.until("there is more", |desk| {
            let reaches = desk.account().reaches;
            reaches.is_none() || reaches.unwrap() < before.unwrap() - 100 * DAY
        });
    }
    desk.until("everything has been read", |desk| desk.account().reaches.is_none());
    assert_eq!((desk.threads().len(), desk.told()), (1_202, 1), "what is old is no news");
    assert_eq!(
        (message(&desk, "Letter 1200").text, message(&desk, "Letter 0").text),
        ("Day 1200".into(), "Day 0".into())
    );
    assert_eq!(desk.about("Letter 1200"), Some((Place::Inbox, true, 1)));

    // What the last month brought is read first, then all others are listed,
    // and then those are read.
    let said = gmail.commands("");
    let at = |what: &str| said.iter().position(|said| said.contains(what)).unwrap_or_else(|| panic!("no {what}"));
    let last = said.iter().rposition(|said| reads(said)).unwrap();
    let first = said.iter().position(|said| reads(said)).unwrap();
    assert!(first < at(" 202:701 (UID FLAGS INTERNALDATE)"));
    assert!(at(" 1:201 (UID FLAGS INTERNALDATE)") < last);
    let read = said.iter().filter(|said| reads(said)).count();
    assert!(read < 1_202 / 32 + 5, "{read} times");

    // A new connection has nothing to ask as long as nothing is new.
    let (before, synced) = (gmail.commands("").len(), desk.account().synced_at);
    desk.stop();
    desk.start();
    desk.until("it has looked", |desk| desk.account().synced_at > synced);
    assert!(!gmail.commands("")[before..].iter().any(|said| said.contains("FETCH")));

    // And what has changed takes no look at everything.
    let before = gmail.commands("").len();
    desk.other.run("SELECT \"[Gmail]/All Mail\"");
    desk.other.run("UID STORE 1 +FLAGS (\\Seen)");
    desk.other.run("UID MOVE 1200 \"[Gmail]/Trash\"");
    desk.refresh();
    desk.until("it shows", |desk| {
        desk.about("Letter 1") == Some((Place::Trash, true, 1))
            && desk.about("Letter 1200") == Some((Place::Inbox, false, 1))
    });
    let said = gmail.commands("").split_off(before);
    assert!(!said.iter().any(|said| said.contains("UID FETCH 1:* (UID FLAGS)") && !said.contains("SINCE")), "{said:?}");
}

#[test]
fn of_what_was_thrown_away_only_the_newest_come() {
    let gmail = Imap::new(Service::Gmail);
    put_days(&gmail, &[TRASH], 510);
    let mut desk = Desk::through("thrown", gmail.at, gmail.at);
    let sync = |desk: &mut Desk| assert!(flush(desk.dir(), &Machine::Own, Duration::from_secs(20)).unwrap());
    sync(&mut desk);
    let Account { reaches, older_trash, .. } = desk.account();
    assert_eq!((desk.threads().len(), reaches, older_trash), (500, None, 10));
    assert_eq!((message(&desk, "Letter 500").text, desk.about("Letter 501")), ("Day 500".into(), None));

    // One of the others comes when it is taken out of there.
    desk.other.run(&format!("SELECT \"{TRASH}\""));
    desk.other.run("UID MOVE 1 \"INBOX\"");
    sync(&mut desk);
    assert_eq!((desk.about("Letter 510"), desk.threads().len()), (Some((Place::Inbox, true, 1)), 501));

    // The user deletes all of it for good, which takes what was never listed too, if only the second time it is asked.
    gmail.refuse("UID STORE 2:10 ");
    desk.empty(Place::Trash);
    assert_eq!((desk.threads().len(), desk.account().older_trash), (1, 0));
    desk.start();
    desk.until("it is refused", |_| !gmail.commands("UID STORE 2:10 ").is_empty());
    gmail.put(&[TRASH], &letter("later@pens.example", MEI, "Thrown away later", "Hi"));
    desk.look_again();
    desk.stop();
    sync(&mut desk);
    assert_eq!(gmail.subjects(TRASH), ["Thrown away later"]);
    assert_eq!((desk.threads().len(), desk.account().older_trash), (2, 0));
}

#[test]
fn a_letter_that_cannot_be_had_does_not_stop_the_others() {
    for (test, service) in [("cut-gmail", Service::Gmail), ("cut-qq", Service::QqMail)] {
        let imap = Imap::new(service);
        put_days(&imap, &["INBOX"], 40);
        imap.put_cut(&aged(3, &letter("cut@pens.example", MEI, "Cut", "Hello")));
        let mut desk = Desk::through(test, imap.at, imap.at);

        // The command line does no more of it than there is time for.
        assert!(flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap());
        assert_eq!((desk.threads().len(), message(&desk, "Letter 1").held), (41, Held::Nothing));
        assert!(flush(desk.dir(), &Machine::Own, Duration::from_secs(20)).unwrap());
        assert_eq!((desk.account().reaches, desk.account().error), (None, None));
        assert!((1..=40).all(|i| message(&desk, &format!("Letter {i}")).text == format!("Day {i}")));
        assert_eq!(message(&desk, "Cut").held, Held::Nothing);

        // Nobody asks for it again, until somebody wants to read it.
        let before = imap.commands("").len();
        assert!(flush(desk.dir(), &Machine::Own, Duration::from_secs(20)).unwrap());
        assert!(!imap.commands("")[before..].iter().any(|said| reads(said)));
        let ids = [message(&desk, "Cut").id];
        assert!(download(desk.dir(), &Machine::Own, &ids).is_err());
        imap.mend();
        download(desk.dir(), &Machine::Own, &ids).unwrap();
        assert_eq!(message(&desk, "Cut").text, "Hello");
        assert_eq!(desk.told(), 0);
        desk.stop();
    }
}

#[test]
fn a_letter_takes_along_what_is_not_here() {
    let gmail = Imap::new(Service::Gmail);
    put_days(&gmail, &["INBOX"], 1);
    let page = "--part\r\nContent-Type: text/plain\r\n\r\nSee the file.\r\n--part\r\nContent-Type: text/csv\r\n\
        Content-Disposition: attachment; filename=\"nibs.csv\"\r\n\r\n1,2\r\n--part--";
    let headers = "MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"part\"\r\nSubject:";
    let plan = letter("plan@pens.example", MEI, "The plan", page).replacen("Subject:", headers, 1);
    gmail.put(&["INBOX"], &aged(40, &plan));
    let mut desk = Desk::through("along", gmail.at, gmail.at);
    undo_send(&mut desk.store, 0);
    let send = |desk: &mut Desk, write: Write| {
        let write = Write { to: vec![Person::new("", "tom@pens.example")], body: "Look".into(), ..write };
        let draft = order::<Draft>(&mut desk.store, Command::Write { over: None, write, reason: None }).id;
        post(&mut desk.store, &draft, None);
        flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap();
        assert_eq!(desk.store.draft(&draft).unwrap().state, DraftState::Sent);
        mime::read(desk.smtp.taken().pop().unwrap().as_bytes(), 0, Held::Whole).unwrap()
    };

    // Of this one only the header is here.
    flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap();
    let first = message(&desk, "Letter 1");
    assert_eq!(first.held, Held::Nothing);
    let answer = desk.store.reply(&first, false).unwrap();
    assert!(send(&mut desk, answer).history.contains("Day 1"));

    // And of this one all but its file.
    flush(desk.dir(), &Machine::Own, Duration::from_secs(20)).unwrap();
    let plan = message(&desk, "The plan");
    assert_eq!((plan.held, &plan.attachments[0].path), (Held::Whole, &None));
    let forward = desk.store.forward(&plan).unwrap();
    assert_eq!(String::from_utf8_lossy(&send(&mut desk, forward).files[0].data), "1,2");
}

#[test]
fn old_mail_waits_when_the_day_has_brought_enough() {
    let qq = Imap::new(Service::QqMail);
    put_days(&qq, &["INBOX"], 5);
    let mut desk = Desk::through("enough", qq.at, qq.at);
    let account = desk.account.id.clone();
    desk.store.account_read(&account, 3 * DAY).unwrap();
    desk.start();
    desk.until("the newest are listed", |desk| desk.account().synced_at.is_some());
    qq.put(&["INBOX"], &letter("new@pens.example", MEI, "News", "Hello"));
    desk.refresh();
    desk.until("what is new is here", |desk| desk.about("News").is_some());
    assert_eq!((message(&desk, "News").held, message(&desk, "Letter 1").held), (Held::Whole, Held::Nothing));

    // What QQ Mail has just stopped listing cannot be read, and keeps nothing else
    // from being so.
    qq.leave_out(&["Letter 3"]);
    desk.store.account_read(&account, -3 * DAY).unwrap();
    desk.act(Change::Done, "Letter 2");
    desk.until_told();
    desk.until("the others are read", |desk| {
        [1, 2, 4, 5].iter().all(|i| message(desk, &format!("Letter {i}")).text == format!("Day {i}"))
    });
    let said = qq.commands("").len();
    sleep(Duration::from_millis(500));
    assert!(qq.commands("").len() < said + 10, "it is asked again and again");
    assert_eq!(message(&desk, "Letter 3").held, Held::Nothing);
    qq.mend();
    desk.refresh();
    desk.until("this one is as well", |desk| desk.account().reaches.is_none());
    assert_eq!((message(&desk, "Letter 3").text, desk.told()), ("Day 3".into(), 1));
}

#[test]
fn a_server_reads_old_letters_only_for_devices() {
    let qq = Imap::new(Service::QqMail);
    put_days(&qq, &["INBOX"], 60);
    let mut desk = Desk::through("server", qq.at, qq.at);
    let account = desk.account.id.clone();
    desk.serve(30);
    desk.start();
    let says = |desk: &Desk, day: i64| message(desk, &format!("Letter {day}")).text;
    desk.until("they are listed", |desk| desk.account().synced_at.is_some());
    desk.until("the last month is read", |desk| says(desk, 29) == "Day 29");
    let reads_no_more = || {
        let said = qq.commands("").len();
        sleep(Duration::from_millis(500));
        assert!(qq.commands("").len() < said + 10, "it asks again and again");
    };
    reads_no_more();
    assert_eq!((desk.threads().len(), says(&desk, 1), says(&desk, 30)), (60, "Day 1".into(), "".into()));

    // A device wants some of them.
    let want = |desk: &mut Desk, days: &[i64]| {
        let ids: Vec<_> = days.iter().map(|day| message(desk, &format!("Letter {day}")).id).collect();
        assert_eq!(desk.store.wait_for_words(&ids).unwrap(), ids);
        desk.poke();
    };
    want(&mut desk, &[44, 46]);
    desk.until("these are read", |desk| says(desk, 44) == "Day 44" && says(desk, 46) == "Day 46");
    // The mail service has just stopped listing this one.
    qq.leave_out(&["Letter 45"]);
    desk.act(Change::Done, "Letter 2");
    desk.until_told();
    want(&mut desk, &[45, 47]);
    desk.until("the other one is read", |desk| says(desk, 47) == "Day 47");
    reads_no_more();
    assert_eq!([30, 43, 45, 48].map(|day| says(&desk, day)), [""; 4]);
    qq.mend();
    desk.refresh();
    desk.until("this one is as well", |desk| says(desk, 45) == "Day 45");

    // The day has brought enough.
    desk.store.account_read(&account, 3 * DAY).unwrap();
    want(&mut desk, &[60]);
    reads_no_more();
    assert_eq!(says(&desk, 60), "");
    desk.store.account_read(&account, -3 * DAY).unwrap();
    desk.refresh();
    desk.until("there is time again", |desk| says(desk, 60) == "Day 60");

    // None of them stays, or comes back by itself.
    let (before, synced) = (qq.commands("").len(), desk.account().synced_at);
    desk.stop();
    desk.start();
    desk.until("it has looked", |desk| desk.account().synced_at > synced);
    reads_no_more();
    assert!(!qq.commands("")[before..].iter().any(|said| reads(said)));
    assert_eq!([29, 44, 46, 60].map(|day| says(&desk, day)), ["Day 29", "", "", ""]);
}

/// What letters are about that are found, the newest first, and why not all old
/// ones were looked through.
fn found(desk: &Desk, text: &str) -> (Vec<String>, Option<String>) {
    let search = search(&desk.store, &desk.machine, &Actor::User, Search { text, limit: 25, ..Search::default() });
    let (results, asked) = search.unwrap();
    (
        results.threads.into_iter().map(|thread| thread.subject).collect(),
        asked.into_iter().find_map(|asked| asked.trouble),
    )
}

#[test]
fn at_a_server_the_mail_service_looks_through_old_letters() {
    let letters = [
        (2, "Paper", "The vermilion is sold out"),
        (40, "Ink", "Vermilion, two bottles"),
        (41, "Tea", "Jasmine, two tins"),
        (42, "朱砂", "兩瓶都寄到了"),
    ];
    let desk = |test: &str, service: Service| {
        let imap = Imap::new(service);
        for (days, subject, says) in letters {
            let id = format!("{days}@pens.example");
            imap.put(&["INBOX"], &aged(days, &letter(&id, MEI, subject, says)));
        }
        let mut desk = Desk::through(test, imap.at, imap.at);
        desk.serve(30);
        assert!(flush(desk.dir(), &desk.machine, Duration::from_secs(20)).unwrap());
        assert_eq!(["Paper", "Ink"].map(|about| message(&desk, about).held), [Held::Whole, Held::Nothing]);
        (imap, desk)
    };

    let (gmail, mut gmails) = desk("asked-gmail", Service::Gmail);
    for (text, subjects) in [
        ("vermilion", &["Paper", "Ink"][..]),
        ("\"two bottles\" OR jasmine", &["Ink", "Tea"]),
        ("two -tins", &["Ink"]),
        ("two subject:ink", &["Ink"]),
        ("tins OR subject:vermilion OR from:tom", &["Tea"]),
        ("tins OR subject:ink OR from:tom two", &["Ink", "Tea"]),
        ("two newer_than:7d", &[]),
        ("两瓶", &["朱砂"]),
        // Whatever somebody writes stays what is looked for.
        ("\"two\r\nL9 LOGOUT\"", &[]),
        ("\"two\r\nbottles\"", &["Ink"]),
    ] {
        let looked = gmail.commands("EXAMINE").len();
        assert_eq!(found(&gmails, text), (subjects.iter().map(ToString::to_string).collect(), None), "{text}");
        assert!(gmail.commands("EXAMINE").len() < looked + 2, "All Mail has them, and so has the inbox");
    }
    // Nobody has to be asked what is known here.
    let asked = gmail.commands("UID SEARCH").len();
    assert_eq!(found(&gmails, "from:mei").0.len(), 4);
    assert_eq!(gmail.commands("UID SEARCH").len(), asked);
    for mailbox in gmails.store.mailboxes(&gmails.account().id).unwrap() {
        gmails.store.mailbox_read(&Mailbox { uid_validity: Some(2), ..mailbox }).unwrap();
    }
    assert!(found(&gmails, "vermilion").1.unwrap().contains("anew"), "what is known of them is void");

    // These do not look at the words. Nobody signs in to the one that says who it
    // is, and the other is found out.
    for (test, service, logins) in [("asked-qq", Service::QqMail, 0), ("asked-yahoo", Service::Yahoo, 2)] {
        let (imap, desk) = desk(test, service);
        let (before, why) = (imap.commands("LOGIN").len(), "127.0.0.1 does not look for words in letters".to_owned());
        assert_eq!(found(&desk, "vermilion"), (vec!["Paper".into()], Some(why.clone())));
        assert_eq!(found(&desk, "ink"), (vec!["Ink".into()], Some(why)));
        assert_eq!(imap.commands("LOGIN").len(), before + logins);
    }
}
