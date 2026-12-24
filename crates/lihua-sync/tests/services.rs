//! Lihua with what only Gmail, Yahoo and QQ Mail do.

mod support;

use lihua_core::{DraftState, Endpoint, Place, ProblemKind, Server, store::Change};
use lihua_sync::check;
use support::{
    Desk, MEI, PASSWORD, id_of, letter, plain, reply,
    services::{ALL_MAIL, Imap, Service, TRASH},
};

fn desk(test: &str, service: Service) -> (Desk, Imap) {
    let imap = Imap::new(service);
    let mut desk = Desk::through(test, imap.at, imap.at);
    desk.account.server.as_mut().unwrap().keeps_sent = service == Service::Gmail;
    desk.store.update_account(&desk.account).unwrap();
    (desk, imap)
}

#[test]
fn gmail_has_every_message_once() {
    let (mut desk, gmail) = desk("gmail", Service::Gmail);
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    gmail.put(&[], &letter("2@pens.example", MEI, "Put away", "Hi"));
    gmail.put(
        &["[Gmail]/Sent Mail"],
        &reply("3@lihua.example", "1@pens.example", "hua@lihua.example", "Re: Friday", "Yes"),
    );
    desk.start_and_sync();
    assert_eq!(desk.about("Friday"), Some((Place::Inbox, true, 2)));
    assert_eq!(desk.about("Put away"), Some((Place::Done, true, 1)));
    assert_eq!(desk.threads().len(), 2);

    // Done takes the inbox's label off, and undo puts it back.
    let done = desk.act(Change::Done, "Friday");
    desk.until_told();
    let everything = ["Friday", "Put away", "Re: Friday"];
    assert_eq!((gmail.subjects("INBOX"), gmail.subjects(ALL_MAIL)), (vec![], everything.map(String::from).to_vec()));
    desk.undo(&done);
    desk.until_told();
    assert_eq!((gmail.subjects("INBOX").len(), gmail.subjects(ALL_MAIL).len()), (1, 3));

    let thrown = desk.act(Change::Trash, "Friday");
    desk.until_told();
    assert_eq!((gmail.subjects(TRASH).len(), gmail.subjects(ALL_MAIL)), (2, vec!["Put away".into()]));
    desk.undo(&thrown);
    desk.until_told();
    assert_eq!((gmail.subjects(TRASH).len(), gmail.subjects(ALL_MAIL).len()), (0, 3));

    // Looking at everything again finds it as it is here.
    let synced = desk.account().synced_at;
    desk.refresh();
    desk.until("another round is over", |desk| desk.account().synced_at > synced);
    assert_eq!(desk.about("Friday"), Some((Place::Inbox, true, 2)));
    assert_eq!(desk.threads().len(), 2);
}

#[test]
fn gmail_may_show_new_mail_in_all_mail_first() {
    let (mut desk, gmail) = desk("label", Service::Gmail);
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    desk.start_and_sync();
    gmail.deliver_when_all_mail_is_opened(&letter("2@pens.example", MEI, "Saturday", "Or Saturday?"));
    desk.refresh();
    desk.until("the user hears of it", |desk| desk.told() == 1);
    assert_eq!(desk.about("Saturday"), Some((Place::Inbox, true, 1)));

    // Gmail puts what is sent into Sent itself.
    let draft = desk.send("mei@pens.example", "Sunday", "Or Sunday");
    desk.until("it is sent", |desk| desk.store.draft(&draft).unwrap().state == DraftState::Sent);
    gmail.put(&["[Gmail]/Sent Mail"], &desk.smtp.taken()[0]);
    desk.refresh();
    desk.until("it is found", |desk| {
        let thread = desk.thread("Sunday").unwrap().id;
        let message = desk.store.messages(&thread).unwrap().remove(0);
        desk.store.locations(&message.id).unwrap().len() == 2
    });
    assert_eq!(desk.about("Sunday"), Some((Place::Done, false, 1)));
    assert_eq!(gmail.commands("APPEND"), Vec::<String>::new());
}

#[test]
fn a_message_gmail_cannot_hand_over_is_asked_for_again() {
    let (mut desk, gmail) = desk("damaged", Service::Gmail);
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    gmail.put_broken(&letter("2@pens.example", MEI, "Saturday", "Hello"));
    gmail.put(&["INBOX"], &letter("3@pens.example", MEI, "Sunday", "Hello"));
    desk.start_and_sync();
    assert_eq!((desk.threads().len(), desk.account().error), (2, None));
    // Another connection finds only that one to ask for.
    desk.stop();
    desk.start_and_sync();
    assert_eq!((desk.threads().len(), desk.account().error), (2, None));
    gmail.mend();
    desk.refresh();
    desk.until("it is here", |desk| desk.about("Saturday") == Some((Place::Inbox, true, 1)));

    // Refusing everything, the server is in trouble, and the user is told.
    gmail.is_down(true);
    gmail.put(&["INBOX"], &letter("4@pens.example", MEI, "Monday", "Hello"));
    desk.until("the user is told", |desk| desk.trouble() == Some(ProblemKind::Refused));
    let said = desk.account().error.unwrap().said.unwrap();
    assert!(said.contains("could not be FETCHed"), "{said}");
    gmail.is_down(false);
    desk.refresh();
    desk.until("all is well", |desk| desk.about("Monday").is_some() && desk.account().error.is_none());
}

/// Puts letters about these into the inbox.
fn put(service: &Imap, subjects: &[&str]) {
    for subject in subjects {
        service.put(&["INBOX"], &letter(&format!("{subject}@pens.example"), MEI, subject, "Hi"));
    }
}

#[test]
fn yahoo_may_show_only_the_newest() {
    let (mut desk, yahoo) = desk("yahoo", Service::Yahoo);
    put(&yahoo, &["One", "Two", "Three", "Four"]);
    desk.start_and_sync();
    let here = Some((Place::Inbox, true, 1));

    // Another letter pushes the oldest out of sight. That one is not gone.
    put(&yahoo, &["Five"]);
    desk.refresh();
    desk.until("it is here", |desk| desk.about("Five") == here);
    assert_eq!(desk.about("One"), here);

    // What is gone from among the others is noticed, however few are left.
    desk.other.run("SELECT \"INBOX\"");
    desk.other.run("UID MOVE 2:4 \"Trash\"");
    desk.refresh();
    let thrown = Some((Place::Trash, true, 1));
    desk.until("they are thrown away", |desk| ["Two", "Three", "Four"].iter().all(|it| desk.about(it) == thrown));
    assert_eq!((desk.about("One"), desk.about("Five")), (here, here));

    // The next connection sees it again.
    desk.stop();
    desk.start_and_sync();
    desk.act(Change::Done, "One");
    desk.until_told();
    assert_eq!((yahoo.subjects("INBOX"), yahoo.subjects("Archive")), (vec!["Five".into()], vec!["One".into()]));
    // It would tell of new mail two minutes late, and has no CONDSTORE.
    let not_for_it = |said: &String| said == "IDLE" || said.contains("CHANGEDSINCE");
    assert!(!yahoo.commands("").iter().any(not_for_it));
}

#[test]
fn yahoo_may_answer_for_so_many_messages_at_once() {
    let (mut desk, yahoo) = desk("limit", Service::Yahoo);
    yahoo.hides_some(false);
    let mut subjects = vec!["One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];
    put(&yahoo, &subjects);
    desk.start_and_sync();
    put(&yahoo, &["Ten"]);
    desk.other.run("SELECT \"INBOX\"");
    desk.other.run("UID MOVE 1 \"Archive\"");
    desk.refresh();
    desk.until("all is in step", |desk| {
        desk.about("One") == Some((Place::Done, true, 1)) && desk.about("Ten").is_some()
    });
    subjects.push("Ten");
    assert!(subjects[1..].iter().all(|it| desk.about(it) == Some((Place::Inbox, true, 1))));
}

#[test]
fn qq_mail_gets_only_what_it_understands() {
    let (mut desk, qq) = desk("qq", Service::QqMail);
    for (i, subject) in ["One", "Two", "Three", "Four"].iter().enumerate() {
        qq.put(&["INBOX"], &letter(&format!("{i}@pens.example"), MEI, subject, "Hi"));
        qq.skip_uid("INBOX");
    }
    desk.start_and_sync();
    assert_eq!(desk.threads().len(), 4);
    desk.act_on(Change::Done, &["One", "Three"]);
    desk.until_told();
    assert_eq!(qq.subjects("INBOX"), ["Two", "Four"]);
    assert_eq!(qq.subjects("&UXZO1mWHTvZZOQ-/Archive"), ["One", "Three"]);
    assert_eq!(qq.commands("IDLE"), Vec::<String>::new());
}

#[test]
fn qq_mail_may_hide_the_archive() {
    let (mut desk, qq) = desk("hidden", Service::QqMail);
    qq.hides_some(true);
    put(&qq, &["One", "Two"]);
    desk.start_and_sync();
    desk.act(Change::Done, "One");
    desk.until("it is refused", |desk| desk.store.wants(&desk.account.id).unwrap().pop().unwrap().tries == 1);
    assert_eq!(desk.account().error, None, "another connection may be all it takes");
    desk.refresh();
    desk.until("the user is told", |desk| desk.trouble() == Some(ProblemKind::Hidden));
    assert_eq!(desk.about("One"), Some((Place::Done, false, 1)));
    assert_eq!(qq.subjects("INBOX"), ["One", "Two"]);

    qq.hides_some(false);
    desk.refresh();
    desk.until_told();
    assert_eq!((qq.subjects("INBOX"), desk.account().error), (vec!["Two".into()], None));
    assert_eq!(qq.subjects("&UXZO1mWHTvZZOQ-/Archive"), ["One"]);
    assert_eq!(qq.commands("CREATE"), [r#"CREATE "Archive""#; 2]);
}

#[test]
fn qq_mail_counts_new_mail_before_it_hands_it_over() {
    let (mut desk, qq) = desk("behind", Service::QqMail);
    qq.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    qq.put(&["INBOX"], &letter("2@pens.example", MEI, "Saturday", "Hello"));
    desk.start_and_sync();
    qq.put_hidden("INBOX", &letter("3@pens.example", MEI, "Sunday", "Hello"));
    let synced = desk.account().synced_at;
    desk.refresh();
    desk.until("another round is over", |desk| desk.account().synced_at > synced);
    assert_eq!((desk.threads().len(), desk.told()), (2, 0));
    // What the user does meanwhile does not wait for it.
    desk.act(Change::Done, "Friday");
    desk.until_told();
    assert_eq!(desk.about("Saturday"), Some((Place::Inbox, true, 1)));

    qq.mend();
    desk.refresh();
    desk.until("it is here", |desk| desk.about("Sunday") == Some((Place::Inbox, true, 1)));
    assert_eq!(desk.told(), 1);

    // Nor is anything gone that it only counts.
    qq.hide();
    let synced = desk.account().synced_at;
    desk.refresh();
    desk.until("another round is over", |desk| desk.account().synced_at > synced);
    assert_eq!(desk.about("Sunday"), Some((Place::Inbox, true, 1)));
}

#[test]
fn qq_mail_may_leave_out_mail_that_is_there() {
    let (mut desk, qq) = desk("left-out", Service::QqMail);
    put(&qq, &["One", "Two", "Three", "Four"]);
    desk.start_and_sync();
    let here = Some((Place::Inbox, true, 1));
    desk.act(Change::Done, "One");
    desk.until_told();

    // Something was moved, and now others are missing too. One of them is new.
    // Only what has turned up elsewhere is really gone.
    desk.other.run("SELECT \"INBOX\"");
    desk.other.run("UID MOVE 4 \"Deleted Messages\"");
    put(&qq, &["Five", "Six"]);
    qq.leave_out(&["Two", "Three", "Five"]);
    desk.refresh();
    desk.until("what shows is known", |desk| {
        desk.about("Six") == here && desk.about("Four") == Some((Place::Trash, true, 1))
    });
    assert_eq!((desk.about("Two"), desk.about("Three"), desk.about("Five")), (here, here, None));
    // What the user does with one of them waits, and leaves the server alone.
    desk.act(Change::Done, "Two");
    desk.stop();
    desk.start_and_sync();
    let said = qq.commands("").len();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(qq.commands("").len() < said + 10, "it is asked again and again");
    assert_eq!((desk.about("Two"), desk.about("Three")), (Some((Place::Done, false, 1)), here));

    qq.mend();
    desk.refresh();
    desk.until("the new one is here", |desk| desk.about("Five") == here);
    desk.until_told();
    assert_eq!(qq.subjects("INBOX"), ["Three", "Five", "Six"]);
    assert_eq!(qq.subjects("&UXZO1mWHTvZZOQ-/Archive"), ["One", "Two"]);
    assert_eq!((desk.about("Three"), desk.told()), (here, 2));
}

#[test]
fn what_a_list_leaves_out_comes_later() {
    for (test, service) in [("gap-qq", Service::QqMail), ("gap-gmail", Service::Gmail)] {
        let (mut desk, imap) = desk(test, service);
        put(&imap, &["One"]);
        imap.put_hidden("INBOX", &letter("Two@pens.example", MEI, "Two", "Hi"));
        put(&imap, &["Three"]);
        imap.put_broken(&letter("Four@pens.example", MEI, "Four", "Hi"));
        // Neither the next connection nor news of what comes after it makes
        // it forgotten.
        for _ in 0..2 {
            desk.stop();
            desk.start_and_sync();
            assert_eq!((desk.threads().len(), desk.account().error), (2, None));
        }
        desk.other.run("SELECT \"INBOX\"");
        desk.other.run("UID STORE 3 +FLAGS (\\Seen)");
        desk.refresh();
        desk.until("it is read here", |desk| desk.about("Three") == Some((Place::Inbox, false, 1)));
        imap.mend();
        desk.refresh();
        desk.until("they are here", |desk| ["Two", "Four"].iter().all(|it| desk.about(it).is_some()));
    }
}

#[test]
fn only_this_machine_is_spoken_to_without_encryption() {
    let here = plain(Imap::new(Service::QqMail).at);
    let away = Endpoint { host: "mail.example".into(), ..here.clone() };
    for (imap, smtp, side) in [(&away, &here, "incoming mail"), (&here, &away, "outgoing mail")] {
        let server = Server { username: "hua".into(), imap: imap.clone(), smtp: smtp.clone(), keeps_sent: false };
        let problem = check(&server, PASSWORD).unwrap_err();
        assert!(problem.kind == ProblemKind::Insecure && problem.text.starts_with(side), "{problem:?}");
    }
}

#[test]
fn qq_mail_renames_what_is_sent() {
    let (mut desk, qq) = desk("renamed", Service::QqMail);
    qq.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    desk.start_and_sync();
    let draft = desk.send("mei@pens.example", "Saturday", "Or Saturday?");
    desk.until("it is sent", |desk| desk.store.draft(&draft).unwrap().state == DraftState::Sent);
    let raw = desk.smtp.taken().remove(0);
    let (mine, theirs) = (format!("Message-ID: <{}>", id_of(&raw)), "Message-ID: <tencent_1@qq.com>");
    qq.put_hidden(
        "Sent Messages",
        &raw.replace(&mine, &format!("{theirs}\r\n{}", mine.replace("Message-ID", "X-OQ-MSGID"))),
    );
    let sent = lihua_core::now();
    desk.until("it was looked for", |desk| desk.account().synced_at > Some(sent + 4_000));
    assert!(!desk.all_filed(), "one more is counted there, and it may be this one");
    qq.mend();
    desk.refresh();
    desk.until("it is known there", |desk| desk.all_filed());
    assert_eq!(qq.commands("APPEND"), Vec::<String>::new());

    // Mei knows it only by its other name.
    qq.put(&["INBOX"], &reply("2@pens.example", "tencent_1@qq.com", MEI, "Re: Saturday", "Yes"));
    desk.refresh();
    desk.until("the answer is in the conversation", |desk| desk.about("Saturday") == Some((Place::Inbox, true, 2)));
}
