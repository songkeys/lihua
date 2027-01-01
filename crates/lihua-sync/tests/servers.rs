//! Lihua against a real mail server, next to another client of the same user.
//!
//! Without a server these tests do nothing. Name one that runs on this
//! machine, better two, since they differ in what they can do:
//!
//!     java -Dgreenmail.setup.test.smtp -Dgreenmail.setup.test.imap -Dgreenmail.auth.disabled \
//!         -jar greenmail-standalone.jar
//!     LIHUA_TEST_IMAP=127.0.0.1:3143 LIHUA_TEST_SMTP=127.0.0.1:3025 cargo test -p lihua-sync
//!
//!     docker run --rm -p 127.0.0.1:3143:3143 \
//!         -v ./crates/lihua-sync/tests/dovecot.conf:/etc/dovecot/dovecot.conf:ro dovecot/dovecot
//!     LIHUA_TEST_IMAP=127.0.0.1:3143 cargo test -p lihua-sync
//!
//! Every test makes a user of its own, so the server has to let in whoever
//! comes with the password `letters`.

mod support;

use std::{
    sync::mpsc::channel,
    thread::sleep,
    time::{Duration, Instant},
};

use lihua_core::{
    Draft, DraftKind, DraftState, Event, Held, Place, ProblemKind, Role,
    store::{Actor, Change, Command, Search},
};
use lihua_sync::{Error, Machine, download, flush, search, visit};
use support::{
    Client, Desk, MEI, Manner, PASSWORD, Wire, aged, change, id_of, imap_server, letter, letter_of, order, post, reply,
    try_out, undo_send,
};

/// A user with one conversation in the inbox, from someone they know.
fn desk_with(test: &str, subject: &str) -> Option<Desk> {
    let mut desk = Desk::new(test)?;
    desk.other.append("INBOX", "", &letter("first@pens.example", MEI, subject, "Hello"));
    Some(desk)
}

#[test]
fn the_first_sync_brings_what_matters() {
    let Some(mut desk) = Desk::new("first") else { return };
    let (sent, archive, trash) = (
        desk.other.mailbox_or_new("Sent"),
        desk.other.mailbox_or_new("Archive"),
        desk.other.mailbox("Deleted").or_else(|| desk.other.mailbox("Trash")),
    );
    for i in 0..230 {
        let seen = if i % 2 == 0 { "\\Seen" } else { "" };
        desk.other.append("INBOX", seen, &letter(&format!("{i}@pens.example"), MEI, &format!("Letter {i}"), "Hi"));
    }
    desk.other.append("INBOX", "\\Draft", &letter("draft@pens.example", MEI, "A draft", "Hi"));
    let own = "Li Hua <hua@lihua.example>";
    desk.other.append(&sent, "\\Seen", &reply("answer@lihua.example", "7@pens.example", own, "Re: Letter 7", "Yes"));
    desk.other.append(&archive, "\\Seen", &letter("put-away@pens.example", MEI, "Put away", "Hi"));
    let long_ago = "\"01-Feb-2020 10:00:00 +0000\" ";
    desk.other.append_at(&archive, "\\Seen", long_ago, &letter("old@pens.example", MEI, "Long ago", "Hi"));
    if let Some(trash) = &trash {
        desk.other.append(trash, "", &letter("thrown@pens.example", MEI, "Thrown away", "Hi"));
    }

    let start = Instant::now();
    desk.start_and_sync();
    eprintln!("233 messages in {:?}", start.elapsed());
    assert_eq!(desk.about("Letter 0"), Some((Place::Inbox, false, 1)));
    assert_eq!(desk.about("Letter 7"), Some((Place::Inbox, true, 2)), "with the answer from Sent");
    assert_eq!(desk.about("Put away"), Some((Place::Done, false, 1)));
    assert_eq!(desk.about("Long ago"), Some((Place::Done, false, 1)));
    assert_eq!(desk.about("Thrown away"), trash.as_ref().map(|_| (Place::Trash, true, 1)));
    assert_eq!(desk.about("A draft"), None);
    assert_eq!(desk.threads().len(), 232 + usize::from(trash.is_some()));

    let events = desk.events();
    let progress: Vec<(u32, u32)> = events
        .iter()
        .filter_map(|event| match event {
            Event::Progress { done, total, .. } => Some((*done, *total)),
            _ => None,
        })
        .collect();
    assert!(progress.len() >= 3 && progress.is_sorted(), "{progress:?}");
    assert!(progress.last().is_some_and(|(done, total)| done == total), "{progress:?}");
    assert_eq!(desk.told(), 0, "none of it is news");
    let unread = desk.other.uids("INBOX", "UNSEEN").len();
    assert_eq!(unread, 116, "downloading marks nothing as read");
}

#[test]
fn new_mail_comes_by_itself() {
    let Some(mut desk) = desk_with("new", "Friday") else { return };
    desk.start_and_sync();
    let idles = desk.other.run("CAPABILITY")[0].contains("IDLE");
    // Give it the moment it takes to start waiting.
    sleep(Duration::from_millis(500));
    let start = Instant::now();
    desk.other.append("INBOX", "", &letter("2@pens.example", MEI, "Saturday", "Or Saturday?"));
    if !idles {
        eprintln!("this server does not push: asking");
        desk.refresh();
    }
    desk.until("the letter is here", |desk| desk.about("Saturday").is_some());
    eprintln!("a new letter took {:?}", start.elapsed());
    assert_eq!(desk.about("Saturday"), Some((Place::Inbox, true, 1)));
    desk.until("the user hears of it", |desk| desk.told() == 1);
    assert_eq!(desk.other.uids("INBOX", "UNSEEN").len(), 2);

    // Someone nobody knows waits in the screener. Whoever is told of people alone hears of the first letter only.
    change(&mut desk.store, &desk.account.id, "notify", "people");
    for (id, subject) in [("3@strange.example", "An offer"), ("4@strange.example", "A better offer")] {
        desk.other.append("INBOX", "", &letter(id, "x@strange.example", subject, "Only today"));
        desk.refresh();
        desk.until("the stranger's letter is here", |desk| desk.about(subject).is_some());
        assert_eq!(desk.about(subject).unwrap().0, Place::Screener);
        desk.until("the user hears of the stranger", |desk| desk.told() == 2);
    }
}

#[test]
fn a_reply_brings_a_done_conversation_back() {
    let Some(mut desk) = desk_with("reply", "Friday") else { return };
    desk.start_and_sync();
    desk.act(Change::Done, "Friday");
    desk.until_told();
    assert_eq!(desk.other.count("INBOX", "Friday"), 0);

    desk.other.append("INBOX", "", &reply("2@pens.example", "first@pens.example", MEI, "Re: Friday", "Well?"));
    desk.refresh();
    desk.until("the conversation is back", |desk| desk.about("Friday") == Some((Place::Inbox, true, 2)));

    // Done with all of it, only the new message has to move.
    desk.act(Change::Done, "Friday");
    desk.until_told();
    let archive = desk.other.mailbox("Archive").unwrap();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&archive, "Friday")), (0, 2));
    assert_eq!(desk.about("Friday"), Some((Place::Done, false, 2)));
}

#[test]
fn what_was_done_last_is_told_before_the_app_closes() {
    let Some(mut desk) = desk_with("closing", "Friday") else { return };
    desk.start_and_sync();
    desk.act(Change::Done, "Friday");
    desk.stop();
    assert_eq!(desk.other.count("INBOX", "Friday"), 0);
}

#[test]
fn done_and_undone() {
    let Some(mut desk) = desk_with("undo", "Friday") else { return };
    desk.start_and_sync();
    desk.stop();
    // Undone before the server heard of it, nothing has to happen there.
    let before = desk.other.uids("INBOX", "ALL");
    let done = desk.act(Change::Done, "Friday");
    desk.undo(&done);
    assert!(desk.store.wants(&desk.account.id).unwrap().is_empty());
    desk.start_and_sync();
    assert_eq!(desk.other.uids("INBOX", "ALL"), before);

    // Undone after, it comes back from the archive.
    let start = Instant::now();
    let done = desk.act(Change::Done, "Friday");
    desk.until_told();
    eprintln!("archiving took {:?}", start.elapsed());
    let archive = desk.other.mailbox("Archive").unwrap();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&archive, "Friday")), (0, 1));
    assert!(desk.other.uids(&archive, "UNSEEN").is_empty(), "done is read");
    desk.undo(&done);
    desk.until_told();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&archive, "Friday")), (1, 0));
    assert_eq!(desk.other.uids("INBOX", "UNSEEN").len(), 1);
    assert_eq!(desk.about("Friday"), Some((Place::Inbox, true, 1)));

    // And both once more without a pause for the server.
    let done = desk.act(Change::Done, "Friday");
    desk.undo(&done);
    desk.act(Change::Done, "Friday");
    desk.until_told();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&archive, "Friday")), (0, 1));
    assert_eq!(desk.about("Friday"), Some((Place::Done, false, 1)));
}

#[test]
fn mail_goes_to_trash_and_spam_and_comes_back() {
    let Some(mut desk) = desk_with("trash", "Friday") else { return };
    let sale = aged(40, &letter("ad@shop.example", "Shop <ad@shop.example>", "Sale", "Buy"));
    desk.other.append("INBOX", "", &sale);
    // What another client has marked as deleted is not Lihua's to remove.
    desk.other.append("INBOX", "\\Deleted", &letter("marked@pens.example", MEI, "Marked", "Hi"));
    desk.start_and_sync();
    assert_eq!(desk.about("Marked"), None);
    let thrown = desk.act(Change::Trash, "Friday");
    desk.act(Change::Spam, "Sale");
    desk.until_told();
    let trash = desk.other.mailbox("Trash").or_else(|| desk.other.mailbox("Deleted")).unwrap();
    let junk = desk.other.mailbox("Junk").unwrap();
    assert_eq!((desk.other.count(&trash, "Friday"), desk.other.count(&junk, "Sale")), (1, 1));
    assert!(desk.other.uids("INBOX", "UNDELETED").is_empty());
    assert_eq!(desk.other.uids("INBOX", "SUBJECT Marked").len(), 1);

    desk.undo(&thrown);
    desk.until_told();
    assert_eq!((desk.other.count(&trash, "Friday"), desk.other.count("INBOX", "Friday")), (0, 1));
    // Looking at everything again changes nothing.
    desk.look_again();
    assert_eq!(desk.about("Friday"), Some((Place::Inbox, true, 1)));
    assert_eq!(desk.about("Sale").unwrap().0, Place::Spam);

    // What the server has cleared is gone here too, though the marked letter is
    // now the oldest in the inbox.
    let uid = desk.other.uids(&junk, "ALL")[0];
    desk.other.run(&format!("UID STORE {uid} +FLAGS (\\Deleted)"));
    desk.other.run("EXPUNGE");
    desk.refresh();
    desk.until("it is gone", |desk| desk.about("Sale").is_none());
}

#[test]
fn what_the_user_deletes_for_good_is_nowhere() {
    let Some(mut desk) = desk_with("emptied", "Friday") else { return };
    let trash = desk.other.mailbox("Deleted").unwrap_or_else(|| desk.other.mailbox_or_new("Trash"));
    desk.other.append(&trash, "\\Seen", &aged(40, &letter("old@pens.example", MEI, "Old news", "Hi")));
    let own = reply("own@lihua.example", "first@pens.example", "hua@lihua.example", "Re: Friday", "Yes");
    let sent = desk.other.mailbox_or_new("Sent");
    desk.other.append(&sent, "\\Seen", &own);
    desk.start_and_sync();
    desk.act(Change::Trash, "Friday");
    desk.empty(Place::Trash);
    assert_eq!(["Friday", "Old news"].map(|it| desk.about(it)), [None, None]);
    // What the user wrote stays among what they sent.
    desk.until("the server has deleted the others", |desk| desk.other.uids(&trash, "ALL").is_empty());
    desk.until("what is left shows", |desk| desk.about("Re: Friday") == Some((Place::Done, false, 1)));
    desk.until_told();
    desk.look_again();
    assert_eq!((desk.other.uids(&sent, "ALL").len(), desk.other.uids("INBOX", "ALL").len()), (1, 0));
    assert_eq!((desk.threads().len(), desk.account().error), (1, None));
}

#[test]
fn another_client_archives_and_brings_back() {
    let Some(mut desk) = desk_with("elsewhere", "Friday") else { return };
    let archive = desk.other.mailbox_or_new("Archive");
    desk.start_and_sync();
    let id = desk.thread("Friday").unwrap().id;
    desk.other.relocate("Friday", "INBOX", &archive);
    desk.refresh();
    desk.until("it is done here too", |desk| desk.about("Friday").unwrap().0 == Place::Done);
    // It was recognised in the archive, not taken for another message.
    let message = desk.store.messages(&id).unwrap().remove(0);
    let at = |desk: &Desk| desk.store.locations(&message.id).unwrap().into_iter().map(|l| l.role).collect::<Vec<_>>();
    assert_eq!((at(&desk), desk.threads().len()), (vec![Role::Archive], 1));

    desk.other.relocate("Friday", &archive, "INBOX");
    desk.refresh();
    desk.until("it is back", |desk| desk.about("Friday") == Some((Place::Inbox, true, 1)));
    desk.until("it is where it was", |desk| at(desk) == [Role::Inbox]);
    assert_eq!(desk.told(), 0, "it is no new mail");

    // Deleted elsewhere for good, it is nothing to look at any more.
    let uid = desk.other.uids("INBOX", "ALL")[0];
    desk.other.run(&format!("UID STORE {uid} +FLAGS (\\Deleted)"));
    desk.other.run("EXPUNGE");
    desk.refresh();
    desk.until("it is out of the inbox", |desk| desk.about("Friday").unwrap().0 == Place::Done);
}

#[test]
fn a_change_finds_what_was_moved_meanwhile() {
    let Some(mut desk) = desk_with("meanwhile", "Friday") else { return };
    let trash = desk.other.mailbox_or_new("Trash");
    desk.start_and_sync();
    let done = desk.act(Change::Done, "Friday");
    desk.until_told();
    desk.stop();
    // Thrown away on another device, and brought back on this one.
    let archive = desk.other.mailbox("Archive").unwrap();
    desk.other.relocate("Friday", &archive, &trash);
    desk.undo(&done);
    desk.start_and_sync();
    desk.until_told();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&trash, "Friday")), (1, 0));
    assert_eq!(desk.about("Friday"), Some((Place::Inbox, true, 1)));
}

#[test]
fn what_is_read_is_read_everywhere() {
    let Some(mut desk) = desk_with("read", "Friday") else { return };
    desk.start_and_sync();
    desk.act(Change::Read, "Friday");
    desk.until_told();
    assert!(desk.other.uids("INBOX", "UNSEEN").is_empty());
    desk.act(Change::Unread, "Friday");
    desk.until_told();
    let unseen = desk.other.uids("INBOX", "UNSEEN");
    assert_eq!(unseen.len(), 1);

    let uid = unseen[0];
    for (sign, unread) in [('+', false), ('-', true)] {
        desk.other.run(&format!("UID STORE {uid} {sign}FLAGS (\\Seen)"));
        desk.refresh();
        desk.until("the flag is known here", |desk| desk.about("Friday") == Some((Place::Inbox, unread, 1)));
    }

    // Changed on both sides, the user of this machine wins.
    desk.stop();
    desk.act(Change::Read, "Friday");
    desk.act(Change::Unread, "Friday");
    desk.act(Change::Read, "Friday");
    desk.start_and_sync();
    desk.until_told();
    assert_eq!((desk.other.uids("INBOX", "UNSEEN").len(), desk.about("Friday").unwrap().1), (0, false));

    // A pin goes both ways as well, and stays with a letter that moves.
    desk.act(Change::Pin, "Friday");
    desk.act(Change::Done, "Friday");
    desk.until_told();
    let archive = desk.other.mailbox("Archive").unwrap();
    let uid = desk.other.uids(&archive, "FLAGGED")[0];
    desk.other.run(&format!("UID STORE {uid} -FLAGS (\\Flagged)"));
    desk.refresh();
    desk.until("it is not pinned any more", |desk| !desk.thread("Friday").unwrap().pinned);
}

#[test]
fn a_folder_is_the_same_everywhere() {
    let Some(mut desk) = desk_with("folders", "Friday") else { return };
    let bills = desk.other.mailbox_or_new("Bills");
    desk.start_and_sync();
    let is = |desk: &Desk| desk.thread("Friday").map(|it| (it.place, it.folders)).unwrap();
    assert_eq!((desk.account().folders, is(&desk)), (vec!["Bills".to_owned()], (Place::Inbox, vec![])));
    desk.act(Change::File { folder: "Bills".into(), new: false }, "Friday");
    desk.until_told();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&bills, "Friday")), (0, 1));

    // Another client makes a folder and takes the letter there.
    let notes = desk.other.mailbox_or_new("Notes");
    desk.other.relocate("Friday", &bills, &notes);
    desk.refresh();
    desk.until("it is there here too", |desk| is(desk) == (Place::Done, vec!["Notes".to_owned()]));
    desk.act(Change::Inbox, "Friday");
    desk.until_told();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&notes, "Friday")), (1, 0));
    assert_eq!(is(&desk), (Place::Inbox, vec![]));
}

#[test]
fn a_folder_is_the_users_to_change() {
    let Some(mut desk) = desk_with("own-folder", "Friday") else { return };
    desk.start_and_sync();
    let is = |desk: &Desk| desk.thread("Friday").map(|it| (it.place, it.folders)).unwrap();
    desk.act(Change::File { folder: "发票 & Co".into(), new: true }, "Friday");
    desk.until_told();
    let there = desk.other.mailbox("&U9F5aA-").unwrap();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&there, "Friday")), (0, 1));

    // It takes the last of its names, and those that are in it go along.
    desk.rename("发票 & Co", "Ink");
    desk.rename("Ink", "Notes");
    desk.make("Notes/Old");
    desk.until_told();
    desk.rename("Notes", "Pens");
    desk.until_told();
    let (there, inner) = (desk.other.mailbox("Pens").unwrap(), desk.other.mailbox("Old").unwrap());
    assert!(inner.starts_with(&there) && desk.other.count(&there, "Friday") == 1, "{inner} in {there}");
    desk.look_again();
    assert_eq!(is(&desk), (Place::Done, vec!["Pens".to_owned()]));
    assert_eq!(desk.account().folders, ["Pens", "Pens/Old"]);

    // Offline, what is in it was changed before it was.
    desk.make("Pens/Empty");
    desk.until_told();
    desk.stop();
    desk.rename("Pens/Old", "Pens/New");
    desk.delete("Pens/Empty");
    desk.rename("Pens", "Ink");
    desk.start_and_sync();
    desk.until_told();
    desk.look_again();
    assert_eq!(desk.account().folders, ["Ink", "Ink/New"]);

    // It goes, and what is in it stays: the letter, and the other folder.
    desk.delete("Ink");
    desk.until("its letter leaves", |desk| {
        let archive = desk.other.mailbox("Archive");
        archive.is_some_and(|archive| desk.other.count(&archive, "Friday") == 1)
    });
    desk.look_again();
    desk.until_told();
    assert_eq!(is(&desk), (Place::Done, vec![]));
    assert_eq!(desk.account().folders, ["Ink/New"]);
}

#[test]
fn a_draft_is_the_same_everywhere() {
    let Some(mut desk) = desk_with("drafts", "Friday") else { return };
    let there = desk.other.mailbox_or_new("Drafts");
    let hua = "Li Hua <hua@lihua.example>";
    let begun = |id: &str, body: &str| {
        reply(
            id,
            "first@pens.example",
            hua,
            "Re: Friday",
            &format!("{body}\r\n\r\nOn 21 Dec 2026, Mei wrote:\r\n> Hello"),
        )
    };
    desk.other.append(&there, "\\Draft \\Seen", &begun("begun@lihua.example", "At noon?"));
    desk.start_and_sync();
    let draft = desk.store.drafts().unwrap().remove(0);
    assert_eq!((draft.kind, &*draft.subject, &*draft.body), (DraftKind::Reply, "Re: Friday", "At noon?"));
    assert_eq!(draft.thread_id, desk.thread("Friday").map(|thread| thread.id));

    // The user goes on with it here, and then in another mail program. Each time
    // there is one, as it is now.
    let is_there = |desk: &mut Desk, words: &str| {
        let all = desk.other.uids(&there, "UNDELETED");
        all.len() == 1 && all == desk.other.uids(&there, &format!("UNDELETED BODY \"{words}\""))
    };
    desk.write(Some(&draft), "Re: Friday", "At one?");
    desk.until("it is there as well", |desk| is_there(desk, "At one"));
    assert!(is_there(&mut desk, "Hello"), "with what it answers");
    desk.until("the old one is forgotten", |desk| desk.store.copies(&desk.account.id).unwrap().len() == 1);
    let copy = desk.store.copies(&desk.account.id).unwrap().remove(0);
    desk.other.append(&there, "\\Draft \\Seen", &begun(&copy.rfc_id, "At two?"));
    desk.other.delete(&there, "At one");
    desk.refresh();
    desk.until("it is here as well", |desk| desk.store.drafts().unwrap()[0].body == "At two?");
    let drafts = desk.store.drafts().unwrap();
    assert_eq!((drafts.len(), &*drafts[0].id), (1, &*draft.id));

    // It goes in both places, wherever it is sent or thrown away.
    desk.other.delete(&there, "At two");
    desk.refresh();
    desk.until("it is gone here", |desk| desk.store.drafts().unwrap().is_empty());
    let draft = desk.write(None, "Saturday", "Or Saturday?");
    desk.until("it is there", |desk| is_there(desk, "Or Saturday"));
    undo_send(&mut desk.store, 0);
    post(&mut desk.store, &draft.id, None);
    desk.until_sent(&draft.id);
    desk.until("it is gone there", |desk| desk.other.uids(&there, "UNDELETED").is_empty());

    // Whoever closes the app may go on with it elsewhere at once.
    let letter = Command::Write {
        over: None,
        write: letter_of(&desk.account(), "mei@pens.example", "Sunday", "Then Sunday", vec![]),
        reason: None,
    };
    order::<Draft>(&mut desk.store, letter);
    desk.stop();
    assert!(is_there(&mut desk, "Then Sunday"));
}

#[test]
fn a_mailbox_that_was_numbered_anew_is_read_anew() {
    let Some(mut desk) = desk_with("renumbered", "Friday") else { return };
    let archive = desk.other.mailbox_or_new("Archive");
    let (one, two) = (letter("1@pens.example", MEI, "One", "1"), letter("2@pens.example", MEI, "Two", "2"));
    desk.other.append(&archive, "\\Seen", &one);
    desk.other.append(&archive, "\\Seen", &two);
    desk.start_and_sync();
    desk.stop();
    let known = desk.threads().len();

    // The archive is made anew with its mail in another order, and the store
    // is made to believe that of the inbox.
    desk.other.run("SELECT INBOX");
    desk.other.run(&format!("DELETE \"{archive}\""));
    // Some servers number by the second.
    sleep(Duration::from_millis(1100));
    if desk.other.mailbox(&archive).is_none() {
        desk.other.run(&format!("CREATE \"{archive}\""));
    }
    desk.other.append(&archive, "", &two);
    desk.other.append(&archive, "\\Seen", &one);
    let mailboxes = desk.store.mailboxes(&desk.account.id).unwrap();
    let mut inbox = mailboxes.into_iter().find(|m| m.role == Role::Inbox).unwrap();
    inbox.uid_validity = inbox.uid_validity.map(|known| known - 1);
    desk.store.mailbox_read(&inbox).unwrap();
    // A change that was on its way when it happened finds its message.
    desk.act(Change::Done, "Friday");

    desk.start_and_sync();
    desk.until_told();
    assert_eq!(desk.threads().len(), known, "nothing twice");
    assert_eq!(desk.about("Two"), Some((Place::Done, true, 1)), "unread as it is there now");
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count(&archive, "Friday")), (0, 1));
    assert_eq!(desk.told(), 0);
}

#[test]
fn a_broken_connection_is_made_again() {
    let Some(server) = imap_server() else { return };
    let wire = Wire::to(server);
    let mut desk = Desk::through("broken", wire.at, server);
    desk.other.append("INBOX", "", &letter("first@pens.example", MEI, "Friday", "Hello"));
    desk.start_and_sync();
    wire.cut();
    desk.other.append("INBOX", "", &letter("2@pens.example", MEI, "Saturday", "Or Saturday?"));
    desk.act(Change::Done, "Friday");
    desk.until("the user is told", |desk| desk.account().error.is_some());
    eprintln!("{}", desk.account().error.unwrap().text);
    wire.mend();
    desk.refresh();
    desk.until("all is well", |desk| desk.account().error.is_none() && desk.about("Saturday").is_some());
    desk.until_told();
    assert_eq!((desk.other.count("INBOX", "Friday"), desk.other.count("INBOX", "Saturday")), (0, 1));
}

#[test]
fn a_wrong_password_is_said_and_corrected() {
    let Some(mut desk) = desk_with("password", "Friday") else { return };
    try_out(desk.hosts(), PASSWORD).unwrap();
    desk.smtp.is(Manner::LetsNobodyIn);
    let refused = try_out(desk.hosts(), PASSWORD).unwrap_err();
    assert!(refused.kind == ProblemKind::Password && refused.text.starts_with("outgoing"), "{refused:?}");
    // It is tried once, however many letters are to leave.
    let logins = desk.smtp.logins();
    let letters = ["Saturday", "Sunday"].map(|day| desk.send("mei@pens.example", day, "Hello"));
    assert!(flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap());
    assert_eq!(letters.map(|it| desk.sending(&it)), [(DraftState::Failed, Some(ProblemKind::Password)); 2]);
    assert_eq!(desk.smtp.logins(), logins + 1);
    desk.smtp.is(Manner::Takes);
    if try_out(desk.hosts(), "wrong").is_ok() {
        eprintln!("skipped: this server takes any password");
        return;
    }
    let refused = try_out(desk.hosts(), "wrong").unwrap_err();
    assert!(refused.kind == ProblemKind::Password && refused.text.starts_with("incoming"), "{refused:?}");
    eprintln!("{}", refused.text);

    desk.password("wrong");
    desk.start();
    desk.until("the user is told", |desk| desk.trouble() == Some(ProblemKind::Password));
    desk.password(PASSWORD);
    desk.refresh();
    desk.until("mail comes", |desk| desk.about("Friday").is_some() && desk.account().error.is_none());
}

#[test]
fn a_large_message_comes_in_two_parts() {
    let Some(mut desk) = Desk::new("large") else { return };
    let line = format!("{}\r\n", "QUJD".repeat(19));
    let file = line.repeat(20_000);
    let raw = format!(
        "From: {MEI}\r\nMessage-ID: <large@pens.example>\r\nSubject: Photos\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\n\r\nLook\r\n--x\r\nContent-Type: image/jpeg; name=cat.jpg\r\n\
         Content-Disposition: attachment; filename=cat.jpg\r\nContent-Transfer-Encoding: base64\r\n\r\n{file}--x--\r\n"
    );
    desk.other.append("INBOX", "", &raw);
    // This one has no Message-ID, and is known by what is in it.
    desk.other.append("INBOX", "", &raw.replace("Message-ID: <large@pens.example>\r\n", "").replace("Photos", "More"));
    desk.start_and_sync();
    for subject in ["Photos", "More"] {
        let thread = desk.thread(subject).unwrap().id;
        let message = desk.store.messages(&thread).unwrap().remove(0);
        assert!(message.held == Held::Beginning && message.text.contains("Look"));
        assert_eq!(message.attachments[0].path, None);
        download(desk.dir(), &Machine::Own, std::slice::from_ref(&message.id)).unwrap();
        let messages = desk.store.messages(&thread).unwrap();
        assert_eq!((messages.len(), messages[0].held), (1, Held::Whole));
        let path = messages[0].attachments[0].path.clone().unwrap();
        assert_eq!(std::fs::metadata(path).unwrap().len(), 20_000 * 57);
    }
    assert_eq!(desk.other.uids("INBOX", "UNSEEN").len(), 2);
}

#[test]
fn a_mail_server_looks_through_old_letters() {
    let Some(mut desk) = Desk::new("asked") else { return };
    desk.serve(30);
    let archive = desk.other.mailbox_or_new("Archive");
    for (mailbox, subject, says) in [
        ("INBOX", "Ink", "Vermilion, two bottles"),
        ("INBOX", "Tea", "Jasmine, two tins"),
        (&archive, "Seal", "两瓶朱砂都寄到了"),
        (&archive, "Vermilion", "See the file"),
    ] {
        let headers = "MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\nSubject:";
        let raw = letter(&format!("{subject}@pens.example"), MEI, subject, says).replacen("Subject:", headers, 1);
        let raw = raw.replacen("hua@lihua.example", &desk.account().email, 1);
        desk.other.append_at(mailbox, "", "\"01-Feb-2020 10:00:00 +0000\" ", &aged(2_000, &raw));
    }
    assert!(flush(desk.dir(), &desk.machine, Duration::from_secs(20)).unwrap());
    for (text, subjects) in [
        ("vermilion", &["Ink", "Vermilion"][..]),
        ("bottles OR jasmine", &["Ink", "Tea"]),
        ("mei@pens.example two -tins", &["Ink"]),
        ("tins OR subject:ink two", &["Ink", "Tea"]),
        // The user's own address, which is on all of them.
        ("asked", &[]),
        ("朱砂兩瓶", &["Seal"]),
        ("砚台", &[]),
    ] {
        let what = Search { text, limit: 25, ..Search::default() };
        let (results, asked) = search(&desk.store, &desk.machine, &Actor::User, what).unwrap();
        assert_eq!(asked.into_iter().find_map(|asked| asked.trouble), None, "{text}");
        let mut found: Vec<_> = results.threads.into_iter().map(|thread| thread.subject).collect();
        found.sort();
        assert_eq!(found, subjects, "{text}");
    }
}

#[test]
fn what_is_sent_is_in_sent_once() {
    let Some(mut desk) = desk_with("sent", "Friday") else { return };
    desk.start_and_sync();
    let draft = desk.send("mei@pens.example", "Saturday", "Let us say .Saturday\n\n.\n\nfine?");
    desk.until_sent(&draft);
    let taken = desk.smtp.taken();
    assert_eq!(taken.len(), 1);
    assert!(!taken[0].contains("hidden@pens.example") && taken[0].contains("\r\n.\r\n"), "{}", taken[0]);
    let thread = desk.thread("Saturday").unwrap();
    assert_eq!((thread.place, thread.count), (Place::Done, 1));
    let sent = Event::Sent { draft_id: draft, thread_id: thread.id };
    desk.until("the app hears of it", |desk| desk.events().contains(&sent));

    let mailbox = |desk: &mut Desk| desk.other.mailbox("Sent");
    desk.until("it is in Sent", |desk| mailbox(desk).is_some_and(|sent| desk.other.count(&sent, "Saturday") == 1));
    let folder = mailbox(&mut desk).unwrap();
    assert!(desk.other.uids(&folder, "UNSEEN").is_empty(), "nobody has to read it");

    // This time the server files it itself, as some do.
    let draft = desk.send("mei@pens.example", "Sunday", "Or Sunday");
    desk.until_sent(&draft);
    desk.other.append(&folder, "\\Seen", &desk.smtp.taken()[1]);
    desk.until("nothing is left to file", |desk| desk.all_filed());
    assert_eq!(desk.other.count(&folder, "Sunday"), 1);
    assert_eq!(desk.about("Sunday"), Some((Place::Done, false, 1)), "one message, here as there");

    // An answer to it ties in.
    let answer = reply("yes@pens.example", id_of(&desk.smtp.taken()[1]), MEI, "Re: Sunday", "Yes");
    desk.other.append("INBOX", "", &answer);
    desk.refresh();
    desk.until("the answer is in the conversation", |desk| desk.about("Sunday") == Some((Place::Inbox, true, 2)));
}

#[test]
fn what_may_have_gone_out_is_not_sent_again() {
    let Some(mut desk) = desk_with("unsure", "Friday") else { return };
    desk.start_and_sync();
    desk.smtp.is(Manner::HangsUpAfter);
    let draft = desk.send("mei@pens.example", "Saturday", "Saturday?");
    desk.until("nobody knows", |desk| desk.store.draft(&draft).unwrap().state == DraftState::Unsure);
    let error = desk.store.draft(&draft).unwrap().error.unwrap();
    eprintln!("{}", error.text);
    let told = Event::NotSent { draft_id: draft.clone(), error };
    desk.until("the app hears of it", |desk| desk.events().contains(&told));
    desk.smtp.is(Manner::Takes);
    desk.refresh();
    sleep(Duration::from_secs(3));
    assert_eq!(desk.smtp.taken().len(), 1, "it is for the user to send it again");
    assert_eq!(desk.store.draft(&draft).unwrap().state, DraftState::Unsure);

    // Not taken in full, it has certainly not gone out. This one is more than
    // a connection holds by itself.
    desk.smtp.is(Manner::HangsUpDuring);
    let long = desk.send("mei@pens.example", "Long", &"A long letter. ".repeat(200_000));
    desk.until("it has failed", |desk| desk.store.draft(&long).unwrap().state == DraftState::Failed);
    desk.smtp.is(Manner::Refuses);
    let refused = desk.send("nobody@pens.example", "Hello", "Hello");
    let no = (DraftState::Failed, Some(ProblemKind::NoSuchAddress));
    desk.until("it was refused", |desk| desk.sending(&refused) == no);
    let error = desk.store.draft(&refused).unwrap().error.unwrap();
    assert!(error.said.is_some_and(|said| said.contains("nobody here by that name")));
    eprintln!("{}", error.text);
}

#[test]
fn a_letter_waits_until_there_is_a_connection() {
    let Some(server) = imap_server() else { return };
    let incoming = Wire::to(server);
    let mut desk = Desk::through("offline", incoming.at, server);
    let outgoing = Wire::to(desk.smtp.at);
    desk.reconnect(|hosts| hosts.smtp = support::plain(outgoing.at));
    desk.start_and_sync();
    let wires = [&incoming, &outgoing];
    let (waits, sent) = ((DraftState::Queued, Some(ProblemKind::Lost)), (DraftState::Sent, None));

    wires.iter().for_each(|wire| wire.cut());
    let first = desk.send("mei@pens.example", "Saturday", "Or Saturday?");
    desk.until("it waits", |desk| desk.sending(&first) == waits);
    wires.iter().for_each(|wire| wire.mend());
    desk.refresh();
    desk.until("it leaves by itself", |desk| desk.sending(&first) == sent);
    assert!(!desk.events().iter().any(|event| matches!(event, Event::NotSent { .. })), "nobody has to see to it");

    // While a server takes its time, a letter can be taken back.
    desk.smtp.is(Manner::Dawdles);
    let second = desk.send("mei@pens.example", "Sunday", "Or Sunday?");
    sleep(Duration::from_millis(500));
    support::unsend(&mut desk.store, &second);
    desk.smtp.is(Manner::Takes);

    // The command line tries again as soon as it is told to.
    desk.stop();
    wires.iter().for_each(|wire| wire.cut());
    let third = desk.send("mei@pens.example", "Monday", "Or Monday?");
    assert!(matches!(flush(desk.dir(), &Machine::Own, Duration::ZERO), Err(Error::Lost(..))));
    assert_eq!(desk.sending(&third), waits);
    wires.iter().for_each(|wire| wire.mend());
    assert!(flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap());
    assert_eq!(desk.sending(&third), sent);
    assert_eq!((desk.smtp.taken().len(), desk.sending(&second)), (2, (DraftState::Editing, None)));
}

#[test]
fn the_command_line_does_it_all_at_once() {
    let Some(mut desk) = desk_with("flush", "Friday") else { return };
    desk.start_and_sync();
    assert!(!flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap(), "the app looks after it");
    desk.stop();

    desk.other.append("INBOX", "", &letter("2@pens.example", MEI, "Saturday", "Or Saturday?"));
    desk.act(Change::Done, "Friday");
    let draft = desk.send("mei@pens.example", "Sunday", "Or Sunday");
    let start = Instant::now();
    assert!(flush(desk.dir(), &Machine::Own, Duration::ZERO).unwrap());
    eprintln!("the command line took {:?}", start.elapsed());
    assert_eq!(desk.other.count("INBOX", "Friday"), 0);
    assert_eq!(desk.about("Saturday"), Some((Place::Inbox, true, 1)));
    assert_eq!(desk.store.draft(&draft).unwrap().state, DraftState::Sent);
    let sent = desk.other.mailbox("Sent").unwrap();
    assert_eq!(desk.other.count(&sent, "Sunday"), 1);

    Machine::Own.forget_password(&desk.account).unwrap();
    assert!(matches!(flush(desk.dir(), &Machine::Own, Duration::ZERO), Err(Error::NoPassword)));
    assert!(desk.account().error.is_some());
}

#[test]
fn a_phone_looks_for_mail_now_and_then() {
    let Some(server) = imap_server() else { return };
    let wire = Wire::to(server);
    let mut desk = Desk::through("phone", wire.at, server);
    desk.other.append("INBOX", "", &letter("first@pens.example", MEI, "Friday", "Hello"));
    desk.start_and_sync();
    let visit = |desk: &Desk| {
        let (tell, told) = channel();
        let looked = visit(desk.dir(), &Machine::Own, Duration::from_secs(20), move |event| _ = tell.send(event));
        looked.map(|looked| (looked, told.try_iter().filter(|event| *event != Event::Changed).collect::<Vec<_>>()))
    };
    assert_eq!(visit(&desk).unwrap(), (false, vec![]), "the app does it as long as it is open");
    desk.act(Change::Later { until: Some(lihua_core::now() + 1_000) }, "Friday");
    desk.stop();

    desk.other.append("INBOX", "", &letter("2@pens.example", MEI, "Saturday", "Or Saturday?"));
    sleep(Duration::from_secs(1));
    let (looked, told) = visit(&desk).unwrap();
    let [friday, saturday] = ["Friday", "Saturday"].map(|subject| desk.thread(subject).unwrap().id);
    assert!(looked && told[0] == Event::Due { thread_id: friday }, "{told:?}");
    assert!(matches!(&told[1..], [Event::Arrived { thread_id, .. }] if *thread_id == saturday), "{told:?}");
    assert_eq!(visit(&desk).unwrap(), (true, vec![]), "it tells that once");

    wire.cut();
    assert!(visit(&desk).is_err());
    assert_eq!(desk.account().error, None, "it may be over before anybody opens the app");
}

/// Needs `LIHUA_TEST_SMTP` too: a server that delivers to the one for IMAP.
#[test]
fn a_real_server_takes_and_delivers_it() {
    let Some(server) = std::env::var("LIHUA_TEST_SMTP").ok().and(imap_server()) else { return };
    let mut desk = desk_with("deliver", "Friday").unwrap();
    let post = std::net::ToSocketAddrs::to_socket_addrs(&std::env::var("LIHUA_TEST_SMTP").unwrap()).unwrap().next();
    desk.reconnect(|hosts| hosts.smtp = support::plain(post.unwrap()));
    try_out(desk.hosts(), PASSWORD).unwrap();
    let mei = format!("mei-{}@pens.example", lihua_core::now());
    let mut her = Client::login(server, &mei);
    desk.start_and_sync();
    let draft = desk.send(&mei, "你好", "很高兴认识你。");
    desk.until_sent(&draft);
    desk.until("she has it", |_| her.uids("INBOX", "ALL").len() == 1);
}
