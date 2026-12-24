//! What the store promises, tried the way the app, an agent and sync use it.

use lihua_core::{
    DraftFile, DraftKind, DraftState, Held, Kind, Level, Person, Place, Problem, ProblemKind, Role, Store, mime,
    store::{Actor, Change, Filter, Sending, ServerChange, Standing, Sweep, ThreadRef, View, Want, Write},
};

const DAY: i64 = 24 * 3_600_000;

struct Mail {
    store: Store,
    account: String,
    clock: i64,
    _dir: tempfile::TempDir,
}

fn mail() -> Mail {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let account = store.add_account("hua@lihua.example", "Li Hua", "Letters", None).unwrap().id;
    Mail { store, account, clock: lihua_core::now() - DAY, _dir: dir }
}

impl Mail {
    /// A message comes in; `id` is its Message-ID, `re` the one it answers.
    fn receive(&mut self, id: &str, from: &str, re: &str, body: &str) -> String {
        self.receive_in(Role::Inbox, None, id, from, re, body)
    }

    fn receive_in(&mut self, role: Role, at: Option<(i64, u32)>, id: &str, from: &str, re: &str, body: &str) -> String {
        self.clock += 60_000;
        let reference = if re.is_empty() { String::new() } else { format!("References: <{re}>\r\n") };
        let raw = format!(
            "From: {from}\r\nTo: hua@lihua.example\r\nMessage-ID: <{id}>\r\n{reference}Subject: About {id}\r\n\r\n{body}\r\n"
        );
        let mail = mime::read(raw.as_bytes(), self.clock, false).unwrap();
        self.store.arrive(&self.account, role, at, false, false, &mail).unwrap().thread_id
    }

    /// Sync sees a message it may know, by its Message-ID.
    fn locate(&mut self, id: &str, from: &str, at: (i64, u32), seen: bool) -> bool {
        let header = format!("From: {from}\r\nMessage-ID: <{id}>\r\n\r\n");
        let role = self.store.mailboxes(&self.account).unwrap().iter().find(|m| m.id == at.0).unwrap().role;
        self.store.locate(&self.account, role, at, seen, header.as_bytes()).unwrap()
    }

    fn know(&mut self, address: &str) {
        self.receive(&format!("hello-{address}"), address, "", "hi");
        self.store.welcome(&Actor::User, address).unwrap();
    }

    fn place(&self, id: &str) -> Place {
        self.store.thread(id).unwrap().place
    }

    fn act(&mut self, actor: &Actor, change: Change, id: &str) -> Result<String, String> {
        let outcome =
            self.store.act(actor, &change, &[id.parse::<ThreadRef>().unwrap()], None).map_err(|e| e.to_string())?;
        match outcome.items[0].error.clone() {
            Some(error) => Err(error),
            None => Ok(outcome.batch.unwrap_or_default()),
        }
    }

    fn letter(&self, to: &str) -> Write {
        Write {
            account_id: self.account.clone(),
            kind: DraftKind::New,
            message_id: None,
            from: "hua@lihua.example".into(),
            to: vec![Person::new("", to)],
            cc: vec![],
            bcc: vec![],
            subject: "Hello".into(),
            body: "Hi **there**".into(),
            files: vec![],
        }
    }

    fn draft(&mut self, actor: &Actor, to: &str) -> String {
        self.store.write_draft(actor, None, &self.letter(to)).unwrap().id
    }

    /// The user sends a draft as it is now.
    fn send(&mut self, draft: &str) -> Sending {
        let seen = self.store.draft(draft).unwrap().updated_at;
        self.store.send_draft(&Actor::User, draft, Some(seen), None, None).unwrap()
    }

    /// The user sends a draft, and its time has come.
    fn send_and_take(&mut self, draft: &str) {
        let Sending::Queued { at } = self.send(draft) else { panic!("it waits") };
        let taken = self.store.take_draft(&self.account, at).unwrap();
        assert_eq!(taken.map(|taken| taken.id).as_deref(), Some(draft));
    }
}

fn agent() -> Actor {
    Actor::Agent("claude-code".into())
}

fn problem(kind: ProblemKind, text: &str) -> Problem {
    Problem { kind, host: Some("mail.lihua.example".into()), said: None, text: text.into() }
}

#[test]
fn a_reply_brings_a_finished_conversation_back() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "Mei <mei@pens.example>", "", "Lunch on Friday?");
    assert_eq!(mail.place(&thread), Place::Inbox);
    mail.act(&Actor::User, Change::Done, &thread).unwrap();
    assert_eq!((mail.place(&thread), mail.store.thread(&thread).unwrap().unread), (Place::Done, false));

    // It mentions the first message, which is all that ties them together.
    assert_eq!(mail.receive("2", "mei@pens.example", "1", "Or Saturday?"), thread);
    let shown = mail.store.thread(&thread).unwrap();
    assert_eq!((shown.place, shown.count, shown.unread), (Place::Inbox, 2, true));
    assert_eq!((shown.subject.as_str(), shown.snippet.as_str()), ("About 1", "Or Saturday?"));
    // One sender, once, however she signs.
    assert_eq!(shown.senders, ["Mei"]);
}

#[test]
fn a_full_inbox_is_swept_at_once() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    mail.clock -= 20 * DAY;
    let old = mail.receive("1", "mei@pens.example", "", "Lunch?");
    let kept = mail.receive("2", "mei@pens.example", "", "My new address");
    mail.act(&Actor::User, Change::Pin, &kept).unwrap();
    mail.clock += 20 * DAY;
    let notice = mail.receive("3", "no-reply@shop.example", "", "Your pens are on their way");
    let places = |mail: &Mail| [&old, &kept, &notice].map(|id| mail.place(id));

    let counts = mail.store.counts(None).unwrap();
    assert_eq!((counts.inbox, counts.machines, counts.old), (4, 1, 1));
    let swept = mail.store.sweep(Sweep::Old, None).unwrap();
    assert_eq!(places(&mail), [Place::Done, Place::Inbox, Place::Inbox]);
    mail.store.sweep(Sweep::Machines, None).unwrap();
    assert_eq!(places(&mail), [Place::Done, Place::Inbox, Place::Done]);
    mail.store.undo(&Actor::User, &swept.batch.unwrap()).unwrap();
    assert_eq!(places(&mail), [Place::Inbox, Place::Inbox, Place::Done]);
}

#[test]
fn messages_find_their_conversation_in_any_order() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let third = mail.receive("3", "mei@pens.example", "2", "third");
    let first = mail.receive("1", "mei@pens.example", "", "first");
    assert_ne!(first, third);
    // The missing one arrives and shows that they were one all along.
    let second = mail.receive("2", "mei@pens.example", "1", "second");
    let all = mail.store.threads(&Filter { limit: 10, ..Filter::default() }).unwrap();
    assert_eq!(all.iter().filter(|t| t.count == 3 && t.id == second).count(), 1);
}

#[test]
fn done_never_hides_mail_nobody_saw() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "mei@pens.example", "", "one");
    mail.receive("2", "mei@pens.example", "1", "two");
    let error = mail.act(&agent(), Change::Done, &format!("{thread}.1")).unwrap_err();
    assert!(error.contains("new messages"), "{error}");
    assert_eq!(mail.place(&thread), Place::Inbox);
    // Nor does reading the first message read the second.
    mail.act(&agent(), Change::Read, &format!("{thread}.1")).unwrap();
    assert!(mail.store.thread(&thread).unwrap().unread);
    mail.act(&agent(), Change::Done, &format!("{thread}.2")).unwrap();
}

#[test]
fn undo_takes_back_only_what_still_holds() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let (one, two) =
        (mail.receive("1", "mei@pens.example", "", "one"), mail.receive("2", "mei@pens.example", "", "two"));
    let refs = [one.parse().unwrap(), two.parse().unwrap()];
    let batch = mail.store.act(&agent(), &Change::Done, &refs, Some("both answered")).unwrap().batch.unwrap();
    // The user has since put one of them off.
    mail.act(&Actor::User, Change::Later(None), &two).unwrap();

    let undone = mail.store.undo(&Actor::User, &batch).unwrap();
    assert_eq!(undone.failed(), 0);
    assert_eq!((mail.place(&one), mail.place(&two)), (Place::Inbox, Place::Later));
    assert!(mail.store.thread(&two).unwrap().unread, "reading it is taken back too");
    assert_eq!(mail.store.undo(&Actor::User, &batch).unwrap().failed(), 2, "only once");
    assert_eq!(mail.store.activity(true, 10).unwrap()[0].reason.as_deref(), Some("both answered"));

    // Nobody has seen the next letter, so its conversation stays in the inbox.
    let back = mail.act(&Actor::User, Change::Inbox, &two).unwrap();
    mail.receive("3", "mei@pens.example", "2", "three");
    assert_eq!(mail.store.undo(&Actor::User, &back).unwrap().failed(), 1);
    assert_eq!(mail.place(&two), Place::Inbox);
}

#[test]
fn later_comes_back_when_it_is_time_or_when_someone_answers() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let (one, two) =
        (mail.receive("1", "mei@pens.example", "", "one"), mail.receive("2", "mei@pens.example", "", "two"));
    let now = lihua_core::now();
    mail.act(&Actor::User, Change::Later(Some(now + DAY)), &one).unwrap();
    mail.act(&Actor::User, Change::Later(None), &two).unwrap();
    assert!(mail.store.wake(now).unwrap().is_empty());
    assert_eq!(mail.store.wake(now + DAY).unwrap(), std::slice::from_ref(&one));
    let back = mail.store.thread(&one).unwrap();
    assert!(back.woken && back.place == Place::Inbox && back.later_until.is_none());
    // It stands on top of newer mail.
    mail.receive("3", "mei@pens.example", "", "three");
    assert_eq!(mail.store.threads(&Filter { limit: 1, ..Filter::default() }).unwrap()[0].id, one);
    mail.receive("4", "mei@pens.example", "2", "well?");
    assert_eq!(mail.place(&two), Place::Inbox);
}

#[test]
fn strangers_wait_and_blocked_senders_vanish() {
    let mut mail = mail();
    let pitch = mail.receive("1", "Rex <rex@pitch.example>", "", "Quick call?");
    let code = mail.receive("2", "noreply@bank.example", "", "Your verification code is 482913");
    assert_eq!((mail.place(&pitch), mail.place(&code)), (Place::Screener, Place::Inbox));
    assert_eq!(mail.store.thread(&code).unwrap().code.as_deref(), Some("482913"));

    let batch = mail.store.block(&Actor::User, "rex@pitch.example").unwrap().batch.unwrap();
    let again = mail.receive("3", "rex@pitch.example", "", "Did you see my mail?");
    assert_eq!((mail.place(&pitch), mail.place(&again)), (Place::Done, Place::Done));
    mail.store.undo(&Actor::User, &batch).unwrap();
    assert_eq!(mail.place(&pitch), Place::Screener);
    assert_eq!(mail.store.contact("rex@pitch.example").unwrap().unwrap().standing, Standing::New);
}

#[test]
fn only_what_was_sent_is_the_users_own() {
    let mut mail = mail();
    mail.store.meet("claude-code").unwrap();
    mail.store.set_agent_level("claude-code", Level::Send).unwrap();
    let names = [Role::Inbox, Role::Sent].map(|role| (role.to_string(), role));
    let boxes = mail.store.set_mailboxes(&mail.account, &names).unwrap();
    let (inbox, sent) = (boxes[0].id, boxes[1].id);
    let asked = |mail: &mut Mail| {
        let draft = mail.draft(&agent(), "tom@pens.example");
        mail.store.send_draft(&agent(), &draft, None, None, None).unwrap()
    };

    // Anybody can write the user's address over a letter.
    let raw = b"From: hua@lihua.example\r\nTo: tom@pens.example\r\nMessage-ID: <1>\r\nSubject: Hello\r\n\r\nHi\r\n";
    let letter = mime::read(raw, mail.clock, false).unwrap();
    let came = mail.store.arrive(&mail.account, Role::Inbox, Some((inbox, 1)), false, false, &letter).unwrap();
    let thread = mail.store.thread(&came.thread_id).unwrap();
    assert_eq!((thread.place, thread.unread), (Place::Inbox, true));
    assert!(matches!(asked(&mut mail), Sending::Waiting { .. }));

    // Then it turns up in the mailbox only the user can put it in.
    assert!(mail.store.locate(&mail.account, Role::Sent, (sent, 1), true, raw).unwrap());
    let message = mail.store.message(&came.message_id).unwrap();
    assert!(message.outgoing && !message.unread);
    assert!(matches!(asked(&mut mail), Sending::Queued { .. }));
}

#[test]
fn a_long_letter_is_there_as_far_as_it_was_fetched() {
    let mut mail = mail();
    let mut fetch = |body: &str, partial| {
        let raw = format!("From: mei@pens.example\r\nMessage-ID: <1>\r\nContent-Type: text/html\r\n\r\n<p>{body}");
        let letter = mime::read(raw.as_bytes(), mail.clock, partial).unwrap();
        let id = mail.store.arrive(&mail.account, Role::Inbox, None, false, true, &letter).unwrap().message_id;
        let message = mail.store.message(&id).unwrap();
        let found = mail.store.search(&Actor::User, "ink", None, 10).unwrap().len();
        (message.held, message.html.unwrap(), found)
    };
    assert_eq!(fetch("Nibs", true), (Held::Beginning, "<p>Nibs".into(), 0));
    assert_eq!(fetch("Nibs and ink", false), (Held::Whole, "<p>Nibs and ink".into(), 1));
    assert_eq!(fetch("Nibs", true).0, Held::Whole, "less does not take the place of more");
}

#[test]
fn files_of_one_name_are_kept_apart() {
    let mut mail = mail();
    let part = |name: &str, text: &str| {
        format!(
            "--x\r\nContent-Type: text/plain\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n\r\n{text}\r\n"
        )
    };
    let parts = [part("quote.txt", "first"), part("Quote.txt", "second"), part("2-quote.txt", "third")].concat();
    let raw = format!("From: mei@pens.example\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n{parts}--x--\r\n");
    let letter = mime::read(raw.as_bytes(), mail.clock, false).unwrap();
    let came = mail.store.arrive(&mail.account, Role::Inbox, None, false, false, &letter).unwrap();
    let files = mail.store.message(&came.message_id).unwrap().attachments;
    let kept: Vec<_> =
        files.iter().map(|f| (&*f.name, std::fs::read_to_string(f.path.as_ref().unwrap()).unwrap())).collect();
    assert_eq!(kept, [("quote.txt", "first".into()), ("Quote.txt", "second".into()), ("2-quote.txt", "third".into())]);
}

#[test]
fn the_user_says_what_a_sender_is() {
    let mut mail = mail();
    mail.know("orders@bakery.example");
    let thread = mail.receive("1", "orders@bakery.example", "", "It is me, Ada, from the bakery");
    assert_eq!(mail.store.thread(&thread).unwrap().kind, Kind::Notice);
    mail.store.sort_sender(&Actor::User, "orders@bakery.example", Kind::Person).unwrap();
    assert_eq!(mail.store.thread(&thread).unwrap().kind, Kind::Person);
}

#[test]
fn agents_do_what_their_level_allows() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "mei@pens.example", "", "one");
    mail.store.meet("claude-code").unwrap();
    mail.store.set_agent_level("claude-code", Level::Read).unwrap();
    assert!(mail.act(&agent(), Change::Done, &thread).unwrap_err().contains("takes \"triage\""));

    mail.store.set_agent_level("claude-code", Level::Send).unwrap();
    let mut account = mail.store.account("Letters").unwrap();
    account.agent_level = Level::Read;
    mail.store.update_account(&account).unwrap();
    assert!(mail.act(&agent(), Change::Done, &thread).unwrap_err().contains("in Letters"));
    assert_eq!(mail.place(&thread), Place::Inbox);
    let blocked = mail.store.block(&agent(), "mei@pens.example").unwrap_err().to_string();
    assert!(blocked.contains("in Letters"), "{blocked}");

    let many = vec![ThreadRef { id: thread, seen: None }; 101];
    assert!(mail.store.act(&agent(), &Change::Done, &many, None).is_err());
    let settings = lihua_core::Settings { agents: false, ..mail.store.settings().unwrap() };
    mail.store.set_settings(&settings).unwrap();
    assert!(mail.store.check(&agent(), Level::Read, None).unwrap_err().to_string().contains("switched agents off"));
}

#[test]
fn an_account_closed_to_agents_is_not_there_for_them() {
    let mut mail = mail();
    let agent = Actor::Agent("codex".into());
    mail.know("tom@x.example");
    let row = mail.store.last_row().unwrap();
    mail.receive("trip", "tom@x.example", "", "I land in March");
    let seen = |mail: &Mail, actor: &Actor| {
        let listed =
            mail.store.threads(&Filter { actor: actor.clone(), limit: 10, ..Filter::default() }).unwrap().len();
        let found = mail.store.search(actor, "march", None, 10).unwrap().len();
        (listed, found, mail.store.arrived_after(actor, row).unwrap().len())
    };
    assert_eq!(seen(&mail, &agent), (2, 1, 1));
    let mut account = mail.store.account("Letters").unwrap();
    account.agent_level = Level::Off;
    mail.store.update_account(&account).unwrap();
    assert_eq!(seen(&mail, &agent), (0, 0, 0));
    assert_eq!(seen(&mail, &Actor::User), (2, 1, 1));
    let closed = Filter { actor: agent, account_id: Some(account.id), limit: 10, ..Filter::default() };
    assert!(mail.store.threads(&closed).is_err());
}

#[test]
fn what_was_attached_is_what_is_sent() {
    let mut mail = mail();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("offer.txt");
    std::fs::write(&path, "one").unwrap();
    let agent = Actor::Agent("codex".into());
    let write = |files| Write {
        account_id: mail.account.clone(),
        kind: DraftKind::New,
        message_id: None,
        from: "hua@lihua.example".into(),
        to: vec![Person::new("", "tom@x.example")],
        cc: vec![],
        bcc: vec![],
        subject: "Offer".into(),
        body: "Here it is".into(),
        files,
    };
    let file = DraftFile { name: "offer.txt".into(), path: path.to_string_lossy().into_owned(), size: 0 };
    let (first, missing) = (write(vec![file.clone()]), write(vec![DraftFile { path: "/nowhere".into(), ..file }]));
    let draft = mail.store.write_draft(&agent, None, &first).unwrap();
    std::fs::write(&path, "another").unwrap();
    assert_eq!((std::fs::read_to_string(&draft.files[0].path).unwrap(), draft.files[0].size), ("one".into(), 3));
    // Written again with the file it has, it keeps that one.
    let again =
        mail.store.write_draft(&agent, Some(&draft.id), &Write { files: draft.files.clone(), ..first }).unwrap();
    assert_eq!(again.files, draft.files);
    assert!(mail.store.write_draft(&agent, Some(&draft.id), &missing).is_err());
    mail.store.discard_draft(&agent, &draft.id).unwrap();
    assert!(!mail.store.files_of(&draft.id).exists());
}

#[test]
fn an_agent_asks_before_it_sends() {
    let mut mail = mail();
    let draft = mail.draft(&agent(), "tom@pens.example");
    let sending = mail.store.send_draft(&agent(), &draft, None, None, Some("You asked me to thank Tom")).unwrap();
    assert!(matches!(sending, Sending::Waiting { .. }));
    assert_eq!(mail.store.counts(None).unwrap().waiting, 1);

    mail.store.decline_draft(&draft, "Warmer, please").unwrap();
    assert_eq!(mail.store.draft(&draft).unwrap().feedback.as_deref(), Some("Warmer, please"));
    mail.store.send_draft(&agent(), &draft, None, None, None).unwrap();

    // The user approves it by sending it, and may still take it back.
    let Sending::Queued { at } = mail.send(&draft) else { panic!() };
    assert!(mail.store.due_drafts(at - 1).unwrap().is_empty());
    assert_eq!(mail.store.due_drafts(at).unwrap().len(), 1);
    mail.store.unsend_draft(&Actor::User, &draft).unwrap();
    assert_eq!(mail.store.take_draft(&mail.account, at).unwrap(), None);

    // Even an agent that may send asks about people the user never wrote to.
    mail.store.meet("claude-code").unwrap();
    mail.store.set_agent_level("claude-code", Level::Send).unwrap();
    assert!(matches!(mail.store.send_draft(&agent(), &draft, None, None, None).unwrap(), Sending::Waiting { .. }));
    let users = mail.draft(&Actor::User, "mei@pens.example");
    assert!(mail.store.send_draft(&agent(), &users, None, None, None).is_err(), "the user's drafts are the user's");
}

#[test]
fn an_agent_writes_only_to_whom_the_account_knows() {
    let mut mail = mail();
    mail.store.meet("claude-code").unwrap();
    mail.store.set_agent_level("claude-code", Level::Send).unwrap();
    let raw = b"From: hua@lihua.example\r\nTo: doctor@clinic.example\r\nMessage-ID: <1>\r\n\r\nThank you\r\n";
    let sent = mime::read(raw, mail.clock, false).unwrap();
    mail.store.arrive(&mail.account, Role::Sent, None, true, true, &sent).unwrap();
    let work = mail.store.add_account("hua@work.example", "Li Hua", "Work", None).unwrap().id;
    let from = |account_id: &str, from: &str| Write {
        account_id: account_id.into(),
        from: from.into(),
        ..mail.letter("doctor@clinic.example")
    };
    let letters = [from(&mail.account, "hua@lihua.example"), from(&work, "hua@work.example")];
    let [at_home, at_work] = letters.map(|letter| {
        let draft = mail.store.write_draft(&agent(), None, &letter).unwrap().id;
        mail.store.send_draft(&agent(), &draft, None, None, None).unwrap()
    });
    assert!(matches!(at_home, Sending::Queued { .. }), "{at_home:?}");
    assert!(matches!(at_work, Sending::Waiting { .. }), "the user never wrote to them from work");
}

#[test]
fn the_user_sends_what_they_have_seen() {
    let mut mail = mail();
    let draft = mail.draft(&agent(), "tom@pens.example");
    mail.store.send_draft(&agent(), &draft, None, None, None).unwrap();
    let seen = mail.store.draft(&draft).unwrap().updated_at;
    let other = mail.letter("mei@pens.example");
    mail.store.write_draft(&agent(), Some(&draft), &other).unwrap();
    let refused = mail.store.send_draft(&Actor::User, &draft, Some(seen), None, None).unwrap_err();
    assert_eq!(refused.to_string(), "this letter has changed since you looked at it");
    assert_eq!(mail.store.draft(&draft).unwrap().state, DraftState::Waiting);
    assert!(matches!(mail.send(&draft), Sending::Queued { .. }));
}

#[test]
fn only_the_user_sends_again_what_may_have_gone_out() {
    let mut mail = mail();
    mail.store.meet("claude-code").unwrap();
    mail.store.set_agent_level("claude-code", Level::Send).unwrap();
    let draft = mail.draft(&agent(), "hua@lihua.example");
    let Sending::Queued { at } = mail.store.send_draft(&agent(), &draft, None, None, None).unwrap() else { panic!() };
    assert!(mail.store.take_draft(&mail.account, at).unwrap().is_some());
    mail.store.recover_drafts().unwrap();
    assert_eq!(mail.store.draft(&draft).unwrap().state, DraftState::Unsure);
    assert!(mail.store.send_draft(&agent(), &draft, None, None, None).is_err());
    assert!(matches!(mail.send(&draft), Sending::Queued { .. }));
}

#[test]
fn a_letter_that_was_put_off_is_not_taken() {
    let mut mail = mail();
    let draft = mail.draft(&Actor::User, "mei@pens.example");
    let Sending::Queued { at } = mail.send(&draft) else { panic!() };
    assert_eq!(mail.store.due_drafts(at).unwrap().len(), 1);
    // Before it is taken, the user sends it tomorrow and from elsewhere.
    let work = mail.store.add_account("hua@work.example", "Li Hua", "Work", None).unwrap().id;
    mail.store.unsend_draft(&Actor::User, &draft).unwrap();
    let write = Write { account_id: work.clone(), from: "hua@work.example".into(), ..mail.letter("mei@pens.example") };
    mail.store.write_draft(&Actor::User, Some(&draft), &write).unwrap();
    mail.store.send_draft(&Actor::User, &draft, None, Some(at + DAY), None).unwrap();
    assert_eq!(mail.store.take_draft(&mail.account, at + DAY).unwrap(), None);
    assert_eq!(mail.store.take_draft(&work, at).unwrap(), None);
    assert_eq!(mail.store.take_draft(&work, at + DAY).unwrap().unwrap().account_id, work);
}

#[test]
fn a_letter_on_its_way_cannot_be_thrown_away() {
    let mut mail = mail();
    let draft = mail.draft(&Actor::User, "mei@pens.example");
    mail.send(&draft);
    // The engine takes it just as the user throws it away.
    let engine = rusqlite::Connection::open(mail.store.dir().join("lihua.db")).unwrap();
    engine.execute_batch("BEGIN IMMEDIATE; UPDATE drafts SET state = 'sending'").unwrap();
    std::thread::scope(|scope| {
        let thrown = scope.spawn(|| mail.store.discard_draft(&Actor::User, &draft));
        std::thread::sleep(std::time::Duration::from_millis(200));
        engine.execute_batch("COMMIT").unwrap();
        assert!(thrown.join().unwrap().is_err());
    });
    assert_eq!(mail.store.draft(&draft).unwrap().state, DraftState::Sending);
}

#[test]
fn a_letter_waits_in_the_queue_for_a_connection() {
    let mut mail = mail();
    let due = |mail: &Mail| mail.store.due_drafts(lihua_core::now() + 30_000).unwrap().len();
    let draft = mail.draft(&Actor::User, "mei@pens.example");
    mail.send_and_take(&draft);
    let planned = mail.store.draft(&draft).unwrap().send_at;
    let offline = problem(ProblemKind::Unknown, "cannot find mail.lihua.example");
    mail.store.draft_waits(&draft, &offline).unwrap();
    let waiting = mail.store.draft(&draft).unwrap();
    assert_eq!((waiting.state, waiting.error, due(&mail)), (DraftState::Queued, Some(offline), 0));
    assert_eq!(waiting.send_at, planned, "when it was to leave is still known");
    mail.store.retry_drafts(&mail.account).unwrap();
    assert_eq!(due(&mail), 1);

    // Sent again for another day, it waits for that and not for a connection.
    let back = mail.store.unsend_draft(&Actor::User, &draft).unwrap();
    assert_eq!((back.state, back.error), (DraftState::Editing, None));
    let friday = lihua_core::now() + 3 * DAY;
    mail.store.send_draft(&Actor::User, &draft, None, Some(friday), None).unwrap();
    mail.store.retry_drafts(&mail.account).unwrap();
    assert_eq!(mail.store.draft(&draft).unwrap().send_at, Some(friday));
}

#[test]
fn what_is_sent_joins_its_conversation() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "Mei <mei@pens.example>", "", "Lunch?");
    let question = mail.store.messages(&thread).unwrap().remove(0);
    let write = Write { body: "Yes!\nAt *noon*".into(), ..mail.store.reply(&question, true).unwrap() };
    assert_eq!((write.subject.as_str(), write.to[0].address.as_str()), ("Re: About 1", "mei@pens.example"));
    let draft = mail.store.write_draft(&Actor::User, None, &write).unwrap().id;
    mail.send_and_take(&draft);
    let outgoing = mail.store.compose(&draft).unwrap();
    assert_eq!(outgoing.recipients, ["mei@pens.example"]);
    mail.store.draft_sent(&draft).unwrap();
    let copy = mime::read(&outgoing.raw, lihua_core::now(), false).unwrap();
    let sent = mail.store.file_draft(&draft, &copy).unwrap();
    assert_eq!(sent.thread_id, thread);

    let messages = mail.store.messages(&thread).unwrap();
    assert_eq!(messages.len(), 2);
    assert!(messages[1].outgoing && !messages[1].unread);
    assert_eq!(messages[1].text, "Yes!\nAt noon", "the quoted part is not repeated");
    assert_eq!(mail.store.draft(&draft).unwrap().state, DraftState::Sent);
    // The copy the server files under Sent is the same message.
    assert!(!mail.store.arrive(&mail.account, Role::Sent, None, true, false, &copy).unwrap().fresh);
    assert_eq!(mail.store.contacts("me", 5).unwrap()[0].sent, 1);

    // Among what was sent it keeps the user's own words, whatever comes back.
    mail.clock = lihua_core::now();
    mail.receive("2", "Mei <mei@pens.example>", "1", "See you there");
    let sent = mail.store.threads(&Filter { view: View::Sent, limit: 5, ..Filter::default() }).unwrap();
    assert_eq!((sent[0].count, sent[0].snippet.as_str()), (3, "Yes! At noon"));
}

#[test]
fn people_are_offered_before_machines() {
    let mut mail = mail();
    mail.receive("1", "Pens Online <no-reply@pens.example>", "", "Your order");
    mail.receive("2", "Pens Online <no-reply@pens.example>", "", "On its way");
    mail.receive("3", "Penny <penny@ink.example>", "", "Lunch?");
    let offered: Vec<_> = mail.store.contacts("pen", 5).unwrap().into_iter().map(|c| c.name).collect();
    assert_eq!(offered, ["Penny", "Pens Online"]);
}

#[test]
fn a_forward_takes_the_pictures_along_and_an_answer_names_them() {
    let mut mail = mail();
    let raw = "From: mei@pens.example\r\nMessage-ID: <1>\r\nContent-Type: multipart/related; boundary=x\r\n\r\n\
               --x\r\nContent-Type: text/html\r\n\r\n<p>Look: <img src=\"cid:cat@pens\" alt=\"a cat\"></p>\r\n\
               --x\r\nContent-Type: image/png; name=cat.png\r\nContent-ID: <cat@pens>\r\n\r\npng\r\n--x--\r\n";
    let letter = mime::read(raw.as_bytes(), mail.clock, false).unwrap();
    let came = mail.store.arrive(&mail.account, Role::Inbox, None, false, false, &letter).unwrap();
    let message = mail.store.message(&came.message_id).unwrap();
    let sent = |mail: &mut Mail, write: Write| {
        let write = Write { to: vec![Person::new("", "tom@pens.example")], body: "See below".into(), ..write };
        let draft = mail.store.write_draft(&Actor::User, None, &write).unwrap().id;
        mime::read(&mail.store.compose(&draft).unwrap().raw, mail.clock, false).unwrap()
    };

    let start = mail.store.forward(&message).unwrap();
    let forward = sent(&mut mail, start);
    let files: Vec<_> = forward.files.iter().map(|f| (f.content_id.as_deref(), f.inline, &*f.data)).collect();
    assert_eq!(files, [(Some("cat@pens"), true, &b"png"[..])]);
    let start = mail.store.reply(&message, false).unwrap();
    let answer = sent(&mut mail, start);
    assert!(answer.files.is_empty() && answer.history.contains("Look: [image: a cat]"), "{}", answer.history);
    assert!(!answer.html.unwrap().contains("cid:"));
}

#[test]
fn search_reads_operators_and_chinese() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    mail.know("tom@pens.example");
    let trip = mail.receive("1", "林梅 <mei@pens.example>", "", "我们明天去看胡同里的猫");
    let news = mail.receive("2", "Tom <tom@pens.example>", "", "The harbour museum opens on Friday");
    let found = |query: &str| {
        mail.store.search(&Actor::User, query, None, 10).unwrap().into_iter().map(|t| t.id).collect::<Vec<_>>()
    };
    assert_eq!(found("胡同"), std::slice::from_ref(&trip));
    assert_eq!(found("明天看"), Vec::<String>::new());
    assert_eq!(found("harb fri"), std::slice::from_ref(&news));
    assert_eq!(found("from:tom museum newer_than:3d in:inbox"), std::slice::from_ref(&news));
    assert_eq!(found("subject:about -museum from:mei -hi"), std::slice::from_ref(&trip));
    assert_eq!(found("\"museum opens\""), [news]);
    assert!(found("in:done museum").is_empty());
}

#[test]
fn the_server_hears_only_what_still_needs_doing() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let boxes = mail
        .store
        .set_mailboxes(&mail.account, &[("INBOX".into(), Role::Inbox), ("Archive".into(), Role::Archive)])
        .unwrap();
    let (inbox, archive) = (boxes[0].id, boxes[1].id);
    let thread = mail.receive_in(Role::Inbox, Some((inbox, 7)), "1", "mei@pens.example", "", "one");

    // Done and undone before the server was asked: nothing to do.
    let batch = mail.act(&Actor::User, Change::Done, &thread).unwrap();
    assert_eq!(mail.store.wants(&mail.account).unwrap().len(), 2);
    mail.store.undo(&Actor::User, &batch).unwrap();
    assert!(mail.store.wants(&mail.account).unwrap().is_empty());

    mail.act(&Actor::User, Change::Done, &thread).unwrap();
    let wants = mail.store.wants(&mail.account).unwrap();
    assert_eq!(
        wants.iter().map(|w| w.change).collect::<Vec<_>>(),
        [ServerChange::Move(Role::Archive), ServerChange::Seen(true)]
    );
    // A server may say no in passing. What it says twice is for the user to know.
    let error = |mail: &Mail| mail.store.account(&mail.account).unwrap().error;
    let refused = problem(ProblemKind::Refused, "mail.lihua.example said no");
    mail.store.want_failed(&wants[0], &refused).unwrap();
    // Nor does it take the other copy.
    mail.store.want_failed(&wants[0], &refused).unwrap();
    assert_eq!(error(&mail), None);
    let again = mail.store.wants(&mail.account).unwrap().remove(0);
    mail.store.want_failed(&again, &refused).unwrap();
    assert_eq!(error(&mail), Some(refused));
    mail.store.server_marked(&wants[1], &wants[1].locations[0], true).unwrap();
    mail.store.server_moved(&wants[0], Some(&wants[0].locations[0]), Some((archive, 3))).unwrap();
    assert!(mail.store.wants(&mail.account).unwrap().is_empty());
    assert_eq!(error(&mail), None);
    assert_eq!(mail.place(&thread), Place::Done);

    // On the phone it goes back to the inbox, and is then archived there.
    assert!(mail.locate("1", "mei@pens.example", (inbox, 9), true));
    assert_eq!(mail.place(&thread), Place::Inbox);
    mail.store.server_gone(inbox, &[9]).unwrap();
    assert_eq!(mail.place(&thread), Place::Inbox, "until every mailbox has been read");
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(mail.place(&thread), Place::Done);
    // Its read flag comes along when it turns up somewhere.
    assert!(!mail.store.thread(&thread).unwrap().unread);
    mail.store.server_gone(archive, &[3]).unwrap();
    assert!(mail.locate("1", "mei@pens.example", (inbox, 10), false));
    assert!(mail.store.thread(&thread).unwrap().unread);
    assert!(!mail.locate("2", "mei@pens.example", (inbox, 11), false), "it has to be downloaded");
}

#[test]
fn a_letter_that_got_another_message_id_is_still_known() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let sent = mail.store.set_mailboxes(&mail.account, &[("Sent".into(), Role::Sent)]).unwrap()[0].id;
    let thread = mail.receive_in(Role::Sent, None, "mine", "hua@lihua.example", "", "Lunch on Friday?");
    // As QQ Mail files it, and sends it out.
    let header = b"Message-ID: <theirs@qq.com>\r\nX-OQ-MSGID: <mine>\r\nFrom: hua@lihua.example\r\n\r\n";
    assert!(mail.store.locate(&mail.account, Role::Sent, (sent, 1), true, header).unwrap());
    assert_eq!(mail.receive("2", "mei@pens.example", "theirs@qq.com", "Yes"), thread);
    let messages = mail.store.messages(&thread).unwrap();
    assert_eq!((messages.len(), &*messages[0].rfc_id), (2, "theirs@qq.com"), "what the next answer mentions");
}

/// What the server still has to move.
fn moves(mail: &Mail) -> Vec<Want> {
    let wants = mail.store.wants(&mail.account).unwrap();
    wants.into_iter().filter(|want| matches!(want.change, ServerChange::Move(_))).collect()
}

/// The same as Message-IDs and where they go.
fn moving(mail: &Mail) -> Vec<(String, ServerChange)> {
    let id = |want: &Want| mail.store.message(&want.message_id).unwrap().rfc_id;
    moves(mail).iter().map(|want| (id(want), want.change)).collect()
}

#[test]
fn mail_too_old_for_the_server_to_show_stays_where_it_is() {
    let mut mail = mail();
    let names = [Role::Inbox, Role::Trash].map(|role| (role.to_string(), role));
    let boxes = mail.store.set_mailboxes(&mail.account, &names).unwrap();
    let (inbox, trash) = (boxes[0].id, boxes[1].id);
    mail.know("mei@pens.example");
    mail.clock = lihua_core::now() - 31 * DAY;
    let mut old =
        |uid: u32| mail.receive_in(Role::Inbox, Some((inbox, uid)), &uid.to_string(), "mei@pens.example", "", "Hello");
    let (left, later, thrown, filed) = (old(1), old(2), old(3), old(4));
    mail.act(&Actor::User, Change::Later(None), &later).unwrap();
    mail.clock = lihua_core::now() - 2 * DAY;
    let recent = mail.receive_in(Role::Inbox, Some((inbox, 5)), "5", "mei@pens.example", "", "Hello");

    // As long as older mail shows, its age is not why one is gone.
    mail.store.server_gone(inbox, &[4]).unwrap();
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(mail.place(&filed), Place::Done);

    mail.store.server_gone(inbox, &[1, 2, 3, 5]).unwrap();
    assert!(mail.locate("3", "mei@pens.example", (trash, 1), false));
    mail.store.settle(&mail.account).unwrap();
    let places = [&left, &later, &thrown, &recent].map(|thread| mail.place(thread));
    assert_eq!(places, [Place::Inbox, Place::Later, Place::Trash, Place::Done]);
}

#[test]
fn only_what_a_change_is_about_moves_on_the_server() {
    use ServerChange::Move;
    let mut mail = mail();
    mail.know("mei@pens.example");
    let names = [Role::Inbox, Role::Archive, Role::Trash].map(|role| (role.to_string(), role));
    let boxes = mail.store.set_mailboxes(&mail.account, &names).unwrap();
    let (inbox, archive, trash) = (boxes[0].id, boxes[1].id, boxes[2].id);
    let thread = mail.receive_in(Role::Archive, Some((archive, 1)), "1", "mei@pens.example", "", "done long ago");
    mail.receive_in(Role::Inbox, Some((inbox, 1)), "2", "mei@pens.example", "1", "deleted on the phone");
    mail.receive_in(Role::Inbox, Some((inbox, 2)), "3", "mei@pens.example", "1", "new");
    mail.store.server_gone(inbox, &[1]).unwrap();
    assert!(mail.locate("2", "mei@pens.example", (trash, 1), false));
    mail.store.settle(&mail.account).unwrap();

    // Reading it moves nothing, and Done moves only what is in the inbox.
    mail.act(&Actor::User, Change::Read, &thread).unwrap();
    assert_eq!(moving(&mail), []);
    let done = mail.act(&Actor::User, Change::Done, &thread).unwrap();
    assert_eq!(moving(&mail), [("3".to_owned(), Move(Role::Archive))]);

    // Undone while the server is at it, the message has to come back.
    let want = moves(&mail).remove(0);
    mail.store.undo(&Actor::User, &done).unwrap();
    assert_eq!(moving(&mail), []);
    mail.store.server_moved(&want, Some(&want.locations[0]), Some((archive, 2))).unwrap();
    assert_eq!(moving(&mail), [("3".to_owned(), Move(Role::Inbox))]);

    // Trash takes the whole conversation along, and Undo brings it all back:
    // what is new to the inbox, and the rest to where it was put away.
    let binned = mail.act(&Actor::User, Change::Trash, &thread).unwrap();
    assert_eq!(moving(&mail), [("1".to_owned(), Move(Role::Trash)), ("3".to_owned(), Move(Role::Trash))]);
    for (want, uid) in moves(&mail).iter().zip(2..) {
        mail.store.server_moved(want, Some(&want.locations[0]), Some((trash, uid))).unwrap();
    }
    assert_eq!(moving(&mail), []);
    mail.store.undo(&Actor::User, &binned).unwrap();
    let back = [("1", Role::Archive), ("2", Role::Archive), ("3", Role::Inbox)];
    assert_eq!(moving(&mail), back.map(|(id, role)| (id.to_owned(), Move(role))));
}

#[test]
fn undo_puts_back_what_was_in_the_servers_inbox() {
    use ServerChange::Move;
    let mut mail = mail();
    mail.know("mei@pens.example");
    let names = [Role::Inbox, Role::Archive].map(|role| (role.to_string(), role));
    let boxes = mail.store.set_mailboxes(&mail.account, &names).unwrap();
    let (inbox, archive) = (boxes[0].id, boxes[1].id);
    let thread = mail.receive_in(Role::Archive, Some((archive, 1)), "1", "mei@pens.example", "", "done long ago");
    mail.receive_in(Role::Inbox, Some((inbox, 1)), "2", "mei@pens.example", "1", "new");
    mail.receive_in(Role::Inbox, Some((inbox, 2)), "3", "mei@pens.example", "1", "newer");

    let done = mail.act(&Actor::User, Change::Done, &thread).unwrap();
    for (want, uid) in moves(&mail).iter().zip(2..) {
        mail.store.server_moved(want, Some(&want.locations[0]), Some((archive, uid))).unwrap();
    }
    // By hand it takes one message to bring the conversation back.
    let back = mail.act(&Actor::User, Change::Inbox, &thread).unwrap();
    assert_eq!(moving(&mail), [("3".to_owned(), Move(Role::Inbox))]);
    mail.store.undo(&Actor::User, &back).unwrap();
    assert_eq!(moving(&mail), []);

    mail.store.undo(&Actor::User, &done).unwrap();
    assert_eq!(moving(&mail), [("2".to_owned(), Move(Role::Inbox)), ("3".to_owned(), Move(Role::Inbox))]);
}

#[test]
fn a_removed_account_leaves_nothing_behind() {
    let mut mail = mail();
    for n in 0..60 {
        mail.receive(&format!("{n}@pens"), "Tom <tom@pens.example>", "", &"The blue bicycle is yours. ".repeat(300));
    }
    let Mail { mut store, account, _dir: dir, .. } = mail;
    let file = dir.path().join("lihua.db");
    store.remove_account(&account).unwrap();
    drop(store);
    let left = std::fs::read(file).unwrap();
    assert!(!left.windows(12).any(|bytes| bytes == b"blue bicycle"));
    assert!(left.len() < 400_000, "{} bytes are left", left.len());
}

#[test]
fn an_answer_leaves_from_the_address_its_letter_came_to() {
    let mut mail = mail();
    let raw = |id: &str, from: &str, to: &str| {
        let raw = format!("From: {from}\r\nTo: {to}\r\nMessage-ID: <{id}>\r\nSubject: Boats\r\n\r\nHello\r\n");
        mime::read(raw.as_bytes(), lihua_core::now() - DAY, false).unwrap()
    };
    // What the user has written from before is an address of theirs. Whoever
    // mostly writes to them is not, even when they pass that mail on as it is.
    for n in 0..3 {
        for (role, id, from, to) in [
            (Role::Sent, "boats", "Li Hua <Hua@boats.example>", "mei@pens.example"),
            (Role::Sent, "passed", "Tom <tom@pens.example>", "mei@pens.example"),
            (Role::Inbox, "came", "Tom <tom@pens.example>", "hua@lihua.example"),
        ] {
            mail.store.arrive(&mail.account, role, None, true, true, &raw(&format!("{id}{n}"), from, to)).unwrap();
        }
    }
    mail.store.synced(&mail.account, None).unwrap();
    let mut account = mail.store.account("hua@boats.example").unwrap();
    assert_eq!((account.id == mail.account, &account.aliases[..]), (true, &["hua@boats.example".to_owned()][..]));

    let letter = raw("1", "Mei <mei@pens.example>", "hua@boats.example, tom@pens.example");
    let came = mail.store.arrive(&mail.account, Role::Inbox, None, false, false, &letter).unwrap();
    let write = mail.store.reply(&mail.store.message(&came.message_id).unwrap(), true).unwrap();
    let to: Vec<_> = write.to.iter().map(|person| person.address.as_str()).collect();
    assert_eq!((write.from.as_str(), to), ("hua@boats.example", vec!["mei@pens.example", "tom@pens.example"]));
    let write = Write { body: "Yes".into(), ..write };
    let draft = mail.store.write_draft(&Actor::User, None, &write).unwrap().id;
    let outgoing = mail.store.compose(&draft).unwrap();
    assert_eq!(outgoing.from, "hua@boats.example");
    assert!(String::from_utf8(outgoing.raw).unwrap().contains("<hua@boats.example>"));

    // Nobody writes from an address that is not the user's.
    let agent = Actor::Agent("codex".into());
    let other = Write { from: "tom@pens.example".into(), ..write };
    assert!(mail.store.write_draft(&agent, None, &other).is_err());
    account.aliases = vec!["not an address".into()];
    assert!(mail.store.update_account(&account).is_err());
    account.aliases.clear();
    mail.store.update_account(&account).unwrap();
    assert_eq!(mail.store.draft(&draft).unwrap().from, "hua@lihua.example");
}
