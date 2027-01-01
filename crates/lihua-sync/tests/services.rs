//! Lihua with what only Gmail, Yahoo and QQ Mail do.

mod support;

use std::{sync::mpsc, thread, time::Duration};

use lihua_core::{
    Endpoint, Event, Hosts, Place, ProblemKind,
    store::{Change, Command},
};
use support::{
    Desk, MEI, PASSWORD, aged, id_of, letter, order, plain, post, reply,
    services::{ALL_MAIL, DRAFTS, Imap, SPAM, Service, TRASH},
    try_out, undo_send,
};

fn desk(test: &str, service: Service) -> (Desk, Imap) {
    let imap = Imap::new(service);
    let mut desk = Desk::through(test, imap.at, imap.at);
    desk.reconnect(|hosts| hosts.keeps_sent = service == Service::Gmail);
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
    desk.look_again();
    assert_eq!(desk.about("Friday"), Some((Place::Inbox, true, 2)));
    assert_eq!(desk.threads().len(), 2);
}

#[test]
fn gmail_may_show_new_mail_in_all_mail_first() {
    let (mut desk, gmail) = desk("label", Service::Gmail);
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    desk.start_and_sync();
    gmail.deliver_after_the_inbox(&letter("2@pens.example", MEI, "Saturday", "Or Saturday?"));
    desk.refresh();
    desk.until("the user hears of it", |desk| desk.told() == 1);
    assert_eq!(desk.about("Saturday"), Some((Place::Inbox, true, 1)));

    // Gmail puts what is sent into Sent itself.
    let draft = desk.send("mei@pens.example", "Sunday", "Or Sunday");
    desk.until_sent(&draft);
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
fn a_draft_in_all_mail_is_no_letter() {
    let (mut desk, gmail) = desk("draft", Service::Gmail);
    gmail.put(&[DRAFTS], &letter("1@lihua.example", "hua@lihua.example", "Begun", "Dear Mei"));
    gmail.put(&[], &letter("2@pens.example", MEI, "Put away", "Hi"));
    desk.start_and_sync();
    assert_eq!((desk.threads().len(), desk.about("Begun")), (1, None));
}

#[test]
fn gmail_keeps_no_old_version_of_a_draft() {
    let (mut desk, gmail) = desk("versions", Service::Gmail);
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    desk.start_and_sync();
    let until_only = |desk: &mut Desk, drafts: &[&str]| {
        desk.until("it is there as it is now", |_| {
            let all = [&["Friday"], drafts].concat();
            gmail.subjects(DRAFTS) == drafts && gmail.subjects(ALL_MAIL) == all && gmail.subjects(TRASH).is_empty()
        });
    };
    let walls = desk.write(None, "Walls", "Which colour?");
    until_only(&mut desk, &["Walls"]);
    let walls = desk.write(Some(&walls), "The walls", "Which colour?");
    until_only(&mut desk, &["The walls"]);
    order::<()>(&mut desk.store, Command::Discard { draft: walls.version });
    desk.poke();
    until_only(&mut desk, &[]);

    let floors = desk.write(None, "Floors", "Oak?");
    until_only(&mut desk, &["Floors"]);
    undo_send(&mut desk.store, 0);
    post(&mut desk.store, &floors.id, None);
    desk.until_sent(&floors.id);
    until_only(&mut desk, &[]);
    assert_eq!(desk.about("Friday"), Some((Place::Inbox, true, 1)));
}

#[test]
fn a_draft_stays_until_what_has_become_of_it_is_here() {
    let (mut desk, gmail) = desk("next", Service::Gmail);
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    desk.start_and_sync();
    let id = desk.write(None, "Walls", "Which colour?").id;
    desk.until("it is there", |_| gmail.subjects(DRAFTS) == ["Walls"]);
    let copy = desk.store.copies(&desk.account.id).unwrap().remove(0);
    let is = |desk: &Desk, subject: &str| {
        let drafts = desk.store.drafts().unwrap();
        drafts.iter().map(|draft| (&*draft.id, &*draft.subject)).collect::<Vec<_>>() == [(&*id, subject)]
    };

    // Another program has changed it, and Gmail cannot hand that over for now.
    desk.other.run(&format!("SELECT \"{DRAFTS}\""));
    desk.other.run(&format!("UID COPY 1:* \"{TRASH}\""));
    gmail.put_broken(DRAFTS, &letter(&copy.rfc_id, "hua@lihua.example", "The walls", "Which colour?"));
    desk.look_again();
    assert!(is(&desk, "Walls"));
    gmail.mend();
    desk.look_again();
    assert!(is(&desk, "The walls"));
}

#[test]
fn a_star_is_a_pin() {
    let (mut desk, gmail) = desk("star", Service::Gmail);
    let starred = "\\Flagged";
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    gmail.put(&[], &letter("2@pens.example", MEI, "Put away", "Hi"));
    gmail.mark("Put away", starred, true);
    desk.start_and_sync();
    let pinned = |desk: &Desk| ["Friday", "Put away"].map(|it| desk.thread(it).unwrap().pinned);
    assert_eq!(pinned(&desk), [false, true]);

    desk.act(Change::Pin, "Friday");
    desk.act(Change::Unpin, "Put away");
    desk.until_told();
    assert_eq!((gmail.flags("Friday"), gmail.flags("Put away")), (vec![starred.to_owned()], vec![]));
    gmail.mark("Friday", starred, false);
    desk.refresh();
    desk.until("the star is gone here too", |desk| pinned(desk) == [false, false]);
}

#[test]
fn a_folder_of_gmails_is_a_label() {
    let (mut desk, gmail) = desk("labels", Service::Gmail);
    let (bills, pens) = ("Bills", "Clients/Pens");
    [bills, pens].iter().for_each(|name| gmail.make(name));
    gmail.put(&["INBOX", bills], &letter("1@pens.example", MEI, "Friday", "Hello"));
    gmail.put(&[bills], &letter("2@pens.example", MEI, "Put away", "Hi"));
    desk.start_and_sync();
    let is = |desk: &Desk, subject: &str| desk.thread(subject).map(|it| (it.place, it.folders)).unwrap();
    assert_eq!(desk.account().folders, [bills, pens]);
    assert_eq!(is(&desk, "Friday"), (Place::Inbox, vec![bills.to_owned()]));
    assert_eq!(is(&desk, "Put away"), (Place::Done, vec![bills.to_owned()]));

    // One more is added, while the inbox's is taken off. Nothing leaves All Mail.
    let has = || ["INBOX", bills, pens, ALL_MAIL].map(|name| gmail.subjects(name).join(", "));
    let filed = desk.act(Change::File { folder: pens.into(), new: false }, "Friday");
    desk.until_told();
    assert_eq!(has(), ["", "Friday, Put away", "Friday", "Friday, Put away"]);
    desk.undo(&filed);
    desk.until_told();
    assert_eq!(has(), ["Friday", "Friday, Put away", "", "Friday, Put away"]);
    desk.act(Change::Unfile { folder: bills.into() }, "Friday");
    desk.until_told();
    assert_eq!(has(), ["Friday", "Put away", "", "Friday, Put away"]);

    // From Trash it goes where it was, and to its label.
    let thrown = desk.act(Change::Trash, "Put away");
    desk.until_told();
    assert_eq!(is(&desk, "Put away"), (Place::Trash, vec![]));
    desk.undo(&thrown);
    desk.until_told();
    assert_eq!((is(&desk, "Put away"), has()[1].as_str()), ((Place::Done, vec![bills.to_owned()]), "Put away"));

    // Another client does the same. What has not changed is not opened again.
    desk.other.run("SELECT \"INBOX\"");
    desk.other.run("UID COPY 1:* \"Clients/Pens\"");
    desk.refresh();
    desk.until("the label is here too", |desk| is(desk, "Friday") == (Place::Inbox, vec![pens.to_owned()]));
    let opened = gmail.commands("SELECT \"Bills\"").len();
    desk.look_again();
    assert_eq!(gmail.commands("SELECT \"Bills\"").len(), opened);
}

#[test]
fn a_label_of_gmails_is_the_users_to_change() {
    let (mut desk, gmail) = desk("relabel", Service::Gmail);
    put(&gmail, &["Friday", "Saturday"]);
    desk.start_and_sync();
    let is = |desk: &Desk| desk.thread("Friday").map(|it| (it.place, it.folders)).unwrap();
    desk.act(Change::File { folder: "Clients/Pens".into(), new: true }, "Friday");
    desk.until_told();
    assert_eq!(
        (gmail.subjects("INBOX"), gmail.subjects("Clients/Pens")),
        (vec!["Saturday".into()], vec!["Friday".into()])
    );

    // Under another name it has the same letters, which nobody looks at again.
    desk.look_again();
    desk.rename("Clients/Pens", "Ink & 发票");
    desk.until_told();
    desk.look_again();
    assert_eq!(gmail.subjects("Ink &- &U9F5aA-"), ["Friday"]);
    assert_eq!(gmail.commands("SELECT \"Ink"), Vec::<String>::new());
    assert_eq!(is(&desk), (Place::Done, vec!["Ink & 发票".to_owned()]));

    desk.delete("Ink & 发票");
    desk.until_told();
    assert_eq!(gmail.subjects(ALL_MAIL), ["Friday", "Saturday"]);
    assert_eq!((desk.account().folders, is(&desk)), (vec![], (Place::Done, vec![])));
}

#[test]
fn what_gmail_keeps_in_spam_and_trash_is_here_too() {
    let (mut desk, gmail) = desk("thrown", Service::Gmail);
    let (shop, ann) = ("Shop <ad@shop.example>", "Ann <ann@new.example>");
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    gmail.put(&[SPAM], &letter("2@shop.example", shop, "Sale", "Buy"));
    gmail.put(&[TRASH], &letter("3@pens.example", MEI, "Old news", "Hi"));
    desk.start_and_sync();
    let (spam, trash) = (Some((Place::Spam, true, 1)), Some((Place::Trash, true, 1)));
    assert_eq!(["Sale", "Old news"].map(|it| desk.about(it)), [spam, trash]);

    // What is caught later comes as well, and nobody hears of it.
    gmail.put(&[SPAM], &letter("4@new.example", ann, "Invitation", "Come"));
    gmail.put(&[SPAM], &letter("5@shop.example", shop, "Another sale", "Buy"));
    desk.refresh();
    desk.until("they are here", |desk| ["Invitation", "Another sale"].iter().all(|it| desk.about(it) == spam));
    assert_eq!(desk.told(), 0);

    // Taken out here, it is taken out there. Taken out there, it comes like any
    // other letter.
    desk.act(Change::Inbox, "Sale");
    desk.until_told();
    assert_eq!(gmail.subjects(SPAM), ["Invitation", "Another sale"]);
    desk.other.run(&format!("SELECT \"{SPAM}\""));
    desk.other.run("UID MOVE 2 \"INBOX\"");
    desk.refresh();
    desk.until("a stranger's letter has come", |desk| desk.about("Invitation") == Some((Place::Screener, true, 1)));
    assert_eq!(gmail.subjects("INBOX"), ["Friday", "Sale", "Invitation"]);

    // What the service has cleared is gone here too, whoever threw it away.
    desk.act(Change::Trash, "Friday");
    desk.until_told();
    desk.look_again();
    gmail.leave_out(&["Friday", "Another sale", "Old news"]);
    desk.refresh();
    desk.until("it is cleared", |desk| desk.threads().len() == 2);
    assert_eq!(desk.about("Sale"), Some((Place::Inbox, true, 1)));
}

#[test]
fn what_the_user_deletes_for_good_is_nowhere_at_gmail() {
    let (mut desk, gmail) = desk("emptied", Service::Gmail);
    gmail.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    let own = reply("2@lihua.example", "1@pens.example", "hua@lihua.example", "Re: Friday", "Yes");
    gmail.put(&["[Gmail]/Sent Mail"], &own);
    gmail.put(&["INBOX"], &letter("3@pens.example", MEI, "Sunday", "Hello"));
    gmail.put(&[TRASH], &letter("4@pens.example", MEI, "Old news", "Hi"));
    gmail.put(&[SPAM], &letter("5@shop.example", "Shop <ad@shop.example>", "Sale", "Buy"));
    desk.start_and_sync();
    // They throw one away and do not wait until Gmail knows.
    desk.act(Change::Trash, "Friday");
    desk.empty(Place::Trash);
    assert_eq!(["Friday", "Old news"].map(|it| desk.about(it)), [None, None]);
    desk.until_told();
    assert_eq!((gmail.subjects(TRASH), gmail.subjects(ALL_MAIL)), (vec![], vec!["Sunday".into()]));
    assert_eq!(gmail.subjects(SPAM), ["Sale"]);

    // What is thrown away later stays, and an answer to what is gone is a letter
    // like any other.
    desk.act(Change::Trash, "Sunday");
    desk.empty(Place::Spam);
    gmail.put(&["INBOX"], &reply("6@pens.example", "2@lihua.example", MEI, "Re: Friday", "Good"));
    desk.refresh();
    desk.until("it is here", |desk| desk.about("Re: Friday") == Some((Place::Inbox, true, 1)));
    desk.until_told();
    desk.look_again();
    assert_eq!((gmail.subjects(TRASH), gmail.subjects(SPAM)), (vec!["Sunday".into()], vec![]));
    assert_eq!((desk.threads().len(), desk.about("Sunday")), (2, Some((Place::Trash, false, 1))));
}

#[test]
fn what_the_user_deletes_for_good_goes_once_the_service_lets_it() {
    let (mut desk, yahoo) = desk("emptied-late", Service::Yahoo);
    yahoo.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    for mailbox in ["Trash", "Bulk"] {
        yahoo.put(&[mailbox], &letter("2@shop.example", "Shop <ad@shop.example>", "Sale", "Buy"));
    }
    desk.start_and_sync();
    // It does not even take the first one out of the inbox.
    yahoo.is_down(true);
    desk.act(Change::Trash, "Friday");
    desk.empty(Place::Trash);
    desk.empty(Place::Spam);
    desk.until("it is refused", |_| !yahoo.commands("UID MOVE").is_empty() && !yahoo.commands("UID STORE").is_empty());
    assert_eq!(desk.threads().len(), 0);
    desk.stop();

    // Then it does, and deletes one of the two copies of the other.
    yahoo.is_down(false);
    let service = yahoo.clone();
    yahoo.meanwhile("UID EXPUNGE", move || service.refuse("UID STORE"));
    desk.start();
    desk.until("there is one left", |_| [yahoo.subjects("Trash"), yahoo.subjects("Bulk")].concat() == ["Sale"]);
    desk.stop();
    desk.start();
    desk.until_told();
    desk.look_again();
    assert_eq!(["INBOX", "Trash", "Bulk"].map(|mailbox| yahoo.subjects(mailbox).len()), [0; 3]);
    assert_eq!((desk.threads().len(), desk.account().error), (0, None));
}

#[test]
fn a_message_gmail_cannot_hand_over_is_asked_for_again() {
    let (mut desk, gmail) = desk("damaged", Service::Gmail);
    gmail.put_broken("INBOX", &letter("1@pens.example", MEI, "Thursday", "Hello"));
    gmail.put(&["INBOX"], &letter("2@pens.example", MEI, "Friday", "Hello"));
    gmail.put_broken("INBOX", &letter("3@pens.example", MEI, "Saturday", "Hello"));
    gmail.put(&["INBOX"], &letter("4@pens.example", MEI, "Sunday", "Hello"));
    desk.start_and_sync();
    assert_eq!((desk.threads().len(), desk.account().error), (2, None));
    // Another connection finds only those two to ask for.
    desk.stop();
    desk.start_and_sync();
    assert_eq!((desk.threads().len(), desk.account().error), (2, None));
    gmail.mend();
    desk.refresh();
    let here = Some((Place::Inbox, true, 1));
    desk.until("they are here", |desk| ["Thursday", "Saturday"].iter().all(|it| desk.about(it) == here));

    // Refusing everything, the server is in trouble, and the user is told.
    gmail.is_down(true);
    gmail.put(&["INBOX"], &letter("5@pens.example", MEI, "Monday", "Hello"));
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
fn what_yahoo_has_cleared_of_its_spam_is_gone() {
    let (mut desk, yahoo) = desk("cleared", Service::Yahoo);
    let sales = ["One", "Two", "Three", "Four", "Five"];
    let caught = |subject: &str| {
        yahoo.put(&["Bulk"], &letter(&format!("{subject}@shop.example"), MEI, subject, "Buy"));
    };
    sales[..4].iter().for_each(|it| caught(it));
    desk.start_and_sync();
    assert_eq!(desk.threads().len(), 4);
    // However much there is, so that it may not show all of it.
    caught(sales[4]);
    yahoo.leave_out(&sales[..1]);
    desk.refresh();
    let here = Some((Place::Spam, true, 1));
    desk.until("the newest is here instead of the oldest", |desk| {
        sales.map(|it| desk.about(it)) == [None, here, here, here, here]
    });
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
fn what_the_user_deletes_for_good_is_nowhere_at_qq_mail() {
    let (mut desk, qq) = desk("emptied-qq", Service::QqMail);
    for (i, subject) in ["One", "Two", "Three", "Four"].iter().enumerate() {
        qq.put(&["Deleted Messages"], &letter(&format!("{i}@pens.example"), MEI, subject, "Hi"));
        qq.skip_uid("Deleted Messages");
    }
    desk.start_and_sync();
    // It has trouble at first, over another connection too.
    qq.is_down(true);
    desk.empty(Place::Trash);
    desk.until("it is refused", |_| !qq.commands("UID STORE").is_empty());
    desk.stop();
    desk.start();
    desk.until("the user is told", |desk| desk.trouble() == Some(ProblemKind::Refused));
    assert_eq!((desk.threads().len(), qq.subjects("Deleted Messages").len()), (0, 4));
    qq.leave_out(&["Two"]);
    qq.is_down(false);
    desk.refresh();
    desk.until("the others are gone", |_| qq.subjects("Deleted Messages") == ["Two"]);
    desk.until_told();
    assert_eq!((desk.threads().len(), desk.account().error), (0, None));

    // The one that it left out turns out to be there, and shows until it is
    // deleted too.
    qq.mend();
    desk.refresh();
    desk.until("it is here again", |desk| desk.about("Two").is_some());
    desk.empty(Place::Trash);
    desk.until_told();
    assert_eq!((qq.subjects("Deleted Messages"), desk.threads().len()), (vec![], 0));
}

#[test]
fn a_folder_of_qq_mails_is_a_place() {
    let (mut desk, qq) = desk("folder", Service::QqMail);
    let bills = "&UXZO1mWHTvZZOQ-/&U9F5aA-";
    qq.make(bills);
    put(&qq, &["One", "Two", "Three"]);
    desk.start_and_sync();
    assert_eq!(desk.account().folders, ["发票"]);
    desk.act_on(Change::File { folder: "发票".into(), new: false }, &["One", "Three"]);
    desk.until_told();
    assert_eq!((qq.subjects("INBOX"), qq.subjects(bills)), (vec!["Two".into()], vec!["One".into(), "Three".into()]));
    assert_eq!(qq.commands("CREATE"), Vec::<String>::new(), "which takes no archive");
    desk.act(Change::Inbox, "One");
    desk.until_told();
    assert_eq!(qq.subjects(bills), ["Three"]);
    let one = desk.thread("One").unwrap();
    assert_eq!((one.place, one.folders.len()), (Place::Inbox, 0));
}

#[test]
fn what_the_user_does_while_the_service_hears_of_something_is_told_next() {
    let (mut desk, qq) = desk("meanwhile", Service::QqMail);
    put(&qq, &["One", "Two", "Three"]);
    desk.start_and_sync();
    // A letter goes nowhere before the folder is there that it is to go into.
    qq.meanwhile("UID STORE", desk.deed(Change::File { folder: "发票".into(), new: true }, "Two"));
    desk.act(Change::Read, "One");
    desk.until_told();
    assert_eq!((qq.subjects("INBOX").len(), qq.subjects("&UXZO1mWHTvZZOQ-/&U9F5aA-")), (2, vec!["Two".into()]));
    assert_eq!(qq.commands("CREATE").len(), 1, "which takes no archive");

    // It may be the last thing they do before they close the app.
    let (deed, (done, is_done)) = (desk.deed(Change::Done, "Three"), mpsc::channel());
    qq.meanwhile("UID STORE", move || {
        deed();
        done.send(()).unwrap();
        thread::sleep(Duration::from_millis(100));
    });
    desk.act(Change::Unread, "One");
    is_done.recv().unwrap();
    desk.stop();
    assert_eq!(qq.subjects("INBOX"), ["One"]);
}

/// Which folder the service did not change as the user wanted, and why.
fn refused(desk: &Desk) -> Option<(String, ProblemKind)> {
    desk.events().into_iter().find_map(|event| match event {
        Event::FolderRefused { folder, error } => Some((folder, error.kind)),
        _ => None,
    })
}

#[test]
fn nothing_is_lost_with_a_folder_of_qq_mails() {
    let (mut desk, qq) = desk("lost", Service::QqMail);
    let (bills, archive) = ("&UXZO1mWHTvZZOQ-/&U9F5aA-", "&UXZO1mWHTvZZOQ-/Archive");
    put(&qq, &["One", "Two"]);
    desk.start_and_sync();
    desk.act(Change::File { folder: "发票".into(), new: true }, "One");
    desk.until_told();
    assert_eq!((qq.subjects("INBOX"), qq.subjects(bills)), (vec!["Two".into()], vec!["One".into()]));

    // It may have older letters in there and not say so.
    desk.delete("发票");
    desk.until("the user is told", |desk| refused(desk) == Some(("发票".into(), ProblemKind::HidesOld)));
    assert_eq!(
        (desk.account().folders, desk.thread("One").unwrap().folders),
        (vec!["发票".into()], vec!["发票".into()])
    );

    // Now it shows an old one. Another is counted, and not listed yet.
    qq.put(&["Sent Messages"], &aged(40, &letter("old@lihua.example", "hua@lihua.example", "Old", "Hi")));
    qq.put_hidden(bills, &letter("Three@pens.example", MEI, "Three", "Hi"));
    desk.delete("发票");
    desk.until("its letters leave", |_| qq.subjects(archive) == ["One"]);
    desk.look_again();
    assert_eq!((desk.account().folders, qq.commands("DELETE")), (vec![], vec![]));
    // It is moved after one look, and the folder goes after the next.
    qq.mend();
    desk.look_again();
    desk.look_again();
    desk.until_told();
    assert_eq!((qq.subjects(archive), qq.commands("DELETE").len()), (vec!["One".into(), "Three".into()], 1));
    assert_eq!(["One", "Three"].map(|it| desk.about(it).unwrap().0), [Place::Done; 2]);
}

#[test]
fn a_folder_may_take_the_name_that_another_had() {
    let (mut desk, yahoo) = desk("names", Service::Yahoo);
    ["Bills", "Notes", "Pens"].iter().for_each(|name| yahoo.make(name));
    yahoo.put(&["Bills"], &letter("1@pens.example", MEI, "Friday", "Hi"));
    yahoo.put(&["Notes"], &letter("2@pens.example", MEI, "Saturday", "Hi"));
    desk.start_and_sync();
    desk.stop();
    // By their names, each of these comes before what makes room for it.
    desk.rename("Notes", "Old");
    desk.rename("Bills", "Notes");
    desk.delete("Pens");
    desk.make("Pens");
    desk.start_and_sync();
    desk.look_again();
    desk.until_told();
    assert_eq!((yahoo.subjects("Notes"), yahoo.subjects("Old")), (vec!["Friday".into()], vec!["Saturday".into()]));
    assert_eq!((desk.account().folders, refused(&desk)), (["Notes", "Old", "Pens"].map(str::to_owned).into(), None));
}

#[test]
fn a_folder_that_does_not_open_holds_up_nothing() {
    let (mut desk, yahoo) = desk("closed", Service::Yahoo);
    yahoo.make("Shared/Office");
    put(&yahoo, &["Friday"]);
    desk.start_and_sync();
    desk.act(Change::Done, "Friday");
    desk.until_told();
    assert_eq!((yahoo.subjects("Archive"), desk.account().error), (vec!["Friday".into()], None));
}

#[test]
fn a_folder_that_yahoo_refuses_is_what_it_was() {
    let (mut desk, yahoo) = desk("refused", Service::Yahoo);
    yahoo.make("Bills");
    yahoo.put(&["Bills"], &letter("1@pens.example", MEI, "Friday", "Hi"));
    desk.start_and_sync();
    // Another client was faster.
    yahoo.make("Notes");
    desk.rename("Bills", "Notes");
    desk.until("the user is told", |desk| refused(desk) == Some(("Notes".into(), ProblemKind::Refused)));
    assert_eq!(desk.account().folders, ["Bills", "Notes"]);
    assert_eq!(desk.thread("Friday").unwrap().folders, ["Bills"]);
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
    desk.look_again();
    assert_eq!((desk.threads().len(), desk.told()), (2, 0));
    // What the user does meanwhile does not wait for it.
    desk.act(Change::Done, "Friday");
    desk.until_told();
    assert_eq!(desk.about("Saturday"), Some((Place::Inbox, true, 1)));

    qq.mend();
    desk.refresh();
    desk.until("it is here", |desk| desk.about("Sunday") == Some((Place::Inbox, true, 1)));
    desk.until("the user hears of it", |desk| desk.told() == 1);

    // Nor is anything gone that it only counts.
    qq.hide();
    desk.look_again();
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

    // But of its spam nothing is lost when it turns out to be there.
    let caught = Some((Place::Spam, true, 1));
    let sales = ["Sale", "Another sale", "Last sale"];
    for (id, about) in sales.iter().enumerate() {
        qq.put(&["Junk"], &letter(&format!("{id}@shop.example"), MEI, about, "Buy"));
    }
    desk.refresh();
    desk.until("they were caught and read", |desk| {
        sales.map(|it| desk.about(it)) == [caught; 3] && desk.account().reaches.is_none()
    });
    desk.stop();
    desk.act(Change::Trash, "Last sale");
    qq.leave_out(&sales);
    desk.start_and_sync();
    let thrown = Some((Place::Trash, false, 1));
    assert_eq!(sales.map(|it| desk.about(it)), [None, None, thrown], "the user has said where that one goes");

    qq.mend();
    desk.refresh();
    desk.until("the new one is here", |desk| {
        desk.about("Five") == here && sales.map(|it| desk.about(it)) == [caught, caught, thrown]
    });
    desk.until_told();
    assert_eq!(qq.subjects("Deleted Messages"), ["Four", "Last sale"]);
    qq.leave_out(&["Last sale"]);
    desk.refresh();
    desk.until("it is cleared", |desk| desk.about("Last sale").is_none());
    assert_eq!(qq.subjects("INBOX"), ["Three", "Five", "Six"]);
    assert_eq!(qq.subjects("&UXZO1mWHTvZZOQ-/Archive"), ["One", "Two"]);
    assert_eq!((desk.about("Three"), desk.told()), (here, 2));
}

#[test]
fn a_draft_at_qq_mail_goes_by_its_message_id() {
    let (mut desk, qq) = desk("drafts-qq", Service::QqMail);
    desk.start_and_sync();
    let is_one = |desk: &mut Desk| {
        let copies = desk.store.copies(&desk.account.id).unwrap();
        copies.len() == 1 && copies[0].uid.is_some() && desk.store.drafts().unwrap().len() == 1
    };
    let draft = desk.write(None, "Walls", "Which colour?");
    desk.until("it is found there", is_one);
    let draft = desk.write(Some(&draft), "The walls", "Which colour?");
    desk.until("there is one", |desk| qq.subjects("Drafts") == ["The walls"] && is_one(desk));

    // What is not listed for a while is not gone.
    qq.leave_out(&["The walls"]);
    desk.look_again();
    assert!(is_one(&mut desk));
    qq.mend();
    desk.look_again();
    assert!(is_one(&mut desk));

    // It is asked once to take what it does not want.
    let appended = qq.commands("APPEND").len();
    qq.is_down(true);
    desk.write(Some(&draft), "Our walls", "Which colour?");
    desk.until("it is asked", |_| qq.commands("APPEND").len() > appended);
    let said = qq.commands("").len();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(qq.commands("").len() < said + 10, "it is asked again and again");
    assert_eq!((qq.subjects("Drafts"), desk.trouble()), (vec!["The walls".into()], None));
    qq.is_down(false);
    desk.stop();
    desk.start();
    desk.until("it is there after all", |desk| qq.subjects("Drafts") == ["Our walls"] && is_one(desk));
}

#[test]
fn what_qq_mail_has_cleared_is_gone_once_it_is_old() {
    let (mut desk, qq) = desk("cleared-qq", Service::QqMail);
    qq.put(&["INBOX"], &aged(40, &letter("old@pens.example", MEI, "Old", "Hi")));
    put(&qq, &["New", "Stays"]);
    desk.start_and_sync();
    desk.act(Change::Trash, "Old");
    desk.act(Change::Trash, "New");
    desk.until_told();
    let look = |desk: &mut Desk| {
        desk.look_again();
        ["Old", "New"].map(|it| desk.about(it).map(|(place, ..)| place))
    };

    // They are counted before they are listed.
    qq.hide();
    assert_eq!(look(&mut desk), [Some(Place::Trash); 2]);
    qq.mend();
    assert_eq!(look(&mut desk), [Some(Place::Trash); 2]);
    // One that has just come may only be left out for a while.
    qq.leave_out(&["Old", "New"]);
    assert_eq!(look(&mut desk), [None, Some(Place::Trash)]);
}

#[test]
fn what_a_list_leaves_out_comes_later() {
    for (test, service) in [("gap-qq", Service::QqMail), ("gap-gmail", Service::Gmail)] {
        let (mut desk, imap) = desk(test, service);
        put(&imap, &["One"]);
        imap.put_hidden("INBOX", &letter("Two@pens.example", MEI, "Two", "Hi"));
        put(&imap, &["Three"]);
        imap.put_broken("INBOX", &letter("Four@pens.example", MEI, "Four", "Hi"));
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
        let hosts = Hosts { username: "hua".into(), imap: imap.clone(), smtp: smtp.clone(), keeps_sent: false };
        let problem = try_out(hosts, PASSWORD).unwrap_err();
        assert!(problem.kind == ProblemKind::Insecure && problem.text.starts_with(side), "{problem:?}");
    }
}

#[test]
fn qq_mail_renames_what_is_sent() {
    let (mut desk, qq) = desk("renamed", Service::QqMail);
    qq.put(&["INBOX"], &letter("1@pens.example", MEI, "Friday", "Hello"));
    desk.start_and_sync();
    let draft = desk.send("mei@pens.example", "Saturday", "Or Saturday?");
    desk.until_sent(&draft);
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
