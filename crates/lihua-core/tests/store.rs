//! What the store promises, tried the way the app, an agent and sync use it.

use std::collections::HashSet;

use lihua_core::{
    Draft, DraftKind, DraftState, Held, Kind, Level, Person, Place, Problem, ProblemKind, Role, Signature, Store,
    Thread, Verb,
    compose::Outgoing,
    mime,
    store::{
        Actor, Arrived, Change, Command, DraftCopy, Filter, Flag, Flags, Letter, ListEntry, Mailbox, Named, Outcome,
        Part, Reading, Search, ServerChange, Standing, Sweep, ThreadRef, View, Want, Write, copy_into,
    },
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

const DAY: i64 = 24 * 3_600_000;

struct Mail {
    store: Store,
    account: String,
    clock: i64,
    _dir: tempfile::TempDir,
}

fn search(store: &Store, actor: &Actor, text: &str) -> Vec<Thread> {
    store.search(actor, Search { text, limit: 10, ..Search::default() }).unwrap().threads
}

/// A mailbox that is called by what it is for.
fn entry(role: Role) -> ListEntry {
    ListEntry { name: role.to_string(), role, folder: None }
}

fn mail() -> Mail {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let post = json!({ "host": "mail.lihua.example", "port": 1, "security": "tls" });
    let server = json!({ "username": "hua", "imap": &post, "smtp": post, "keepsSent": false });
    let server = serde_json::from_value(server).unwrap();
    let account = store.add_account("hua@lihua.example", "Li Hua", "Letters", server).unwrap().id;
    Mail { store, account, clock: lihua_core::now() - DAY, _dir: dir }
}

impl Mail {
    /// A message comes in; `id` is its Message-ID, `re` the one it answers.
    fn receive(&mut self, id: &str, from: &str, re: &str, body: &str) -> String {
        self.receive_in(Role::Inbox, None, id, from, re, body)
    }

    fn receive_in(&mut self, role: Role, at: Option<(i64, u32)>, id: &str, from: &str, re: &str, body: &str) -> String {
        self.arrive(role, at, id, from, re, body).thread_id
    }

    fn arrive(&mut self, role: Role, at: Option<(i64, u32)>, id: &str, from: &str, re: &str, body: &str) -> Arrived {
        self.clock += 60_000;
        let about = if re.is_empty() {
            format!("Subject: About {id}")
        } else {
            format!("References: <{re}>\r\nSubject: Re: About {re}")
        };
        let raw = format!("From: {from}\r\nTo: hua@lihua.example\r\nMessage-ID: <{id}>\r\n{about}\r\n\r\n{body}\r\n");
        let mail = mime::read(raw.as_bytes(), self.clock, Held::Whole).unwrap();
        self.store.arrive(&self.account, &Letter { at, ..Letter::new(role, &mail) }).unwrap()
    }

    /// Sync sees the header of a message it may know. Says whether it does.
    fn list(&mut self, id: &str, from: &str, at: (i64, u32), seen: bool) -> bool {
        self.list_raw(&format!("From: {from}\r\nMessage-ID: <{id}>\r\n\r\n"), at, seen, false).is_some()
    }

    /// The same for a message from before Lihua, which may answer another one.
    fn list_old(&mut self, id: &str, re: &str, at: (i64, u32)) -> Option<String> {
        self.clock += 60_000;
        let header =
            format!("From: Ann <{id}@old.example>\r\nMessage-ID: <{id}>\r\nReferences: <{re}>\r\nSubject: {id}\r\n");
        self.list_raw(&header, at, false, true)
    }

    /// The conversation of a message that was only listed, if it is here now.
    fn list_raw(&mut self, header: &str, at: (i64, u32), seen: bool, old: bool) -> Option<String> {
        let role = self.store.mailboxes(&self.account).unwrap().iter().find(|m| m.id == at.0).unwrap().role;
        let mail = mime::read(header.as_bytes(), self.clock, Held::Nothing).unwrap();
        let letter = Letter { mail: &mail, role, at: Some(at), flags: Flags { seen, flagged: false }, old };
        let is_here = self.store.list(&self.account, &[letter]).unwrap()[0];
        is_here.then(|| self.store.message(&mail.id(&self.account)).unwrap().thread_id)
    }

    /// The server has these mailboxes, each with nothing older to be listed.
    fn mailboxes<const N: usize>(&mut self, roles: [Role; N]) -> [i64; N] {
        let made = self.store.set_mailboxes(&self.account, &roles.map(entry), false).unwrap();
        roles.map(|role| made.iter().find(|m| m.role == role).unwrap().id)
    }

    /// The same, and these folders of the user's: labels, or not.
    fn folders<const N: usize, const F: usize>(
        &mut self,
        roles: [Role; N],
        folders: [&str; F],
        labels: bool,
    ) -> ([i64; N], [i64; F]) {
        let own = folders.map(|name| ListEntry { name: name.into(), role: Role::Other, folder: Some(name.into()) });
        let entries = [&roles.map(entry)[..], &own].concat();
        let made = self.store.set_mailboxes(&self.account, &entries, labels).unwrap();
        let id = |name: &str| made.iter().find(|m| m.name == name).unwrap().id;
        (roles.map(|role| id(role.as_str())), folders.map(id))
    }

    /// The conversations in a folder.
    fn filed(&self, folder: &str) -> Vec<String> {
        let filter = Filter { view: View::Folder(folder.into()), limit: 9, ..Filter::default() };
        self.store.threads(&filter).unwrap().into_iter().map(|thread| thread.id).collect()
    }

    /// What the user's folders are called.
    fn names(&self) -> Vec<String> {
        self.store.accounts().unwrap().remove(0).folders
    }

    /// What the server does not know of them: what it calls each, and what the user does.
    fn untold(&self) -> Vec<(Option<String>, Option<String>)> {
        self.store.folder_changes(&self.account).unwrap().into_iter().map(|it| (it.name, it.folder)).collect()
    }

    /// What the server has to do but for flags, each with the Message-ID of a letter.
    fn to_move(&self) -> Vec<(String, ServerChange)> {
        let wants = self.store.wants(&self.account).unwrap();
        let moves = wants.iter().filter(|w| !matches!(w.change, ServerChange::Flag(..)));
        moves.map(|w| (self.store.message(&w.message_id).unwrap().rfc_id, w.change)).collect()
    }

    /// So many messages in a mailbox are still to be listed.
    fn unlisted(&mut self, mailbox: i64, older: u32) {
        let known = self.store.mailboxes(&self.account).unwrap().into_iter().find(|m| m.id == mailbox).unwrap();
        self.store.mailbox_read(&Mailbox { older, uid_next: Some(99), ..known }).unwrap();
    }

    fn know(&mut self, address: &str) {
        self.receive(&format!("hello-{address}"), address, "", "hi");
        self.order::<Outcome>(&Actor::User, Command::Welcome { address: address.into() });
    }

    fn place(&self, id: &str) -> Place {
        self.store.thread(id).unwrap().place
    }

    /// Gives a command, which works.
    fn order<T: DeserializeOwned>(&mut self, actor: &Actor, command: Command) -> T {
        self.store.order(actor, command).unwrap()
    }

    /// Gives a command, which is refused, and tells why.
    fn refused(&mut self, actor: &Actor, command: Command) -> String {
        self.store.order::<Value>(actor, command).unwrap_err().to_string()
    }

    fn act(&mut self, actor: &Actor, change: Change, id: &str) -> Result<String, String> {
        let command = Command::Act { change, threads: vec![id.into()], reason: None };
        let mut outcome: Outcome = self.store.order(actor, command).map_err(|e| e.to_string())?;
        outcome.items.remove(0).error.map_or(Ok(outcome.batch.unwrap_or_default()), Err)
    }

    fn sweep(&mut self, what: Sweep) -> Outcome {
        let look = self.store.counts(None).unwrap().look;
        let threads = self.store.sweep(what, None, look).unwrap();
        self.order(&Actor::User, Command::Act { change: Change::Done, threads, reason: None })
    }

    fn undo(&mut self, id: &str) -> Outcome {
        self.order(&Actor::User, Command::Undo { id: id.into() })
    }

    /// The user lets the agent go so far.
    fn allow(&mut self, level: Level) {
        self.order::<()>(&agent(), Command::Meet);
        self.order::<()>(&Actor::User, Command::AgentLevel { name: "claude-code".into(), level });
    }

    fn account_with(&self, field: &str, value: Value) -> Command {
        Command::UpdateAccount { id: self.account.clone(), change: Map::from_iter([(field.to_owned(), value)]) }
    }

    /// Sets which new mail the user is told of.
    fn tell(&mut self, level: &str) {
        self.order(&Actor::User, self.account_with("notify", json!(level)))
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
            signature: None,
            answer: None,
            remind_at: None,
        }
    }

    fn write(&mut self, actor: &Actor, over: Option<&Draft>, write: Write) -> Draft {
        self.order(actor, Command::Write { over: over.map(|draft| draft.version.clone()), write, reason: None })
    }

    fn draft(&mut self, actor: &Actor, to: &str) -> String {
        let letter = self.letter(to);
        self.write(actor, None, letter).id
    }

    /// Someone sends a draft as it is now.
    fn send(&mut self, actor: &Actor, draft: &str, at: Option<i64>) -> Draft {
        let draft = self.store.draft(draft).unwrap().version;
        self.order(actor, Command::Send { draft, at, reason: None })
    }

    fn unsend(&mut self, draft: &str) -> Draft {
        let draft = self.store.draft(draft).unwrap().version;
        self.order(&Actor::User, Command::Unsend { draft })
    }

    /// The user sends a draft, and its time has come.
    fn send_and_take(&mut self, draft: &str) {
        let at = self.send(&Actor::User, draft, None).send_at.unwrap();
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
fn a_conversation_is_called_what_its_newest_letter_is_about() {
    let mut mail = mail();
    let mut called = |id: &str, from: &str, subject: &str| {
        let raw =
            format!("From: {from}\r\nMessage-ID: <{id}>\r\nReferences: <1>\r\nSubject: {subject}\r\n\r\nHello\r\n");
        mail.clock += 60_000;
        let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
        let thread = mail.store.arrive(&mail.account, &Letter::new(Role::Inbox, &letter)).unwrap().thread_id;
        mail.store.thread(&thread).unwrap().subject
    };
    const SHOP: &str = "shop@lamps.example";
    assert_eq!(called("1", SHOP, "Fwd: Your lamp"), "Fwd: Your lamp");
    assert_eq!(called("2", SHOP, "AW: Your lamp"), "Fwd: Your lamp");
    assert_eq!(called("3", SHOP, "Re: It is on its way"), "It is on its way");
    // These two say nothing new about it.
    assert_eq!(called("4", SHOP, ""), "It is on its way");
    assert_eq!(called("5", "MAILER-DAEMON@mx.example", "Undelivered"), "It is on its way");
    assert_eq!(called("6", SHOP, "Re: Your lamp"), "Fwd: Your lamp");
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
    assert_eq!((counts.inbox, counts.notices, counts.old), (4, 1, 1));
    let swept = mail.sweep(Sweep::Old);
    mail.sweep(Sweep::Newsletters);
    assert_eq!(places(&mail), [Place::Done, Place::Inbox, Place::Inbox]);
    mail.sweep(Sweep::Notices);
    assert_eq!(places(&mail), [Place::Done, Place::Inbox, Place::Done]);
    mail.undo(&swept.batch.unwrap());
    assert_eq!(places(&mail), [Place::Inbox, Place::Inbox, Place::Done]);
}

#[test]
fn a_sweep_takes_what_was_counted_and_no_code_that_is_waited_for() {
    let mut mail = mail();
    mail.clock = lihua_core::now() - 2 * 3_600_000;
    let old = mail.receive("1", "no-reply@bank.example", "", "Your security code is 482913");
    let notice = mail.receive("2", "no-reply@shop.example", "", "Your pens are on their way");
    mail.clock = lihua_core::now() - 600_000;
    let codes = ["3", "4"].map(|id| mail.receive(id, &format!("no-reply@{id}.example"), "", "Your code is 771204"));
    let counts = mail.store.counts(None).unwrap();
    // Of what machines send only that is new mail.
    assert_eq!(counts.unread, 2);
    // One that came in when the user had looked, and dates from before.
    mail.clock -= 3_600_000;
    let late = mail.receive("5", "no-reply@rail.example", "", "Your ticket");

    let threads = mail.store.sweep(Sweep::Notices, None, counts.look).unwrap();
    assert_eq!(threads.len() as u32, counts.notices);
    mail.order::<Outcome>(&Actor::User, Command::Act { change: Change::Done, threads, reason: None });
    assert_eq!([&old, &notice].map(|id| mail.place(id)), [Place::Done; 2]);
    assert_eq!([&codes[0], &codes[1], &late].map(|id| mail.place(id)), [Place::Inbox; 3]);
    let on_top = Filter { part: Some(Part::Codes), limit: 10, ..Filter::default() };
    assert_eq!(mail.store.threads(&on_top).unwrap().iter().map(|t| &t.id).collect::<Vec<_>>(), [&codes[1], &codes[0]]);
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
    let threads = vec![one.as_str().into(), two.as_str().into()];
    let both = Command::Act { change: Change::Done, threads, reason: Some("both answered".into()) };
    let batch = mail.order::<Outcome>(&agent(), both).batch.unwrap();
    // The user has since put one of them off.
    mail.act(&Actor::User, Change::Later { until: None }, &two).unwrap();

    let undone = mail.undo(&batch);
    assert_eq!(undone.failed(), 0);
    assert_eq!((mail.place(&one), mail.place(&two)), (Place::Inbox, Place::Later));
    assert!(mail.store.thread(&two).unwrap().unread, "reading it is taken back too");
    assert_eq!(mail.undo(&batch).failed(), 2, "only once");
    assert_eq!(mail.store.activity(&Actor::User, true, 10).unwrap()[0].reason.as_deref(), Some("both answered"));

    // Nobody has seen the next letter, so its conversation stays in the inbox.
    let back = mail.act(&Actor::User, Change::Inbox, &two).unwrap();
    mail.receive("3", "mei@pens.example", "2", "three");
    assert_eq!(mail.undo(&back).failed(), 1);
    assert_eq!(mail.place(&two), Place::Inbox);
}

#[test]
fn later_comes_back_when_it_is_time_or_when_someone_answers() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let (one, two) =
        (mail.receive("1", "mei@pens.example", "", "one"), mail.receive("2", "mei@pens.example", "", "two"));
    let now = lihua_core::now();
    mail.act(&Actor::User, Change::Later { until: Some(now + DAY) }, &one).unwrap();
    mail.act(&Actor::User, Change::Later { until: None }, &two).unwrap();
    assert!(mail.store.wake(now).unwrap().is_empty());
    assert_eq!(mail.store.wake(now + DAY).unwrap(), std::slice::from_ref(&one));
    let back = mail.store.thread(&one).unwrap();
    assert!(back.woken_at.is_some() && back.place == Place::Inbox && back.later_until.is_none());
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

    let block = Command::Block { address: "rex@pitch.example".into() };
    let batch = mail.order::<Outcome>(&Actor::User, block).batch.unwrap();
    let again = mail.receive("3", "rex@pitch.example", "", "Did you see my mail?");
    assert_eq!((mail.place(&pitch), mail.place(&again)), (Place::Spam, Place::Spam));
    assert_eq!(mail.store.senders(Standing::Blocked).unwrap()[0].address, "rex@pitch.example");
    // Taking one of their letters out of Spam lets them in again.
    let back = mail.act(&Actor::User, Change::Inbox, &again).unwrap();
    assert!(mail.store.senders(Standing::Blocked).unwrap().is_empty());
    mail.undo(&back);
    assert_eq!((mail.place(&again), mail.store.senders(Standing::Blocked).unwrap().len()), (Place::Spam, 1));
    mail.undo(&batch);
    assert_eq!(mail.place(&pitch), Place::Screener);
    assert_eq!(mail.store.contact("rex@pitch.example").unwrap().unwrap().standing, Standing::New);
    assert!(mail.store.senders(Standing::Blocked).unwrap().is_empty());
}

#[test]
fn only_a_letter_of_the_users_comes_back() {
    let mut mail = mail();
    let sent = |mail: &mut Mail, id: &str| {
        let raw = format!("From: hua@lihua.example\r\nTo: mei@pens.example\r\nMessage-ID: <{id}>\r\n\r\nLunch?");
        let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
        mail.store.arrive(&mail.account, &Letter::new(Role::Sent, &letter)).unwrap().thread_id
    };
    let lunch = sent(&mut mail, "lunch");
    let comes_back = |mail: &mut Mail, id: &str, words: &str| {
        mail.receive(id, &format!("MAILER-DAEMON@{id}.example"), "", &format!("Could not be delivered.\r\n\r\n{words}"))
    };
    let back = comes_back(&mut mail, "mx", "Message-ID: <lunch>\r\nTo: mei@pens.example");
    assert_eq!(
        (&back, mail.place(&back), mail.store.thread(&back).unwrap().kind),
        (&lunch, Place::Inbox, Kind::Person)
    );
    assert_eq!(search(&mail.store, &Actor::User, "is:returned").len(), 1);

    // Anybody can call themselves that. They wait like other strangers, and are a machine like others once let in.
    let bait = comes_back(&mut mail, "bait", "Press here to get your letter back.");
    let guess = comes_back(&mut mail, "guess", "Message-ID: <dinner>");
    assert_eq!([mail.place(&bait), mail.place(&guess)], [Place::Screener; 2]);
    mail.order::<Outcome>(&Actor::User, Command::Welcome { address: "mailer-daemon@bait.example".into() });
    assert_eq!((mail.place(&bait), mail.store.thread(&bait).unwrap().kind), (Place::Inbox, Kind::Notice));

    // It was sent with another program, and its copy only found now.
    assert_eq!(sent(&mut mail, "dinner"), guess);
    assert_eq!((mail.place(&guess), mail.store.thread(&guess).unwrap().kind), (Place::Inbox, Kind::Person));
}

/// Whom the user has blocked, as the settings name them.
fn blocked(mail: &Mail) -> Vec<String> {
    mail.store.senders(Standing::Blocked).unwrap().into_iter().map(|one| one.address).collect()
}

#[test]
fn everybody_at_a_domain_is_blocked_at_once() {
    let mut mail = mail();
    mail.know("ann@pitch.example");
    let rex = mail.receive("1", "Rex <rex@pitch.example>", "", "Quick call?");
    let ann = mail.receive("2", "ann@pitch.example", "", "Has Rex called?");
    mail.receive("3", "bob@pitch.example", "2", "Me he has");
    let machine = mail.receive("4", "noreply@mail.pitch.example", "", "Your verification code is 482913");
    let other = mail.receive("5", "mei@notpitch.example", "", "Lunch?");
    mail.receive_in(Role::Spam, None, "6", "max@pitch.example", "", "An offer");
    let places = |mail: &Mail| [&rex, &ann, &machine, &other].map(|id| mail.place(id));
    let before = [Place::Screener, Place::Inbox, Place::Inbox, Place::Screener];
    assert_eq!(places(&mail), before);

    let all = |address: &str| Command::Block { address: address.into() };
    mail.receive("ned", "ned@pitch.example", "", "Cheap pens");
    mail.order::<Outcome>(&Actor::User, all("ned@pitch.example"));
    let batch = mail.order::<Outcome>(&Actor::User, all("@Pitch.example")).batch.unwrap();
    assert_eq!(places(&mail), [Place::Spam, Place::Spam, Place::Spam, Place::Screener]);
    // So is whoever writes from there later, until the user lets them in.
    let sam = mail.receive("7", "sam@pitch.example", "", "Did Rex call?");
    assert_eq!((mail.place(&sam), blocked(&mail)), (Place::Spam, vec!["@pitch.example".into()]));
    mail.order::<Outcome>(&Actor::User, Command::Welcome { address: "sam@pitch.example".into() });
    let again = mail.receive("8", "sam@pitch.example", "", "Thank you");
    assert_eq!((mail.place(&again), blocked(&mail)), (Place::Inbox, vec!["@pitch.example".into()]));
    let kim = mail.receive("kim", "kim@pitch.example", "", "Or I?");
    assert_eq!(mail.place(&kim), Place::Spam);

    // Undone, it has blocked nobody. Only who was before still is.
    mail.undo(&batch);
    assert_eq!((places(&mail), blocked(&mail)), (before, vec!["ned@pitch.example".into()]));
    let kim = mail.receive("kim-2", "kim@pitch.example", "", "So?");
    let tim = mail.receive("9", "tim@pitch.example", "", "Shall I call?");
    assert_eq!((mail.place(&kim), mail.place(&tim)), (Place::Screener, Place::Screener));

    // The settings let all of them in again, and strangers are asked for from then on.
    mail.order::<Outcome>(&Actor::User, all("@pitch.example"));
    mail.order::<Outcome>(&Actor::User, Command::Welcome { address: "@pitch.example".into() });
    assert_eq!((places(&mail)[0], blocked(&mail)), (Place::Spam, vec![]));
    let back = mail.receive("10", "rex@pitch.example", "", "Now?");
    let new = mail.receive("11", "ben@pitch.example", "", "Or me?");
    assert_eq!((mail.place(&back), mail.place(&new)), (Place::Inbox, Place::Screener));

    // So they do once the user is one of them.
    mail.order::<Outcome>(&Actor::User, all("@pitch.example"));
    mail.store.add_account("hua@pitch.example", "Hua", "Pitch", None).unwrap();
    mail.order::<Outcome>(&Actor::User, Command::Welcome { address: "@pitch.example".into() });
    assert!(blocked(&mail).is_empty());
}

#[test]
fn neither_a_mail_service_nor_the_users_own_domain_is_blocked_as_a_whole() {
    let mut mail = mail();
    let senders = ["rex@gmail.com", "lin@lihua.example", "ann@mail.pitch.example"];
    for from in senders {
        mail.receive(from, from, "", "Hello");
    }
    let company = |from| mail.store.company(from).unwrap().map(|it| it.domain);
    assert_eq!(senders.map(company), [None, None, Some("pitch.example".into())]);
    for (domain, why) in [
        ("@gmail.com", "anybody can have an address there"),
        ("@lihua.example", "the user has an address there"),
        ("@mail.pitch.example", "all of @pitch.example"),
        ("@nobody.example", "@nobody.example"),
    ] {
        let said = mail.refused(&Actor::User, Command::Block { address: domain.into() });
        assert!(said.contains(why), "{said}");
    }
    let unheard = mail.refused(&Actor::User, Command::Welcome { address: "@pitch.example".into() });
    assert_eq!(unheard, "pitch.example is not blocked");
    let first = mail.refused(&Actor::User, Command::Prioritize { address: "@pitch.example".into() });
    assert!(first.contains("one address"), "{first}");
}

#[test]
fn an_agent_blocks_a_domain_if_it_may_sort_all_mail() {
    let mut mail = mail();
    mail.allow(Level::Triage);
    let rex = mail.receive("1", "rex@pitch.example", "", "Quick call?");
    let block = Command::Block { address: "@pitch.example".into() };
    let batch = mail.order::<Outcome>(&agent(), block.clone()).batch.unwrap();
    assert!(mail.store.activity(&agent(), true, 9).unwrap().iter().any(|did| did.who == "@pitch.example"));
    mail.order::<Outcome>(&agent(), Command::Undo { id: batch });
    assert_eq!((mail.place(&rex), blocked(&mail)), (Place::Screener, vec![]));

    // Whoever writes from there later may do so to another account.
    let batch = mail.order::<Outcome>(&agent(), block.clone()).batch.unwrap();
    let work = mail.store.add_account("hua@work.example", "Hua", "Work", None).unwrap().id;
    let change = Map::from_iter([("agentLevel".to_owned(), json!("read"))]);
    mail.order::<()>(&Actor::User, Command::UpdateAccount { id: work, change });
    assert!(mail.refused(&agent(), block).contains("in Work"));
    let undone = mail.order::<Outcome>(&agent(), Command::Undo { id: batch });
    assert_eq!((undone.failed(), blocked(&mail)), (1, vec!["@pitch.example".into()]));
}

#[test]
fn nothing_waits_from_whom_the_user_knows() {
    let mut mail = mail();
    mail.tell("people");
    mail.know("mei@pens.example");
    let plan = mail.receive("plan", "rex@pitch.example", "", "A plan for all of us");
    mail.receive("me-too", "max@pitch.example", "plan", "Count me in");
    assert_eq!(mail.place(&plan), Place::Screener);
    assert!(mail.arrive(Role::Inbox, None, "why-not", "mei@pens.example", "plan", "Why not?").notify);
    assert_eq!(mail.place(&plan), Place::Inbox);

    // The user writes back in another program, to where the letter asks for it, or out of the blue.
    let asked = mail.receive("asked", "ada@school.example", "", "Do you have a minute?");
    let hello = mail.receive("hello", "tom@pens.example", "", "Do you remember me?");
    for (to, re) in [("ada@home.example", "asked"), ("tom@pens.example", "")] {
        let raw =
            format!("From: hua@lihua.example\r\nTo: {to}\r\nMessage-ID: <to-{to}>\r\nReferences: <{re}>\r\n\r\nYes");
        let sent = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
        mail.store.arrive(&mail.account, &Letter::new(Role::Sent, &sent)).unwrap();
    }
    assert_eq!((mail.place(&asked), mail.place(&hello)), (Place::Inbox, Place::Inbox));

    // One letter is taken out of Trash, and the other one comes along.
    let [one, other] = ["one", "other"].map(|id| mail.receive(id, "yuki@school.example", "", "Hello"));
    mail.act(&Actor::User, Change::Trash, &one).unwrap();
    let back = mail.act(&Actor::User, Change::Inbox, &one).unwrap();
    assert_eq!(mail.place(&other), Place::Inbox);
    mail.undo(&back);
    assert_eq!((mail.place(&one), mail.place(&other)), (Place::Trash, Place::Screener));
}

#[test]
fn the_user_deals_with_whom_they_let_in_and_whose_mail_is_on_the_desk() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    mail.receive("1", "rex@pitch.example", "", "Quick call?");
    mail.receive("2", "noreply@bank.example", "", "Your verification code is 482913");
    mail.receive_in(Role::Spam, None, "3", "prize@luck.example", "", "You won");
    let all = ["mei@pens.example", "rex@pitch.example", "noreply@bank.example", "prize@luck.example"];
    let dealt_with = |mail: &Mail| all.map(|address| mail.store.deals_with(address).unwrap());
    assert_eq!(dealt_with(&mail), [true, false, true, false]);
    mail.order::<Outcome>(&Actor::User, Command::Block { address: "mei@pens.example".into() });
    assert_eq!(dealt_with(&mail), [false, false, true, false]);
    mail.order::<Value>(&Actor::User, mail.account_with("server", Value::Null));
    assert_eq!(dealt_with(&mail), [false; 4], "a mailbox without a server is a sample");
}

#[test]
fn a_blocked_sender_takes_nobody_elses_conversation_along() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let ours = mail.receive("1", "mei@pens.example", "", "Lunch, all of us?");
    let theirs = mail.receive("2", "rex@pitch.example", "", "Quick call?");
    mail.receive("3", "rex@pitch.example", "1", "Without me");
    mail.order::<Outcome>(&Actor::User, Command::Block { address: "rex@pitch.example".into() });
    assert_eq!((mail.place(&ours), mail.place(&theirs)), (Place::Inbox, Place::Spam));
    assert!(mail.store.thread(&ours).unwrap().unread);

    // What Rex adds to it from now on is quiet, and moves it nowhere.
    let until = Some(lihua_core::now() + DAY);
    for (id, change, place) in [
        ("4", Change::Read, Place::Inbox),
        ("5", Change::Later { until }, Place::Later),
        ("6", Change::Done, Place::Done),
    ] {
        mail.act(&Actor::User, change, &ours).unwrap();
        assert!(!mail.arrive(Role::Inbox, None, id, "rex@pitch.example", "1", "And another thing").notify);
        assert_eq!(mail.place(&ours), place);
    }
    assert_eq!(mail.store.thread(&ours).unwrap().count, 5);
}

#[test]
fn somebody_new_knocks_once() {
    let mut mail = mail();
    mail.tell("people");
    let mut knocks = |id: &str, from: &str, re: &str| mail.arrive(Role::Inbox, None, id, from, re, "Hello").notify;
    assert!(knocks("1", "Yuki <yuki@school.example>", ""));
    assert!(!knocks("2", "Yuki <yuki@school.example>", "1"));
    assert!(!knocks("3", "Yuki <yuki@school.example>", ""));
    assert!(!knocks("4", "Growth <noreply@growth.example>", ""));
    // An answer that a program gave in somebody's name was not them.
    assert!(!knocks("5", "Tom <tom@pens.example>\r\nAuto-Submitted: auto-replied", ""));
    assert!(knocks("6", "Tom <tom@pens.example>", ""));
    assert!(!knocks("7", "Tom <tom@pens.example>", ""));
}

#[test]
fn each_account_says_what_the_user_is_told_of() {
    let told = |level: &str| {
        let mut mail = mail();
        mail.tell(level);
        let raw = "From: hua@lihua.example\r\nTo: Mei <mei@pens.example>\r\nMessage-ID: <mine>\r\n\r\nLunch?";
        let sent = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
        mail.store.arrive(&mail.account, &Letter::new(Role::Sent, &sent)).unwrap();
        mail.know("tom@pens.example");
        mail.receive("a priority sender", "noreply@school.example", "", "Hello");
        mail.order::<Outcome>(&Actor::User, Command::Prioritize { address: "noreply@school.example".into() });
        let mut told = |role: Role, letters: &[(&str, &str, &str)]| {
            let each = letters.iter().map(|(id, from, re)| {
                let body = if *id == "code" { "Your verification code is 482913" } else { "Hello" };
                mail.arrive(role, None, id, from, re, body).notify
            });
            each.collect::<Vec<_>>()
        };
        assert_eq!(told(Role::Spam, &[("spam", "mei@pens.example", "")]), [false]);
        told(
            Role::Inbox,
            &[
                ("mei", "mei@pens.example", ""),
                ("her colleague answers", "ann@pens.example", "mine"),
                ("code", "noreply@bank.example", ""),
                ("returned", "MAILER-DAEMON@mx.example", "mine"),
                ("only says so", "MAILER-DAEMON@pitch.example", ""),
                ("tom was let in", "tom@pens.example", ""),
                ("rex knocks", "rex@pitch.example", ""),
                ("rex waits", "rex@pitch.example", ""),
                ("notice", "noreply@shop.example", ""),
                ("the school", "noreply@school.example", ""),
                ("the user", "hua@lihua.example", ""),
            ],
        )
    };
    assert_eq!(told("everything"), [true; 11]);
    assert_eq!(told("people"), [true, true, true, true, false, true, true, false, false, true, false]);
    assert_eq!(told("known"), [true, true, true, true, false, false, false, false, false, true, false]);
    assert_eq!(told("priority"), [false, false, true, true, false, false, false, false, false, true, false]);
    assert_eq!(told("nothing"), [false; 11]);
}

#[test]
fn what_priority_senders_write_comes_first() {
    let mut mail = mail();
    let prioritize = |address: &str| Command::Prioritize { address: address.into() };
    let first = |mail: &Mail| {
        let filter = Filter { priority: Some(true), limit: 9, ..Filter::default() };
        mail.store.threads(&filter).unwrap().into_iter().map(|thread| thread.id).collect::<Vec<_>>()
    };
    let counts = |mail: &Mail| {
        let counts = mail.store.counts(None).unwrap();
        (counts.inbox, counts.priority, counts.people, counts.notices, counts.unread)
    };
    mail.know("tom@pens.example");
    let trip = mail.receive("trip", "noreply@school.example", "", "The school trip");
    mail.receive("pens", "noreply@shop.example", "", "Your pens are on their way");
    let plan = mail.receive("plan", "tom@pens.example", "", "Lunch, all of us?");
    let call = mail.receive("call", "mei@pens.example", "", "Do you have a minute?");
    assert_eq!((mail.place(&call), counts(&mail)), (Place::Screener, (4, 0, 2, 2, 2)));

    // It may be a machine, and somebody new, whom that lets in.
    mail.order::<Outcome>(&Actor::User, prioritize("noreply@school.example"));
    let batch = mail.order::<Outcome>(&Actor::User, prioritize("Mei@pens.example")).batch.unwrap();
    assert_eq!(first(&mail), [&*call, &*trip]);
    assert_eq!(counts(&mail), (5, 2, 2, 1, 4));
    // Nobody puts it away unseen with all the rest.
    mail.sweep(Sweep::Notices);
    assert_eq!((mail.place(&trip), counts(&mail).3), (Place::Inbox, 0));

    // A conversation of others comes first as Mei writes in it, and not where it is pinned.
    mail.receive("yes", "mei@pens.example", "plan", "Yes!");
    mail.receive("good", "tom@pens.example", "yes", "Good.");
    assert_eq!(first(&mail), [&*plan, &*call, &*trip]);
    assert_eq!(mail.store.thread(&plan).unwrap().priority.as_deref(), Some("mei@pens.example"));
    mail.act(&Actor::User, Change::Pin, &plan).unwrap();
    assert_eq!(first(&mail), [&*call, &*trip]);

    // To let her in changes nothing, and what nobody is cannot be ended.
    mail.order::<Outcome>(&Actor::User, Command::Welcome { address: "mei@pens.example".into() });
    assert_eq!(first(&mail), [&*call, &*trip]);
    let deprioritize = |address: &str| Command::Deprioritize { address: address.into() };
    mail.order::<Outcome>(&Actor::User, deprioritize("noreply@school.example"));
    assert_eq!(first(&mail), [&*call]);
    let why = mail.refused(&Actor::User, deprioritize("noreply@school.example"));
    assert_eq!(why, "noreply@school.example is no priority sender");
    mail.undo(&batch);
    assert_eq!((mail.place(&call), first(&mail).len()), (Place::Screener, 0));
    assert_eq!(mail.store.thread(&plan).unwrap().priority, None);
}

#[test]
fn whoever_wrote_last_stands_last() {
    let mut mail = mail();
    let thread = mail.receive("1", "Mei <mei@pens.example>", "", "Lunch?");
    mail.receive("2", "Tom <tom@pens.example>", "1", "Yes!");
    mail.receive("3", "Mei <mei@pens.example>", "2", "At one.");
    assert_eq!(mail.store.thread(&thread).unwrap().senders, ["Tom", "Mei"]);
}

#[test]
fn a_machine_without_a_name_is_known_by_its_domain() {
    let mut mail = mail();
    let from = |mail: &mut Mail, id, address| {
        let thread = mail.receive(id, address, "", "Your statement is ready.");
        mail.store.thread(&thread).unwrap().senders
    };
    assert_eq!(from(&mut mail, "1", "no-reply@bank.example"), ["bank.example"]);
    assert_eq!(from(&mut mail, "2", "Bank <no-reply@bank.example>"), ["Bank"]);
    assert_eq!(from(&mut mail, "3", "mei@pens.example"), ["mei"]);
}

#[test]
fn a_muted_conversation_is_quiet_until_it_is_not() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "mei@pens.example", "", "Who brings what?");
    mail.act(&Actor::User, Change::Mute, &thread).unwrap();
    mail.receive("2", "mei@pens.example", "1", "Napkins!");
    assert_eq!(mail.place(&thread), Place::Done);
    mail.act(&Actor::User, Change::Unmute, &thread).unwrap();
    assert_eq!(mail.place(&thread), Place::Inbox);
}

#[test]
fn a_letter_in_done_says_when_it_was_put_there() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "mei@pens.example", "", "one");
    let done_at = |mail: &Mail| mail.store.thread(&thread).unwrap().done_at;
    assert_eq!(done_at(&mail), None);
    let batch = mail.act(&Actor::User, Change::Done, &thread).unwrap();
    assert_eq!(done_at(&mail), Some(mail.store.activity(&Actor::User, false, 1).unwrap()[0].at));
    mail.undo(&batch);
    assert_eq!(done_at(&mail), None);
    // What came after that was put there somewhere else, and nobody knows when.
    mail.act(&Actor::User, Change::Done, &thread).unwrap();
    mail.clock = lihua_core::now();
    mail.receive_in(Role::Archive, None, "2", "mei@pens.example", "1", "two");
    assert_eq!((mail.place(&thread), done_at(&mail)), (Place::Done, None));
}

#[test]
fn only_what_was_sent_is_the_users_own() {
    let mut mail = mail();
    let [inbox, sent] = mail.mailboxes([Role::Inbox, Role::Sent]);
    let wrote_to_tom = |mail: &Mail| mail.store.contacts("tom", 1).unwrap().iter().any(|tom| tom.sent > 0);

    // Anybody can write the user's address over a letter.
    let raw = "From: hua@lihua.example\r\nTo: tom@pens.example\r\nMessage-ID: <1>\r\nSubject: Hello\r\n\r\nHi\r\n";
    let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
    let inside = Letter { at: Some((inbox, 1)), ..Letter::new(Role::Inbox, &letter) };
    let came = mail.store.arrive(&mail.account, &inside).unwrap();
    let thread = mail.store.thread(&came.thread_id).unwrap();
    assert_eq!((thread.place, thread.unread), (Place::Inbox, true));
    assert!(!wrote_to_tom(&mail));

    // Then it turns up in the mailbox only the user can put it in.
    assert!(mail.list_raw(raw, (sent, 1), true, false).is_some());
    let message = mail.store.message(&came.message_id).unwrap();
    assert!(message.outgoing && !message.unread);
    assert!(wrote_to_tom(&mail));
}

#[test]
fn a_long_letter_is_there_as_far_as_it_was_fetched() {
    let mut mail = mail();
    let mut fetch = |body: &str, held| {
        let raw = format!("From: mei@pens.example\r\nMessage-ID: <1>\r\nContent-Type: text/html\r\n\r\n<p>{body}");
        let letter = mime::read(raw.as_bytes(), mail.clock, held).unwrap();
        let id = mail.store.arrive(&mail.account, &Letter::new(Role::Inbox, &letter)).unwrap().message_id;
        let message = mail.store.message(&id).unwrap();
        let found = search(&mail.store, &Actor::User, "ink").len();
        (message.held, message.html.unwrap(), found)
    };
    assert_eq!(fetch("Nibs", Held::Beginning), (Held::Beginning, "<p>Nibs".into(), 0));
    assert_eq!(fetch("Nibs and ink", Held::Whole), (Held::Whole, "<p>Nibs and ink".into(), 1));
    assert_eq!(fetch("Nibs", Held::Beginning).0, Held::Whole, "less does not take the place of more");
}

#[test]
fn a_server_forgets_what_old_letters_say() {
    let mut mail = mail();
    let [inbox] = mail.mailboxes([Role::Inbox]);
    let file = |name: &str| {
        format!("--x\r\nContent-Type: text/csv; name={name}.csv\r\nContent-Disposition: attachment\r\n\r\n1,2\r\n")
    };
    let raw = |id: &str, says: &str| {
        format!(
            "From: mei@pens.example\r\nMessage-ID: <{id}>\r\nSubject: About {id}\r\nMIME-Version: 1.0\r\n\
             Content-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\n\r\n{says}\r\n{}{}--x--\r\n",
            file("one"),
            file("two")
        )
    };
    let now = lihua_core::now();
    let mut arrive = |id: &str, says: &str, days: i64, uid| {
        let letter = mime::read(raw(id, says).as_bytes(), now - days * DAY, Held::Whole).unwrap();
        let at = Some((inbox, uid));
        mail.store.arrive(&mail.account, &Letter { at, ..Letter::new(Role::Inbox, &letter) }).unwrap().message_id
    };
    let dear = "Dear Hua, this is long enough to fill what lists show of a letter. ".repeat(4);
    let old = arrive("ink", &format!("{dear}Zinnober"), 40, 1);
    let new = arrive("nibs", &format!("{dear}Kobalt"), 29, 2);
    let found = |store: &Store, words: &str| search(store, &Actor::User, words).len();
    let names = |store: &Store, id: &str| -> Vec<_> {
        let files = store.message(id).unwrap().attachments;
        files.into_iter().map(|file| (file.name, file.size, file.path.is_some())).collect()
    };
    let is_on_disk = |store: &Store| {
        let db = ["lihua.db", "lihua.db-wal"].map(|name| std::fs::read(store.dir().join(name)).unwrap_or_default());
        db.iter().any(|db| db.windows(8).any(|part| part.eq_ignore_ascii_case(b"zinnober")))
    };
    assert_eq!((found(&mail.store, "zinnober"), found(&mail.store, "kobalt")), (1, 1));
    let all = [("one.csv".to_owned(), Some(3), true), ("two.csv".to_owned(), Some(3), true)];
    assert_eq!(names(&mail.store, &old), all);

    // It does so once a day.
    let store = &mut mail.store;
    store.tidy(None).unwrap();
    store.tidy(Some(now - 40 * DAY + 3_600_000)).unwrap();
    assert_eq!(found(store, "zinnober"), 1);
    store.tidy(Some(now - 30 * DAY)).unwrap();
    assert_eq!((found(store, "zinnober"), found(store, "kobalt"), found(store, "two")), (0, 1, 2));
    assert_eq!((store.words(&old).unwrap(), store.words(&new).unwrap().is_some()), (None, true));
    let message = store.message(&old).unwrap();
    assert_eq!((message.held, &*message.subject), (Held::Nothing, "About ink"));
    assert!(message.snippet.starts_with("Dear Hua"));
    let known = [("one.csv".to_owned(), Some(3), false), ("two.csv".to_owned(), Some(3), false)];
    assert_eq!((names(store, &old), names(store, &new)), (known.to_vec(), all.to_vec()));
    assert!(!store.dir().join("files").join(&old).exists());

    // Somebody wants it again. Its beginning takes away nothing that is known.
    let account = mail.account.clone();
    assert_eq!(store.to_read(&account, 0, true, 9).unwrap(), []);
    let wanted = [old.clone(), new.clone(), "msg_nowhere".into()];
    assert_eq!(store.wait_for_words(&wanted).unwrap(), std::slice::from_ref(&old));
    assert_eq!(store.to_read(&account, 0, true, 9).unwrap(), [(old.clone(), inbox, 1)]);
    let cut = raw("ink", &format!("{dear}Zinnober")).replace("--x--\r\n", "").replace(&file("two"), "");
    let words = mime::read(cut.as_bytes(), 0, Held::Beginning);
    store.fill(&[(old.clone(), words)], false).unwrap();
    assert_eq!((found(store, "zinnober"), names(store, &old)), (1, known.to_vec()));
    assert_eq!(store.to_read(&account, 0, true, 9).unwrap(), []);

    // One that is nowhere else any more is gone for good.
    store.server_gone(inbox, &[1]).unwrap();
    store.tidy(Some(now - 30 * DAY)).unwrap();
    assert_eq!((found(store, "zinnober"), store.is_without_words(&old).unwrap()), (0, false));
    assert!(!is_on_disk(store), "nobody can read it in the files either");
}

#[test]
fn a_mail_service_is_asked_what_old_letters_say() {
    let mut mail = mail();
    let [inbox, archive] = mail.mailboxes([Role::Inbox, Role::Archive]);
    let (now, mut subjects) = (lihua_core::now(), vec![]);
    for (days, uid, role, from) in [
        (50, 5, Role::Archive, "tom@pens.example"),
        (40, 7, Role::Archive, "mei@pens.example"),
        (35, 2, Role::Inbox, "mei@pens.example"),
        (1, 9, Role::Inbox, "tom@pens.example"),
    ] {
        mail.clock = now - days * DAY;
        let at = (if role == Role::Inbox { inbox } else { archive }, uid);
        mail.receive_in(role, Some(at), &format!("day-{days}"), from, "", "Vermilion, two bottles");
        subjects.push(format!("About day-{days}"));
    }
    mail.store.tidy(Some(now - 30 * DAY)).unwrap();

    // Only where such letters are that may be meant.
    let asked = |mail: &Mail, actor: &Actor, text: &str| -> Vec<Vec<_>> {
        let questions = mail.store.questions(actor, Search { text, ..Search::default() }).unwrap();
        questions.into_iter().map(|question| question.mailboxes).collect()
    };
    assert_eq!(asked(&mail, &agent(), "bottles"), [[(archive, 5, 7), (inbox, 2, 2)]]);
    assert_eq!(asked(&mail, &agent(), "bottles from:tom"), [[(archive, 5, 5)]]);
    assert_eq!(asked(&mail, &agent(), "bottles in:inbox older_than:36d"), Vec::<Vec<_>>::new());
    assert_eq!(asked(&mail, &agent(), "from:mei subject:day"), Vec::<Vec<_>>::new());

    // What it says of one of the words goes together with what is known here of the
    // others, and does not matter where theirs are here.
    let found = |mail: &Mail, text: &str, number: usize| -> Vec<String> {
        let named = [(archive, vec![5, 7, 70]), (inbox, vec![2, 9])];
        let named = named.map(|(mailbox_id, uids)| Named { number, mailbox_id, uids });
        let search = Search { text, limit: 9, named: &named, ..Search::default() };
        mail.store.search(&agent(), search).unwrap().threads.into_iter().map(|thread| thread.subject).collect()
    };
    subjects.reverse();
    assert_eq!(found(&mail, "bottles", 0), subjects);
    assert_eq!(found(&mail, "jars", 0), subjects[1..]);
    assert_eq!(found(&mail, "about bottles from:mei", 1), subjects[1..3]);
    assert_eq!(found(&mail, "jars OR subject:day in:done", 0), subjects[2..]);
    assert_eq!(found(&mail, "about -bottles", 1), [""; 0]);
    assert_eq!(found(&mail, "about -jars", 1), subjects[..1]);

    let closed = mail.account_with("agentLevel", json!("off"));
    mail.order::<Value>(&Actor::User, closed);
    assert_eq!((asked(&mail, &agent(), "bottles").len(), found(&mail, "bottles", 0).len()), (0, 0));
}

#[test]
fn files_of_one_name_or_none_are_kept_apart() {
    let mut mail = mail();
    let files = [
        ("text/plain; name=quote.txt", "quote.txt"),
        ("text/plain; name=Quote.txt", "Quote.txt"),
        ("text/plain; name=2-quote.txt", "2-quote.txt"),
        ("image/*", "attachment-4.-"),
    ];
    let parts = files.map(|(mime, name)| {
        format!("--x\r\nContent-Type: {mime}\r\nContent-Disposition: attachment\r\n\r\nThis is {name}\r\n")
    });
    let parts = parts.concat();
    let raw = format!("From: mei@pens.example\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n{parts}--x--\r\n");
    let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
    let came = mail.store.arrive(&mail.account, &Letter::new(Role::Inbox, &letter)).unwrap();
    let kept = mail.store.message(&came.message_id).unwrap().attachments;
    let kept: Vec<_> = kept.into_iter().map(|f| (f.name, std::fs::read_to_string(f.path.unwrap()).unwrap())).collect();
    assert_eq!(kept, files.map(|(_, name)| (name.to_owned(), format!("This is {name}"))));
}

#[test]
fn files_are_found_by_who_they_went_between() {
    let mut mail = mail();
    let (mei, ann, hua) = ("mei@pens.example", "ann@old.example", "hua@lihua.example");
    for (role, from, to, file) in [
        (Role::Inbox, mei, hua, "offer"),
        (Role::Sent, hua, "ann@old.example, Mei <mei@pens.example>", "order"),
        (Role::Inbox, ann, hua, "nibs"),
        (Role::Trash, mei, hua, "leaflet"),
    ] {
        mail.clock += 60_000;
        let raw = format!(
            "From: {from}\r\nTo: {to}\r\nReply-To: office@old.example\r\nMessage-ID: <{file}>\r\nSubject: The {file}\r\n\
             Content-Type: text/csv; name={file}.csv\r\nContent-Disposition: attachment\r\n\r\n1,2\r\n"
        );
        let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
        mail.store.arrive(&mail.account, &Letter::new(role, &letter)).unwrap();
    }
    let with = |address: &str| {
        let files = mail.store.files_with(address).unwrap();
        files.into_iter().map(|it| (it.file.name, it.subject, it.outgoing)).collect::<Vec<_>>()
    };
    let [offer, order, nibs] =
        ["offer", "order", "nibs"].map(|it| (format!("{it}.csv"), format!("The {it}"), it == "order"));
    assert_eq!(with(mei), [order.clone(), offer]);
    assert_eq!(with(ann), [nibs, order]);
    // Where an answer would go has got nothing.
    assert_eq!(with("office@old.example"), []);
}

#[test]
fn files_that_are_saved_at_once_are_all_there() {
    let dir = tempfile::tempdir().unwrap();
    let (file, folder) = (dir.path().join("Invoice.pdf"), dir.path().join("Taxes"));
    std::fs::write(&file, "46.00").unwrap();
    let save = || copy_into(&folder, &file).unwrap();
    let saved = std::thread::scope(|scope| {
        let saves = [(); 8].map(|()| scope.spawn(save));
        HashSet::from(saves.map(|one| one.join().unwrap()))
    });
    assert_eq!(saved.len(), 8);
    assert!(saved.iter().all(|path| std::fs::read(path).unwrap() == b"46.00"));
}

#[test]
fn the_user_says_what_a_sender_is() {
    let mut mail = mail();
    mail.know("orders@bakery.example");
    let thread = mail.receive("1", "orders@bakery.example", "", "It is me, Ada, from the bakery");
    let sender = |mail: &Mail| mail.store.contact("orders@bakery.example").unwrap().unwrap().kind;
    assert_eq!((mail.store.thread(&thread).unwrap().kind, sender(&mail)), (Kind::Notice, Some(Kind::Notice)));
    let sort = Command::Sort { address: "orders@bakery.example".into(), kind: Kind::Person };
    mail.order::<Outcome>(&Actor::User, sort);
    assert_eq!((mail.store.thread(&thread).unwrap().kind, sender(&mail)), (Kind::Person, Some(Kind::Person)));

    // It decides what rings, too. A code is waited for all the same.
    mail.tell("people");
    let rings =
        |mail: &mut Mail, id: &str, from: &str, body: &str| mail.arrive(Role::Inbox, None, id, from, "", body).notify;
    assert!(rings(&mut mail, "2", "orders@bakery.example", "The cake is ready"));
    mail.know("noreply@bank.example");
    for address in ["orders@bakery.example", "noreply@bank.example"] {
        mail.order::<Outcome>(&Actor::User, Command::Sort { address: address.into(), kind: Kind::Notice });
    }
    assert!(!rings(&mut mail, "3", "orders@bakery.example", "The cake is ready"));
    assert!(rings(&mut mail, "4", "noreply@bank.example", "Your verification code is 482913"));
}

#[test]
fn whoever_writes_in_person_is_no_stranger_from_then_on() {
    let mut mail = mail();
    mail.receive("1", "orders@bakery.example", "", "It is me, Ada, from the bakery");
    let sort = Command::Sort { address: "orders@bakery.example".into(), kind: Kind::Person };
    mail.order::<Outcome>(&Actor::User, sort);
    let next = mail.receive("2", "orders@bakery.example", "", "The cake is ready");
    assert_eq!(mail.place(&next), Place::Inbox);

    // What waited in the screener waits no longer.
    let hello = mail.receive("3", "tom@pens.example", "", "Do you have a minute?");
    assert_eq!(mail.place(&hello), Place::Screener);
    let sort = Command::Sort { address: "tom@pens.example".into(), kind: Kind::Person };
    let sorted = mail.order::<Outcome>(&Actor::User, sort);
    assert_eq!(mail.place(&hello), Place::Inbox);
    mail.undo(&sorted.batch.unwrap());
    assert_eq!(mail.place(&hello), Place::Screener);
}

#[test]
fn whom_the_user_wrote_to_is_a_person_unless_the_letter_says_otherwise() {
    let mut mail = mail();
    let first = mail.receive("1", "orders@pens.example", "", "Your pens are on their way");
    let raw =
        "From: hua@lihua.example\r\nTo: orders@pens.example, no-reply@rail.example\r\nMessage-ID: <2>\r\n\r\nHello";
    let sent = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
    mail.store.arrive(&mail.account, &Letter::new(Role::Sent, &sent)).unwrap();
    let answer = mail.receive("3", "orders@pens.example", "", "Which blue did you mean?");
    let ticket = mail.receive("4", "no-reply@rail.example", "", "Your ticket");
    let kinds = [first, answer, ticket].map(|id| mail.store.thread(&id).unwrap().kind);
    assert_eq!(kinds, [Kind::Notice, Kind::Person, Kind::Notice]);
}

#[test]
fn what_nobody_answered_yet_is_with_whom_it_went_to() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let raw = "From: hua@lihua.example\r\nTo: Mei <mei@pens.example>\r\nMessage-ID: <1>\r\n\r\nLunch?";
    let sent = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
    let thread = mail.store.arrive(&mail.account, &Letter::new(Role::Sent, &sent)).unwrap().thread_id;
    assert_eq!(mail.store.thread(&thread).unwrap().address, "mei@pens.example");
    // It is still the user's letter, and stays when Mei goes.
    let place = mail.place(&thread);
    mail.order::<Outcome>(&Actor::User, Command::Block { address: "mei@pens.example".into() });
    assert_eq!(mail.place(&thread), place);
}

#[test]
fn agents_do_what_their_level_allows() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "mei@pens.example", "", "one");
    mail.allow(Level::Read);
    assert!(mail.act(&agent(), Change::Done, &thread).unwrap_err().contains("takes \"triage\""));

    mail.allow(Level::Send);
    let closed = mail.account_with("agentLevel", json!("read"));
    assert_eq!(mail.refused(&agent(), closed.clone()), "only the user can do this");
    mail.order::<()>(&Actor::User, closed);
    assert!(mail.act(&agent(), Change::Done, &thread).unwrap_err().contains("in Letters"));
    assert_eq!(mail.place(&thread), Place::Inbox);
    let blocked = mail.refused(&agent(), Command::Block { address: "mei@pens.example".into() });
    assert!(blocked.contains("in Letters"), "{blocked}");

    let threads = vec![ThreadRef { id: thread, seen: None }; 101];
    let many = mail.refused(&agent(), Command::Act { change: Change::Done, threads, reason: None });
    assert!(many.contains("100 at a time"), "{many}");
    let off = Map::from_iter([("agents".to_owned(), json!(false))]);
    mail.order::<()>(&Actor::User, Command::SetSettings { change: off });
    assert!(mail.store.check(&agent(), Level::Read, None).unwrap_err().to_string().contains("switched agents off"));
    assert!(mail.store.settings().unwrap().screener, "the other settings stay");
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
        let found = search(&mail.store, actor, "march").len();
        (listed, found, mail.store.arrived_after(actor, row, "").unwrap().len())
    };
    assert_eq!(seen(&mail, &agent), (2, 1, 1));
    let closed = mail.account_with("agentLevel", json!("off"));
    mail.order::<()>(&Actor::User, closed);
    assert_eq!(seen(&mail, &agent), (0, 0, 0));
    assert_eq!(seen(&mail, &Actor::User), (2, 1, 1));
    let closed = Filter { actor: agent, account_id: Some(mail.account.clone()), limit: 10, ..Filter::default() };
    assert!(mail.store.threads(&closed).is_err());
}

#[test]
fn agents_hear_of_nothing_that_was_done_in_an_account_closed_to_them() {
    let mut mail = mail();
    mail.know("lin@clinic.example");
    let draft = mail.draft(&Actor::User, "lawyer@papers.example");
    mail.send(&Actor::User, &draft, None);
    let log = |mail: &Mail, actor: &Actor| mail.store.activity(actor, false, 10).unwrap();
    let verbs: Vec<_> = log(&mail, &agent()).iter().map(|entry| entry.verb).collect();
    assert_eq!(verbs, [Verb::Send, Verb::Welcome, Verb::Welcome]);

    let closed = mail.account_with("agentLevel", json!("off"));
    mail.order::<()>(&Actor::User, closed);
    assert_eq!(log(&mail, &agent()), []);
    let welcome = log(&mail, &Actor::User).pop().unwrap();
    let undo = Command::Undo { id: welcome.batch };
    assert!(mail.refused(&agent(), undo).starts_with("nothing here is called"));
}

#[test]
fn the_user_sees_what_agents_read() {
    let mut mail = mail();
    let plan = mail.receive("plan", "Tom <tom@pens.example>", "", "See the file");
    let read = |mail: &mut Mail, actor: &Actor| {
        let list = Reading::List(View::Folder("Travel".into()));
        let all = [list, Reading::Search(" plan".into()), Reading::Open(plan.clone())];
        mail.store.note_readings(actor, all.into()).unwrap();
        mail.store.agents_at_work(9).unwrap()
    };
    assert_eq!(read(&mut mail, &Actor::User), [], "what the user reads is nobody's business");
    let log = read(&mut mail, &agent());
    let said: Vec<_> = log.iter().map(|it| (it.verb, &*it.subject, it.folder.as_deref())).collect();
    let list = (Verb::List, "Travel", Some("Travel"));
    assert_eq!(said, [(Verb::Open, "About plan", None), (Verb::Search, "plan", None), list]);
    assert_eq!((log[0].thread_id.as_ref(), &*log[0].who), (Some(&plan), "Tom"));

    // The same again is worth a word only once there is more to read.
    assert_eq!(read(&mut mail, &agent()).len(), 3);
    mail.clock = lihua_core::now();
    mail.receive("more", "Tom <tom@pens.example>", "plan", "And this one");
    assert_eq!(read(&mut mail, &agent()).len(), 4);

    // Nothing was done to anything by that.
    assert_eq!(mail.store.activity(&agent(), false, 9).unwrap(), []);
    assert_eq!(mail.store.thread_activity(&plan, 9).unwrap(), []);
    assert_eq!(mail.store.last_batch(&agent()).unwrap(), None);
}

#[test]
fn what_was_attached_is_what_is_sent() {
    let mut mail = mail();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("offer.txt");
    std::fs::write(&path, "one").unwrap();
    let file = mail.store.attach(&path).unwrap();
    std::fs::write(&path, "another").unwrap();
    assert_eq!((file.name.as_str(), file.size), ("offer.txt", Some(3)));
    let write = Write { files: vec![file.clone()], ..mail.letter("tom@pens.example") };
    let draft = mail.write(&Actor::User, None, write);
    let sent = mime::read(&mail.store.compose(&draft.id).unwrap().raw, mail.clock, Held::Whole).unwrap();
    assert_eq!((&*sent.files[0].name, &*sent.files[0].data), ("offer.txt", &b"one"[..]));

    assert!(mail.store.attach(folder.path()).is_err(), "a folder is no file");
    assert!(mail.store.file("fil_../../lihua.db").is_err());
    // As long as a draft has it, it stays, and for an hour longer.
    let kept = mail.store.file(&file.id).unwrap();
    let hours_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    std::fs::set_times(kept.parent().unwrap(), std::fs::FileTimes::new().set_modified(hours_ago)).unwrap();
    mail.store.tidy(None).unwrap();
    assert!(kept.exists());
    mail.order::<()>(&Actor::User, Command::Discard { draft: draft.version });
    mail.store.tidy(None).unwrap();
    assert!(!kept.exists());
}

#[test]
fn what_the_user_wrote_is_never_lost() {
    let mut mail = mail();
    let letter = |mail: &Mail, body: &str| Write { body: body.into(), ..mail.letter("tom@pens.example") };
    let (first, second) = (letter(&mail, "Dear Tom"), letter(&mail, "Dear Tom, come in spring"));
    let draft = mail.write(&agent(), None, first);
    let theirs = mail.write(&agent(), Some(&draft), second);
    assert_eq!((&theirs.id, &*theirs.body), (&draft.id, "Dear Tom, come in spring"));

    // The user goes on writing what they had before them.
    let words = letter(&mail, "Tom, come in autumn");
    let mine = mail.write(&Actor::User, Some(&draft), words.clone());
    assert_ne!(mine.id, theirs.id);
    let mine = mail.write(&Actor::User, Some(&mine), letter(&mail, "Tom, come in October"));
    let bodies: Vec<_> = mail.store.drafts().unwrap().into_iter().map(|draft| draft.body).collect();
    assert_eq!(bodies, ["Tom, come in October", "Dear Tom, come in spring"]);
    // An agent has to look again first.
    let over = Command::Write { over: Some(draft.version), write: words.clone(), reason: None };
    assert!(mail.refused(&agent(), over).contains("has changed"));

    // Nor is it lost when the letter was sent or thrown away elsewhere.
    mail.send(&Actor::User, &mine.id, None);
    assert_ne!(mail.write(&Actor::User, Some(&mine), words.clone()).id, mine.id);
    mail.order::<()>(&Actor::User, Command::Discard { draft: theirs.version.clone() });
    assert_eq!(mail.write(&Actor::User, Some(&theirs), words).body, "Tom, come in autumn");
}

#[test]
fn the_user_has_a_minute_to_stop_what_an_agent_sends() {
    let mut mail = mail();
    let draft = mail.draft(&agent(), "tom@pens.example");
    let asked = lihua_core::now();
    let sending = mail.send(&agent(), &draft, Some(asked + 1000));
    let at = sending.send_at.unwrap();
    assert_eq!((sending.state, sending.agent.as_deref()), (DraftState::Queued, Some("claude-code")));
    assert!(at >= asked + 60_000);
    mail.store.hurry_drafts().unwrap();
    assert!(mail.store.due_drafts(at - 1).unwrap().is_empty());
    assert_eq!(mail.store.due_drafts(at).unwrap().len(), 1);

    // Stopped, it is left to them like what an agent has only written.
    let stopped = mail.unsend(&draft);
    assert_eq!((stopped.state, mail.store.counts(None).unwrap().waiting), (DraftState::Waiting, 1));
    assert_eq!(mail.store.take_draft(&mail.account, at).unwrap(), None);

    // Or they let it go at once, and it is theirs.
    mail.send(&agent(), &draft, None);
    let gone = mail.send(&Actor::User, &draft, None);
    assert_eq!((gone.agent, gone.send_at <= Some(lihua_core::now())), (None, true));
    assert!(mail.store.take_draft(&mail.account, gone.send_at.unwrap()).unwrap().is_some());
}

#[test]
fn what_the_user_said_no_to_is_written_anew_before_it_is_sent() {
    let mut mail = mail();
    let draft = mail.draft(&agent(), "tom@pens.example");
    let version = |mail: &Mail| mail.store.draft(&draft).unwrap().version;
    let decline = Command::Decline { draft: version(&mail), feedback: "Warmer, please".into() };
    assert_eq!(mail.refused(&agent(), decline.clone()), "only the user can do this");
    let declined = mail.order::<Draft>(&Actor::User, decline.clone());
    assert_eq!(declined.feedback.as_deref(), Some("Warmer, please"));
    let back = mail.order::<Draft>(&Actor::User, Command::Reconsider { draft: declined.version });
    assert_eq!((back.state, back.feedback), (DraftState::Waiting, None));

    let declined = mail.order::<Draft>(&Actor::User, Command::Decline { draft: back.version, feedback: "No".into() });
    let same = Command::Send { draft: declined.version.clone(), at: None, reason: None };
    assert!(mail.refused(&agent(), same).contains("is declined"));
    let warmer = mail.letter("tom@pens.example");
    let warmer = mail.write(&agent(), Some(&declined), warmer);
    assert_eq!((warmer.state, warmer.feedback), (DraftState::Waiting, None));
    assert_eq!(mail.send(&agent(), &draft, None).state, DraftState::Queued);

    let users = mail.draft(&Actor::User, "mei@pens.example");
    let send = Command::Send { draft: mail.store.draft(&users).unwrap().version, at: None, reason: None };
    assert!(mail.refused(&agent(), send).contains("does not belong to"));
}

#[test]
fn an_answer_waits_only_as_long_as_its_letter_does() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "mei@pens.example", "", "Lunch on Friday?");
    let letter = mail.store.messages(&thread).unwrap().remove(0);
    let write = Write { body: "Gladly".into(), ..mail.store.reply(&letter, false).unwrap() };
    mail.write(&agent(), None, write);
    let waits = |mail: &Mail| {
        let shown = mail.store.thread(&thread).unwrap().draft.is_some();
        (mail.store.drafts_at_hand().unwrap().len(), mail.store.counts(None).unwrap().waiting, shown)
    };
    assert_eq!(waits(&mail), (1, 1, true));

    // An agent that files the letter leaves the answer to the user.
    std::thread::sleep(std::time::Duration::from_millis(2));
    mail.act(&agent(), Change::Done, &thread).unwrap();
    assert_eq!(waits(&mail), (1, 1, true));
    mail.act(&Actor::User, Change::Inbox, &thread).unwrap();

    // The user files it, and with it goes the answer, but not for good.
    let batch = mail.act(&Actor::User, Change::Done, &thread).unwrap();
    assert_eq!(waits(&mail), (0, 0, false));
    assert_eq!(mail.store.thread_drafts(&thread).unwrap().len(), 1);
    mail.undo(&batch);
    assert_eq!(waits(&mail), (1, 1, true));

    // They have answered by themselves.
    let forward = Write { to: vec![Person::new("", "tom@pens.example")], ..mail.store.forward(&letter).unwrap() };
    let forward = mail.write(&agent(), None, forward).id;
    mail.clock = lihua_core::now();
    mail.receive_in(Role::Sent, None, "2", "hua@lihua.example", "1", "See you there");
    // That Tom gets the letter is another matter.
    assert_eq!(waits(&mail), (1, 1, true));
    assert_eq!(mail.store.drafts_at_hand().unwrap()[0].id, forward);
}

#[test]
fn the_user_sends_what_they_have_seen() {
    let mut mail = mail();
    let draft = mail.draft(&agent(), "tom@pens.example");
    let seen = mail.store.draft(&draft).unwrap();
    let other = mail.letter("mei@pens.example");
    mail.write(&agent(), Some(&seen), other);
    let refused = mail.refused(&Actor::User, Command::Send { draft: seen.version, at: None, reason: None });
    assert_eq!(refused, "this letter has changed since you looked at it");
    assert_eq!(mail.store.draft(&draft).unwrap().state, DraftState::Waiting);
    assert_eq!(mail.send(&Actor::User, &draft, None).state, DraftState::Queued);
}

#[test]
fn where_a_letter_goes_is_only_asked_when_it_is_sent() {
    let mut mail = mail();
    let printer = mail.draft(&Actor::User, "printer@office");
    assert_eq!(mail.send(&Actor::User, &printer, None).state, DraftState::Queued);
    let letter = mail.letter("mei at pens");
    let draft = mail.write(&Actor::User, None, letter).version;
    let why = mail.refused(&Actor::User, Command::Send { draft, at: None, reason: None });
    assert!(why.contains("is no mail address"), "{why}");
}

#[test]
fn only_the_user_sends_again_what_may_have_gone_out() {
    let mut mail = mail();
    let draft = mail.draft(&agent(), "hua@lihua.example");
    let at = mail.send(&agent(), &draft, None).send_at.unwrap();
    assert!(mail.store.take_draft(&mail.account, at).unwrap().is_some());
    mail.store.recover_drafts().unwrap();
    let unsure = mail.store.draft(&draft).unwrap();
    assert_eq!(unsure.state, DraftState::Unsure);
    let again = Command::Send { draft: unsure.version, at: None, reason: None };
    assert!(mail.refused(&agent(), again).contains("only the user"));
    assert_eq!(mail.send(&Actor::User, &draft, None).state, DraftState::Queued);
}

#[test]
fn a_letter_that_was_put_off_is_not_taken() {
    let mut mail = mail();
    let draft = mail.draft(&Actor::User, "mei@pens.example");
    let at = mail.send(&Actor::User, &draft, None).send_at.unwrap();
    assert_eq!(mail.store.due_drafts(at).unwrap().len(), 1);
    // Before it is taken, the user sends it tomorrow and from elsewhere.
    let work = mail.store.add_account("hua@work.example", "Li Hua", "Work", None).unwrap().id;
    let back = mail.unsend(&draft);
    let logged = mail.store.activity(&Actor::User, false, 1).unwrap().remove(0);
    assert_eq!((logged.verb, logged.undone), (Verb::Send, true));
    let write = Write { account_id: work.clone(), from: "hua@work.example".into(), ..mail.letter("mei@pens.example") };
    mail.write(&Actor::User, Some(&back), write);
    mail.send(&Actor::User, &draft, Some(at + DAY));
    assert_eq!(mail.store.take_draft(&mail.account, at + DAY).unwrap(), None);
    assert_eq!(mail.store.take_draft(&work, at).unwrap(), None);
    assert_eq!(mail.store.take_draft(&work, at + DAY).unwrap().unwrap().account_id, work);
}

#[test]
fn a_letter_on_its_way_cannot_be_thrown_away() {
    let mut mail = mail();
    let draft = mail.draft(&Actor::User, "mei@pens.example");
    let version = mail.send(&Actor::User, &draft, None).version;
    // The engine takes it just as the user throws it away.
    let engine = rusqlite::Connection::open(mail.store.dir().join("lihua.db")).unwrap();
    engine.execute_batch("BEGIN IMMEDIATE; UPDATE drafts SET state = 'sending'").unwrap();
    std::thread::scope(|scope| {
        let discard = Command::Discard { draft: version };
        let thrown = scope.spawn(|| mail.store.order::<()>(&Actor::User, discard));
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
    let back = mail.unsend(&draft);
    assert_eq!((back.state, back.error), (DraftState::Editing, None));
    let friday = lihua_core::now() + 3 * DAY;
    mail.send(&Actor::User, &draft, Some(friday));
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
    let draft = mail.write(&Actor::User, None, write).id;
    mail.send_and_take(&draft);
    let outgoing = mail.store.compose(&draft).unwrap();
    assert_eq!(outgoing.recipients, ["mei@pens.example"]);
    mail.store.draft_went_out(&draft, &outgoing.rfc_id).unwrap();
    // Until it is there it is on its way, whatever happens to Lihua now.
    mail.store.recover_drafts().unwrap();
    assert_eq!(mail.store.thread_drafts(&thread).unwrap()[0].state, DraftState::Sending);
    let copy = mime::read(&outgoing.raw, lihua_core::now(), Held::Whole).unwrap();
    let sent = mail.store.file_draft(&draft, &copy).unwrap();
    assert_eq!((sent.thread_id, mail.store.drafts().unwrap()), (thread.clone(), vec![]));

    let messages = mail.store.messages(&thread).unwrap();
    assert_eq!(messages.len(), 2);
    assert!(messages[1].outgoing && !messages[1].unread);
    assert_eq!(messages[1].text, "Yes!\nAt noon", "the quoted part is not repeated");
    assert_eq!(mail.store.draft(&draft).unwrap().state, DraftState::Sent);
    // The copy the server files under Sent is the same message.
    assert!(!mail.store.arrive(&mail.account, &Letter::new(Role::Sent, &copy)).unwrap().fresh);
    assert_eq!(mail.store.contacts("me", 5).unwrap()[0].sent, 1);

    // Among what was sent it keeps the user's own words, whatever comes back.
    mail.clock = lihua_core::now();
    mail.receive("2", "Mei <mei@pens.example>", "1", "See you there");
    let sent = mail.store.threads(&Filter { view: View::Sent, limit: 5, ..Filter::default() }).unwrap();
    assert_eq!((sent[0].count, sent[0].snippet.as_str()), (3, "Yes! At noon"));
    assert_eq!((&sent[0].senders, &sent[0].recipients), (&vec!["".into(), "Mei".into()], &vec!["Mei".into()]));
}

#[test]
fn a_letter_nobody_answers_comes_back() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    mail.clock = lihua_core::now() - DAY;
    let friday = lihua_core::now() + 3 * DAY;
    let post = |mail: &mut Mail, write: Write, meanwhile: &dyn Fn(&mut Mail)| {
        let draft = mail.write(&Actor::User, None, Write { remind_at: Some(friday), ..write }).id;
        mail.send_and_take(&draft);
        meanwhile(mail);
        let Outgoing { raw, rfc_id, .. } = mail.store.compose(&draft).unwrap();
        mail.store.draft_went_out(&draft, &rfc_id).unwrap();
        let sent = mime::read(&raw, lihua_core::now(), Held::Whole).unwrap();
        (mail.store.file_draft(&draft, &sent).unwrap().thread_id, sent)
    };
    let waits = |mail: &Mail, id: &str| {
        let thread = mail.store.thread(id).unwrap();
        (thread.place, thread.later_until)
    };
    let new = mail.letter("mei@pens.example");
    let (sent, copy) = post(&mut mail, new, &|_| {});
    assert_eq!(waits(&mail, &sent), (Place::Later, Some(friday)));
    // It does so wherever the server has the letter: on Gmail in All Mail as well.
    let places = [Role::Sent, Role::Archive];
    let folders = mail.mailboxes(places);
    for (role, folder) in places.into_iter().zip(folders) {
        mail.store.arrive(&mail.account, &Letter { at: Some((folder, 1)), ..Letter::new(role, &copy) }).unwrap();
    }
    for folder in folders {
        mail.store.server_gone(folder, &[1]).unwrap();
        mail.store.settle(&mail.account).unwrap();
        assert_eq!(waits(&mail, &sent), (Place::Later, Some(friday)));
    }

    // An answer brings it back at once, and one that crosses it leaves it in the inbox.
    let answer = |mail: &mut Mail, id: &str| {
        let thread = mail.receive(id, "Mei <mei@pens.example>", "", "Lunch?");
        let question = mail.store.messages(&thread).unwrap().remove(0);
        (thread, Write { body: "Yes".into(), ..mail.store.reply(&question, false).unwrap() })
    };
    let (lunch, write) = answer(&mut mail, "1");
    assert_eq!(post(&mut mail, write, &|_| {}).0, lunch);
    assert_eq!(waits(&mail, &lunch), (Place::Later, Some(friday)));
    mail.receive("2", "Mei <mei@pens.example>", "1", "Good");
    assert_eq!(waits(&mail, &lunch), (Place::Inbox, None));
    let (tea, write) = answer(&mut mail, "3");
    // Whatever time her clock says it is.
    let cross = |mail: &mut Mail| drop(mail.receive("4", "Mei <mei@pens.example>", "3", "Or tea?"));
    post(&mut mail, write, &cross);
    assert_eq!(waits(&mail, &tea), (Place::Inbox, None));

    // The app puts it off right away, and the user may think again before the letter has left.
    let (walk, write) = answer(&mut mail, "5");
    let think = |mail: &mut Mail| {
        for until in [Some(friday), None] {
            mail.act(&Actor::User, Change::Later { until }, &walk).unwrap();
        }
    };
    post(&mut mail, write, &think);
    assert_eq!(waits(&mail, &walk), (Place::Later, None));

    assert_eq!(mail.store.wake(friday).unwrap(), [sent]);
    // Nobody can have answered a letter that has not left, or can still be taken back.
    for (remind, at) in [(friday, Some(friday + DAY)), (lihua_core::now() + 1000, None)] {
        let early = Write { remind_at: Some(remind), ..mail.letter("mei@pens.example") };
        let draft = mail.write(&Actor::User, None, early).version;
        assert!(mail.store.order::<Draft>(&Actor::User, Command::Send { draft, at, reason: None }).is_err());
    }
}

#[test]
fn people_are_offered_before_machines() {
    let mut mail = mail();
    mail.receive("1", "Pens Online <no-reply@pens.example>", "", "Your order");
    mail.receive("2", "Pens Online <no-reply@pens.example>", "", "On its way");
    mail.receive("3", "Penny <penny@ink.example>", "", "Lunch?");
    mail.receive("4", "林晓明 <lin@ink.example>", "", "吃饭吗？");
    let offered = |text| -> Vec<_> { mail.store.contacts(text, 5).unwrap().into_iter().map(|c| c.name).collect() };
    assert_eq!(offered("pen"), ["Penny", "Pens Online"]);
    assert_eq!(offered("晓明"), ["林晓明"], "by their given name");
}

#[test]
fn a_company_is_looked_for_by_its_domain() {
    let mut mail = mail();
    for (i, from) in ["alerts@post.bank.example", "news@bank.example", "banker@pens.example"].iter().enumerate() {
        mail.receive(&i.to_string(), from, "", "hi");
    }
    let found = |text: &str| -> Vec<String> {
        let found = mail.store.correspondents(text, 3).unwrap().into_iter();
        found.map(|one| one.domain.unwrap_or(one.contact.address)).collect()
    };
    assert_eq!(found("bank")[0], "bank.example");
    assert_eq!(found("bank").len(), 3);
    assert_eq!(found("pens"), ["banker@pens.example"], "it has a single address");
    assert_eq!(search(&mail.store, &Actor::User, "from:bank.example").len(), 2);
}

#[test]
fn a_forward_takes_the_pictures_along_and_an_answer_names_them() {
    let mut mail = mail();
    let raw = "From: mei@pens.example\r\nMessage-ID: <1>\r\nContent-Type: multipart/related; boundary=x\r\n\r\n\
               --x\r\nContent-Type: text/html\r\n\r\n<p>Look: <img src=\"cid:cat@pens\" alt=\"a cat\"></p>\r\n\
               --x\r\nContent-Type: image/png; name=cat.png\r\nContent-ID: <cat@pens>\r\n\r\npng\r\n--x--\r\n";
    let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
    let came = mail.store.arrive(&mail.account, &Letter::new(Role::Inbox, &letter)).unwrap();
    let message = mail.store.message(&came.message_id).unwrap();
    let sent = |mail: &mut Mail, write: Write| {
        let write = Write { to: vec![Person::new("", "tom@pens.example")], body: "See below".into(), ..write };
        let draft = mail.write(&Actor::User, None, write).id;
        mime::read(&mail.store.compose(&draft).unwrap().raw, mail.clock, Held::Whole).unwrap()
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
fn what_was_drawn_is_passed_on_as_it_was_drawn() {
    let mut mail = mail();
    let raw = "From: Lamps <news@lamps.example>\r\nMessage-ID: <1>\r\nSubject: New lamps\r\n\
               Content-Type: multipart/related; boundary=x\r\n\r\n\
               --x\r\nContent-Type: text/html\r\n\r\n<html><head><title>Lamps</title><style>.wide{width:600px}</style></head>\
               <body bgcolor=\"#f4f4f4\"><table class=\"wide\" bgcolor=\"#ffffff\"><tr><td><script>count()</script>\
               <img src=\"cid:logo@lamps\" width=\"80\"><img src=\"https://lamps.example/lamp.png\" width=\"600\" height=\"300\">\
               <h1>New lamps</h1><p>They are here.</p><img src=\"https://lamps.example/opened.gif\" width=\"1\" height=\"1\">\
               </td></tr></table></body></html>\r\n\
               --x\r\nContent-Type: image/png; name=logo.png\r\nContent-ID: <logo@lamps>\r\n\r\npng\r\n--x--\r\n";
    let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
    let came = mail.store.arrive(&mail.account, &Letter::new(Role::Inbox, &letter)).unwrap();
    let message = mail.store.message(&came.message_id).unwrap();
    let start = mail.store.forward(&message).unwrap();
    let write = Write { to: vec![Person::new("", "tom@pens.example")], body: "The *left* one?".into(), ..start };
    let draft = mail.write(&Actor::User, None, write).id;

    let sent = mime::read(&mail.store.compose(&draft).unwrap().raw, mail.clock, Held::Whole).unwrap();
    assert_eq!(sent.files.iter().map(|file| file.content_id.as_deref()).collect::<Vec<_>>(), [Some("logo@lamps")]);
    let page = sent.html.unwrap();
    for part in [
        "<head><meta charset=\"utf-8\"><style>.wide{width:600px}</style></head><body><p>The <em>left</em> one?</p>",
        "---------- Forwarded message ---------<br>From: Lamps &lt;news@lamps.example&gt;",
        "<td bgcolor=\"#f4f4f4\">",
        "src=\"cid:logo@lamps\"",
        "src=\"https://lamps.example/lamp.png\"",
    ] {
        assert!(page.contains(part), "{part}: {page}");
    }
    assert!(!page.contains("count()") && !page.contains("opened.gif"), "{page}");
    assert!(sent.text.contains("The left one?") && sent.text.contains("They are here."), "{}", sent.text);
}

/// The drafts that lie at the mail service, as another mail program finds them there and puts them back. Each time they
/// have a new uid.
struct Elsewhere {
    mailbox: i64,
    uid: u32,
}

impl Elsewhere {
    /// Puts a draft there. Gives its copy, and what the message says.
    fn put(&mut self, mail: &mut Mail, draft: &Draft) -> (DraftCopy, String) {
        let (copy, raw) = mail.store.copy(draft).unwrap();
        self.uid += 1;
        mail.store.copy_is_at(&copy, (self.mailbox, self.uid)).unwrap();
        (copy, String::from_utf8(raw).unwrap())
    }

    /// The other program writes over it.
    fn write(&mut self, mail: &mut Mail, over: &DraftCopy, raw: &str) {
        let written = mime::read(raw.as_bytes(), lihua_core::now(), Held::Whole).unwrap();
        self.uid += 1;
        mail.store.take_in(&mail.account, (self.mailbox, self.uid), &written, Some(over)).unwrap();
    }
}

#[test]
fn a_draft_comes_back_from_another_program_as_it_was() {
    let mut mail = mail();
    let mut elsewhere = Elsewhere { mailbox: mail.mailboxes([Role::Drafts])[0], uid: 0 };
    mail.store.sign_with(None, "Li Hua\n\nLetters & Co", false, vec![]).unwrap();
    let raw = "From: Mei <mei@pens.example>\r\nTo: hua@lihua.example\r\nMessage-ID: <1>\r\nSubject: Tea\r\n\
               Content-Type: multipart/mixed; boundary=x\r\n\r\n\
               --x\r\nContent-Type: text/html\r\n\r\n<p>Dear Hua,</p><p>Tea at <b>five</b>?</p>\r\n\
               --x\r\nContent-Disposition: attachment; filename=map.txt\r\n\r\nleft\r\n--x--\r\n";
    let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
    let came = mail.store.arrive(&mail.account, &Letter::new(Role::Inbox, &letter)).unwrap();
    let message = mail.store.message(&came.message_id).unwrap();

    let blank = Write { to: vec![], subject: String::new(), body: String::new(), ..mail.letter("") };
    let answer = mail.store.reply(&message, true).unwrap();
    let forward = mail.store.forward(&message).unwrap();
    let new = Write { cc: vec![Person::new("Tom", "tom@pens.example")], ..mail.letter("mei@pens.example") };
    for write in [blank, new, answer, forward] {
        let is_blank = write.to.is_empty() && write.subject.is_empty();
        let body = if is_blank { "" } else { "**注意**：yes\n\n- one\n- two" };
        let write = Write { bcc: vec![Person::new("", "ann@pens.example")], body: body.into(), ..write };
        let was = mail.write(&Actor::User, None, write);
        let (copy, raw) = elsewhere.put(&mut mail, &was);
        assert!(raw.contains("Bcc: <ann@pens.example>"), "its author sees all whom it goes to: {raw}");
        elsewhere.write(&mut mail, &copy, &raw);
        let is = mail.store.draft(&was.id).unwrap();
        let about = |draft: &Draft| (draft.kind, draft.message_id.clone(), draft.thread_id.clone(), draft.from.clone());
        let to = |draft: &Draft| (draft.to.clone(), draft.cc.clone(), draft.bcc.clone());
        let says = |draft: &Draft| (draft.subject.clone(), draft.body.clone(), draft.files.len());
        assert_eq!((about(&is), to(&is), says(&is)), (about(&was), to(&was), says(&was)));
        assert!(mail.store.uncopied(&mail.account).unwrap().is_empty(), "it is there as it is here");
        assert!(mail.store.stale_copies(&mail.account).unwrap().is_empty());
    }
    assert_eq!(mail.store.drafts().unwrap().len(), 4);

    // What is put into a quote stays, be it one sign. It is quoted once all the same.
    let picture = "<img src=3D\"cid:map\" alt=3D\"map.png\">";
    for (put, stays) in [("!", "Tea at **five**?!"), (picture, "Tea at **five**?\\[image: map.png\\]")] {
        let answer = mail.store.reply(&message, false).unwrap();
        let was = mail.write(&Actor::User, None, Write { body: "Yes".into(), ..answer });
        let (copy, raw) = elsewhere.put(&mut mail, &was);
        elsewhere.write(&mut mail, &copy, &raw.replace("</strong>?", &format!("</strong>?{put}")));
        let is = mail.store.draft(&was.id).unwrap();
        assert!(is.body.starts_with("Yes\n\n") && is.body.ends_with(stays), "{}", is.body);
        assert_eq!((is.message_id, is.thread_id), (None, was.thread_id));
        let sent = mime::read(&mail.store.compose(&was.id).unwrap().raw, mail.clock, Held::Whole).unwrap();
        assert_eq!(sent.references, ["1"]);
        assert_eq!([&*sent.text, &*sent.history].concat().matches("Tea at").count(), 1);
    }

    // So do a picture under the signature and a file that Gmail names like one.
    let answer = mail.store.reply(&message, false).unwrap();
    let was = mail.write(&Actor::User, None, Write { body: "Yes".into(), ..answer });
    let (copy, raw) = elsewhere.put(&mut mail, &was);
    let mixed = "MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=y\r\n\r\n--y\r\n";
    let raw = raw.replace("Co</p>", &format!("Co{picture}</p>")).replace("MIME-Version: 1.0\r\n", mixed)
        + "\r\n--y\r\nContent-Type: image/png; name=map.png\r\nContent-ID: <map>\r\n\r\npng\r\n\
           --y\r\nContent-Type: text/calendar; name=tea.ics\r\nContent-ID: <f_1>\r\n\r\nBEGIN:VCALENDAR\r\nMETHOD:REQUEST\r\n\
           BEGIN:VEVENT\r\nUID:1\r\nDTSTART:20270302T090000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n--y--\r\n";
    elsewhere.write(&mut mail, &copy, &raw);
    let is = mail.store.draft(&was.id).unwrap();
    assert!(
        is.body.starts_with("Yes\n\n") && is.body.ends_with(&format!("![map.png]({})", is.files[0].id)),
        "{}",
        is.body
    );
    assert_eq!(is.message_id, was.message_id);
    assert_eq!(is.files.iter().map(|file| &*file.name).collect::<Vec<_>>(), ["map.png", "tea.ics"]);

    // Outlook quotes in its own way. The same words without a quote are the author's own.
    let words = "<p>Dear Hua,</p><p>Tea at <b>five</b>?</p>";
    let quote = format!("<p>Yes</p><hr><p>From: Mei<br>Sent: Monday<br>To: Hua<br>Subject: Tea</p>{words}");
    for (page, says, quotes) in [(&*quote, "Yes", true), (words, "Dear Hua,\n\nTea at **five**?", false)] {
        let answer = mail.store.reply(&message, false).unwrap();
        let was = mail.write(&Actor::User, None, Write { body: "Yes".into(), ..answer });
        let (copy, _) = elsewhere.put(&mut mail, &was);
        let raw =
            format!("Message-ID: <2>\r\nReferences: <1>\r\nSubject: Re: Tea\r\nContent-Type: text/html\r\n\r\n{page}");
        elsewhere.write(&mut mail, &copy, &raw);
        let is = mail.store.draft(&was.id).unwrap();
        assert_eq!((&*is.body, is.message_id), (says, was.message_id.filter(|_| quotes)));
    }
}

#[test]
fn a_letter_ends_with_the_signature_that_was_picked() {
    let mut mail = mail();
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("logo.png"), "logo").unwrap();
    let logo = mail.store.attach(&folder.path().join("logo.png")).unwrap();
    let says = format!("**Li Hua**\n\n![logo.png]({}?width=40)", logo.id);
    let first = mail.store.sign_with(None, &says, false, vec![logo.clone()]).unwrap();
    let page = "<html><head><title>Me</title></head><body style=\"color:red\"><table><tr><td>\
                <img src='data:image/png;base64,\n bG9nbw==' width=40><td>Hua</table><script>x()</script>";
    let own = mail.store.sign_with(None, page, true, vec![]).unwrap();
    // By its id: two that were made in the same moment stand in any order.
    let kept = |mail: &Mail| mail.store.signatures().unwrap().into_iter().find(|it| it.id == own).unwrap();
    let sent = |mail: &mut Mail, body: &str, signature: Option<&str>| {
        let signature = signature.map(str::to_owned);
        let draft =
            mail.write(&Actor::User, None, Write { signature, body: body.into(), ..mail.letter("mei@pens.example") });
        let sent = mime::read(&mail.store.compose(&draft.id).unwrap().raw, mail.clock, Held::Whole).unwrap();
        let files = sent.files.iter().map(|it| (it.name.clone(), it.inline, it.data.clone())).collect::<Vec<_>>();
        (sent.text, sent.html.unwrap(), files)
    };

    // The first one is that of every account.
    let (text, html, files) = sent(&mut mail, "Hi", None);
    assert_eq!(text, "Hi\n\n-- \n\nLi Hua\n\n[image: logo.png]");
    assert_eq!(
        html,
        format!(
            "<p>Hi</p><div class=\"lihua_signature\" style=\"margin-top:1em\"><div style=\"color:#777\">\r\n\
             <p style=\"margin:0\"><strong>Li Hua</strong></p>\r\n<p style=\"margin:0\">\
             <img style=\"max-width:100%;height:auto\" src=\"cid:{}\" alt=\"logo.png\" width=\"40\"></p>\r\n</div></div>",
            logo.id
        )
    );
    assert_eq!(files, [("logo.png".to_owned(), true, b"logo".to_vec())]);

    // One's own page goes out as it is, but for what runs in it, and its pictures go along.
    let (text, html, files) = sent(&mut mail, "Hi", Some(&own));
    let picture = kept(&mail).files[0].clone();
    assert_eq!(text, "Hi\n\n-- \n\n[image]\n\nHua");
    let begins = "<p>Hi</p><div class=\"lihua_signature\" style=\"margin-top:1em\"><div style=\"color:red\"><table>";
    assert!(html.starts_with(begins), "{html}");
    assert!(html.contains(&format!("<img src=\"cid:{}\" width=\"40\">", picture.id)), "{html}");
    assert!(!html.contains("x()") && !html.contains("Me<"), "{html}");
    assert_eq!(files, [(picture.name.clone(), true, b"logo".to_vec())]);

    // None is a choice as well, and a letter that is signed already has one.
    assert_eq!(sent(&mut mail, "Hi", Some("")).0, "Hi");
    assert_eq!(sent(&mut mail, "Hi\n\n\\--\n\nHua", None).0, "Hi\n\n--\n\nHua");

    // What is changed in a page keeps its pictures, as long as that shows them.
    let Signature { body, files, .. } = kept(&mail);
    mail.store.sign_with(Some(own.clone()), &body.replace("Hua", "Li Hua"), true, files.clone()).unwrap();
    assert_eq!(kept(&mail).files, files);
    mail.store.sign_with(Some(own.clone()), "<b>Hua</b>", true, files).unwrap();
    assert_eq!(kept(&mail).files, []);

    mail.order::<()>(&Actor::User, Command::DropSignature { id: first });
    assert_eq!(sent(&mut mail, "Hi", None).0, "Hi");
    assert_eq!(sent(&mut mail, "Hi", Some(&own)).0, "Hi\n\n-- \n\nHua");

    std::fs::write(folder.path().join("photo.png"), vec![0; 2 << 20]).unwrap();
    let photo = mail.store.attach(&folder.path().join("photo.png")).unwrap();
    let error = mail.store.sign_with(None, &format!("![photo.png]({})", photo.id), false, vec![photo]).unwrap_err();
    assert!(error.to_string().contains("1 MB"), "{error}");
}

#[test]
fn a_signature_that_is_changed_elsewhere_stays_so() {
    let mut mail = mail();
    let mut elsewhere = Elsewhere { mailbox: mail.mailboxes([Role::Drafts])[0], uid: 0 };
    let picture = "<img src=\"data:image/png;base64,bG9nbw==\">";
    let usual = mail.store.sign_with(None, &format!("<p>Li Hua {picture}</p>"), true, vec![]).unwrap();
    let other = mail.store.sign_with(None, "Hua", false, vec![]).unwrap();
    let signed = [Some(usual.clone()), Some(other.clone())].map(|signature| {
        let draft = mail.write(&Actor::User, None, Write { signature, ..mail.letter("mei@pens.example") });
        let (_, raw) = elsewhere.put(&mut mail, &draft);
        raw
    });
    let unsigned = signed[1].replace("lihua_signature", "").replace(">Hua<", "><");
    // What is there, and what the letter ends with here then.
    for (was, there, is) in [
        (None, &signed[0], None),
        (None, &signed[1], Some(&*other)),
        (None, &unsigned, Some("")),
        (Some(&other), &signed[1], Some(&*other)),
        (Some(&other), &signed[0], Some(&*usual)),
    ] {
        let letter = Write { signature: was.cloned(), ..mail.letter("mei@pens.example") };
        let draft = mail.write(&Actor::User, None, letter);
        let (copy, _) = elsewhere.put(&mut mail, &draft);
        elsewhere.write(&mut mail, &copy, there);
        let draft = mail.store.draft(&draft.id).unwrap();
        assert_eq!((draft.signature.as_deref(), &*draft.body, draft.files), (is, "Hi **there**", vec![]));
    }
}

#[test]
fn a_picture_stands_where_the_text_shows_it() {
    let mut mail = mail();
    let mut elsewhere = Elsewhere { mailbox: mail.mailboxes([Role::Drafts])[0], uid: 0 };
    let folder = tempfile::tempdir().unwrap();
    let files = ["harbour.png", "plan.pdf"].map(|name| {
        let path = folder.path().join(name);
        std::fs::write(&path, name).unwrap();
        mail.store.attach(&path).unwrap()
    });
    let shows = |id: &str, wear: &str| format!("The view:\n\n![harbour.png]({id}?width=320)\n\nBring {wear}.");
    let (harbour, body) = (files[0].id.clone(), shows(&files[0].id, "a coat"));
    let letter = Write {
        body: format!("{body}\n\n![the map](fil_0)"),
        files: files.to_vec(),
        ..mail.letter("mei@pens.example")
    };
    let was = mail.write(&Actor::User, None, letter);

    let sent = mime::read(&mail.store.compose(&was.id).unwrap().raw, mail.clock, Held::Whole).unwrap();
    let files: Vec<_> = sent.files.iter().map(|it| (&*it.name, it.inline, it.content_id.as_deref())).collect();
    assert_eq!(files, [("harbour.png", true, Some(&*harbour)), ("plan.pdf", false, None)]);
    // One that is none of its files is only a name.
    assert!(sent.text.starts_with("The view:\n\n[image: harbour.png]\n\nBring a coat.\n\nthe map"), "{}", sent.text);
    let picture = format!(
        "<p><img style=\"max-width:100%;height:auto\" src=\"cid:{harbour}\" alt=\"harbour.png\" width=\"320\"></p>"
    );
    assert!(sent.html.as_ref().unwrap().contains(&picture), "{sent:?}");

    // So it does for whoever goes on with the letter in another mail program.
    let (copy, raw) = elsewhere.put(&mut mail, &was);
    elsewhere.write(&mut mail, &copy, &raw.replace("a coat", "an umbrella"));
    let is = mail.store.draft(&was.id).unwrap();
    assert_eq!(is.files.iter().map(|file| &*file.name).collect::<Vec<_>>(), ["harbour.png", "plan.pdf"]);
    assert_eq!(is.body, shows(&is.files[0].id, "an umbrella") + "\n\nthe map");
}

#[test]
fn a_picture_is_as_large_at_first_as_a_letter_can_show_it() {
    let mail = mail();
    let folder = tempfile::tempdir().unwrap();
    let drawn = |name: &str, content: &[u8]| {
        let path = folder.path().join(name);
        std::fs::write(&path, content).unwrap();
        mail.store.attach(&path).unwrap().picture
    };
    // A picture of a screen says how many pixels it has to a metre.
    let png = |[wide, high]: [u32; 2], density: u32| {
        let chunk = |kind: &[u8], data: &[u8]| [&(data.len() as u32).to_be_bytes(), kind, data, b"\0\0\0\0"].concat();
        let head = [&wide.to_be_bytes()[..], &high.to_be_bytes(), &[8, 6, 0, 0, 0]].concat();
        let sharp = [&density.to_be_bytes()[..], &density.to_be_bytes(), &[1]].concat();
        let chunks = [chunk(b"IHDR", &head), chunk(b"sRGB", b"\0"), chunk(b"pHYs", &sharp), chunk(b"IDAT", b"")];
        [&b"\x89PNG\r\n\x1a\n"[..], &chunks.concat()].concat()
    };
    assert_eq!(drawn("button.png", &png([240, 60], 2835)), Some((240, 60)));
    assert_eq!(drawn("button@2x.png", &png([240, 60], 5669)), Some((120, 30)));
    assert_eq!(drawn("window.png", &png([2240, 1400], 5669)), Some((560, 350)));
    assert_eq!(drawn("phone.png", &png([1120, 2240], 2835)), Some((280, 560)));
    assert_eq!(drawn("line.png", &png([2240, 2], 2835)), Some((560, 1)));
    assert_eq!(drawn("smile.gif", b"GIF89a\x40\x01\xf0\0\0\0\0"), Some((320, 240)));
    assert_eq!(drawn("plan.pdf", b"%PDF-1.7 and a plan"), None);

    // A camera that was held upright leaves the picture on its side, and says so.
    let photo = |way: u8| {
        let says =
            [b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0", &[way][..], b"\0\0\0\0\0\0"].concat();
        [b"\xff\xd8\xff\xe1\0\x22", &says[..], b"\xff\xc0\0\x11\x08\x0b\xd0\x0f\xc0\x03", &[0; 9], b"\xff\xd9"].concat()
    };
    assert_eq!(drawn("lying.jpg", &photo(1)), Some((560, 420)));
    assert_eq!(drawn("upright.jpg", &photo(6)), Some((420, 560)));
}

#[test]
fn a_draft_that_was_changed_in_two_places_is_two() {
    let mut mail = mail();
    let mut elsewhere = Elsewhere { mailbox: mail.mailboxes([Role::Drafts])[0], uid: 0 };
    let letter = |mail: &Mail, body: &str| Write { body: body.into(), ..mail.letter("tom@pens.example") };
    let begun = mail.write(&Actor::User, None, letter(&mail, "In spring"));
    let (copy, raw) = elsewhere.put(&mut mail, &begun);
    let mine = mail.write(&Actor::User, Some(&begun), letter(&mail, "In autumn"));
    elsewhere.write(&mut mail, &copy, &raw.replace("In spring", "In winter"));
    let bodies = |mail: &Mail| -> Vec<String> { mail.store.drafts().unwrap().into_iter().map(|it| it.body).collect() };
    assert_eq!(bodies(&mail).len(), 2);
    assert!(bodies(&mail).contains(&"In winter".into()) && bodies(&mail).contains(&"In autumn".into()));

    // Only what was seen there last is gone with it.
    let (copy, _) = elsewhere.put(&mut mail, &mine);
    let mine = mail.write(&Actor::User, Some(&mine), letter(&mail, "In October"));
    mail.store.copies_gone(&[copy]).unwrap();
    assert!(bodies(&mail).contains(&"In October".into()));
    elsewhere.put(&mut mail, &mine);
    let copies = mail.store.copies(&mail.account).unwrap();
    mail.store.copies_gone(&copies).unwrap();
    assert_eq!(bodies(&mail), Vec::<String>::new());
}

#[test]
fn only_what_may_still_leave_lies_at_the_mail_service() {
    let mut mail = mail();
    let mut elsewhere = Elsewhere { mailbox: mail.mailboxes([Role::Drafts])[0], uid: 0 };
    // How many are to go there, and how many to go from there.
    let left = |mail: &Mail| {
        (mail.store.uncopied(&mail.account).unwrap().len(), mail.store.stale_copies(&mail.account).unwrap().len())
    };
    let letter = mail.letter("tom@pens.example");
    let draft = mail.write(&Actor::User, None, letter.clone());
    let (_, ripe) = mail.store.uncopied(&mail.account).unwrap().remove(0);
    assert!(ripe >= draft.updated_at + 5_000, "its author may still be writing");
    elsewhere.put(&mut mail, &draft);
    assert_eq!(left(&mail), (0, 0));

    // The old one stays until the new one is there.
    let draft = mail.write(&Actor::User, Some(&draft), Write { subject: "Hello again".into(), ..letter });
    assert_eq!(left(&mail), (1, 0));
    elsewhere.put(&mut mail, &draft);
    assert_eq!(left(&mail), (0, 1));
    let old = mail.store.stale_copies(&mail.account).unwrap();
    mail.store.forget_copies(&old).unwrap();

    mail.send(&Actor::User, &draft.id, None);
    assert_eq!(left(&mail), (0, 1));
    let draft = mail.unsend(&draft.id);
    assert_eq!(left(&mail), (1, 0), "it may be there again");
    mail.send_and_take(&draft.id);
    assert_eq!(left(&mail), (0, 1));

    // What an agent left to the user may be read there too, until they say no.
    let letter = mail.letter("tom@pens.example");
    let theirs = mail.write(&agent(), None, letter);
    assert_eq!(left(&mail).0, 1);
    mail.order::<Draft>(&Actor::User, Command::Decline { draft: theirs.version, feedback: "No".into() });
    assert_eq!(left(&mail).0, 0);
}

#[test]
fn search_reads_operators_and_chinese() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    mail.know("tom@pens.example");
    let trip = mail.receive("1", "林梅 <mei@pens.example>", "", "我们明天去看胡同里的猫");
    let news = mail.receive("2", "Tom <tom@pens.example>", "", "The harbour museum opens on Friday");
    let found = |query: &str| search(&mail.store, &Actor::User, query).into_iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(found("胡同"), std::slice::from_ref(&trip));
    assert_eq!(found("明天看"), Vec::<String>::new());
    assert_eq!(found("明天看胡同"), std::slice::from_ref(&trip));
    assert_eq!(found("harb fri"), std::slice::from_ref(&news));
    assert_eq!(found("from:tom museum newer_than:3d in:inbox"), std::slice::from_ref(&news));
    assert_eq!(found("from:tom museum -on:2020 after:2020-02 from:"), std::slice::from_ref(&news));
    assert_eq!(found("subject:about -museum from:mei -hi"), std::slice::from_ref(&trip));
    assert_eq!(found("\"museum opens\""), std::slice::from_ref(&news));
    assert!(found("in:done museum").is_empty());
    assert_eq!(found("museum OR 胡同"), [news.clone(), trip]);
    assert_eq!(found("with:pens from:tom -hi"), [news]);
}

#[test]
fn a_letter_that_is_waited_for_is_told_of_once_it_is_here() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "mei@pens.example", "", "Which ink?");
    let last = mail.store.last_row().unwrap();
    let came = |mail: &Mail, text: &str| mail.store.arrived_after(&agent(), last, text).unwrap().len();
    let there = &*format!("in:{thread}.1");
    assert_eq!(came(&mail, there), 0);
    mail.receive("2", "tom@x.example", "", "Ink is on its way");
    mail.receive("3", "mei@pens.example", "1", "The blue one");
    let asked = [there, "from:mei", "ink", "-ink", "from:ann", ""];
    assert_eq!(asked.map(|text| came(&mail, text)), [1, 1, 1, 1, 0, 2]);
    assert_eq!(search(&mail.store, &agent(), &format!("{there} blue")).len(), 1);

    // That the user was quicker does not matter to whoever waits for it, nor does what they write themselves.
    mail.act(&Actor::User, Change::Read, &thread).unwrap();
    mail.act(&Actor::User, Change::Done, &thread).unwrap();
    mail.receive_in(Role::Sent, None, "4", "hua@lihua.example", "3", "Good");
    assert_eq!(["in:anywhere", there, ""].map(|text| came(&mail, text)), [2, 1, 1]);
}

#[test]
fn a_letter_is_found_by_what_one_sees_of_it() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let body = "Your ticket <https://pens.example/open?zeppelin=1> is ready,\r\nand so is the ＩＮＶＯＩＣＥ 電子發票";
    let thread = mail.receive("1", "Mei <mei@pens.example>", "", body);
    let found = |query: &str| search(&mail.store, &Actor::User, query).iter().any(|found| found.id == thread);
    assert!(found("ticket ready") && found("invoice") && found("发票") && found("發票"));
    assert!(!found("zeppelin"), "nobody sees where a link leads");
    // Each letter is to the user, which says nothing about any of them.
    assert!(!found("hua") && found("ticket to:hua@lihua.example") && !found("ticket from:hua"));
}

#[test]
fn a_file_is_found_by_its_name_and_its_kind() {
    let mut mail = mail();
    let raw = "From: mei@pens.example\r\nTo: hua@lihua.example\r\nMessage-ID: <1>\r\nSubject: Map\r\n\
        Content-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\n\r\nHere\r\n--b\r\nContent-Type: application/pdf\r\n\
        Content-Disposition: attachment; filename=\"The way.pdf\"\r\n\r\n%PDF\r\n--b--\r\n";
    let read = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
    mail.store.arrive(&mail.account, &Letter::new(Role::Inbox, &read)).unwrap();
    let found = |query: &str| search(&mail.store, &Actor::User, &format!("{query} in:anywhere")).len();
    for query in ["way", "filename:way", "has:pdf", "has:attachment", "-has:image"] {
        assert_eq!(found(query), 1, "{query}");
    }
    assert_eq!((found("filename:map"), found("has:image"), found("-has:pdf")), (0, 0, 0));
}

#[test]
fn a_search_that_finds_nothing_is_tried_another_way() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let far = "，然后我们再慢慢商量到了那里以后住在哪里";
    mail.receive("1", "mei@pens.example", "", &format!("去新加坡的时间定好了{far}，机票买了，zeppelin 也订好了"));
    let look = |actor: &Actor, text| mail.store.search(actor, Search { text, limit: 10, ..Search::default() }).unwrap();
    // Words that were written as one are looked for near each other first.
    let found = look(&Actor::User, "新加坡机票");
    assert_eq!(found.threads[0].found.as_ref().unwrap().text[..2], ["去", "新加坡"]);
    let found = look(&Actor::User, "zepelin 机票");
    assert_eq!((found.threads.len(), found.instead.as_deref()), (1, Some("zeppelin 机票")));
    // An agent would learn from this which words are in mail that is closed to it.
    let found = look(&agent(), "zepelin");
    assert_eq!((found.threads.len(), found.instead), (0, None));
}

#[test]
fn a_name_is_found_inside_of_a_domain_if_it_stands_nowhere_else() {
    let mut mail = mail();
    let found =
        |mail: &Mail, text| search(&mail.store, &Actor::User, text).into_iter().map(|t| t.id).collect::<Vec<_>>();
    let theirs = mail.receive("1", "Mei <mei@getacme.example>", "", "The harbour museum opens on Friday");
    mail.receive("2", "Tom <tom@groups.example>", "", "So does the harbour pool");
    for text in ["Acme", "from:acme", "with:acme museum", "acme.example"] {
        assert_eq!(found(&mail, text), std::slice::from_ref(&theirs), "{text}");
    }
    for text in ["to:acme", "subject:acme", "acme pool", "ups"] {
        assert!(found(&mail, text).is_empty(), "{text}");
    }
    let about = mail.receive("3", "Tom <tom@groups.example>", "", "Have you heard of Acme?");
    assert_eq!(found(&mail, "acme"), [about]);
}

#[test]
fn what_is_most_likely_meant_comes_first() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let meant = mail.receive("harbour", "mei@pens.example", "", "Let us go there");
    for i in 0..12 {
        mail.receive(&i.to_string(), "mei@pens.example", "", "They mention the harbour");
    }
    let gone = mail.receive("gone", "mei@pens.example", "", "harbour");
    mail.act(&Actor::User, Change::Trash, &gone).unwrap();
    let look = |text| mail.store.search(&Actor::User, Search { text, limit: 50, ..Search::default() }).unwrap();
    let found = look("harbour");
    assert_eq!(found.best.iter().map(|thread| &thread.id).collect::<Vec<_>>(), [&meant]);
    assert_eq!((found.threads.len(), found.elsewhere), (12, 1));
    assert!(found.threads.iter().all(|thread| thread.id != meant), "it is not there twice");
    assert_eq!(look("mention").best.len(), 0, "nothing is about it");
}

#[test]
fn search_shows_the_newest_place_it_found() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.receive("1", "mei@pens.example", "", "The Museum closes. Bring the drawings.");
    let last = mail.receive("2", "mei@pens.example", "1", "The museum opens again on Friday, they say.");
    mail.receive("3", "mei@pens.example", "1", "Good night\n\nMei");
    assert_eq!(thread, last);
    let look = |query: &str| search(&mail.store, &Actor::User, query).remove(0).found.unwrap();
    let found = look("museum about");
    assert_eq!(found.subject, ["", "About", " 1"]);
    assert_eq!(found.text, ["The ", "museum", " opens again on Friday, they say."]);
    assert_eq!(found.message_id, mail.store.messages(&thread).unwrap()[1].id);
    // What the sender is called needs no marking: it is there to be seen.
    assert_eq!((look("from:mei").subject, look("mei").text), (vec![], vec![]));
}

#[test]
fn the_server_hears_only_what_still_needs_doing() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let [inbox, archive] = mail.mailboxes([Role::Inbox, Role::Archive]);
    let thread = mail.receive_in(Role::Inbox, Some((inbox, 7)), "1", "mei@pens.example", "", "one");

    // Done and undone before the server was asked: nothing to do.
    let batch = mail.act(&Actor::User, Change::Done, &thread).unwrap();
    assert_eq!(mail.store.wants(&mail.account).unwrap().len(), 2);
    mail.undo(&batch);
    assert!(mail.store.wants(&mail.account).unwrap().is_empty());

    mail.act(&Actor::User, Change::Done, &thread).unwrap();
    let wants = mail.store.wants(&mail.account).unwrap();
    assert_eq!(
        wants.iter().map(|w| w.change).collect::<Vec<_>>(),
        [ServerChange::Move(Role::Archive), ServerChange::Flag(Flag::Seen, true)]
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
    mail.store.server_marked(&wants[1], &wants[1].locations[0], Flag::Seen, true).unwrap();
    mail.store.server_moved(&wants[0], &wants[0].locations, Some((archive, 3))).unwrap();
    assert!(mail.store.wants(&mail.account).unwrap().is_empty());
    assert_eq!(error(&mail), None);
    assert_eq!(mail.place(&thread), Place::Done);

    // On the phone it goes back to the inbox, and is then archived there.
    assert!(mail.list("1", "mei@pens.example", (inbox, 9), true));
    assert_eq!(mail.place(&thread), Place::Inbox);
    mail.store.server_gone(inbox, &[9]).unwrap();
    assert_eq!(mail.place(&thread), Place::Inbox, "until every mailbox has been read");
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(mail.place(&thread), Place::Done);
    // Its read flag comes along when it turns up somewhere.
    assert!(!mail.store.thread(&thread).unwrap().unread);
    mail.store.server_gone(archive, &[3]).unwrap();
    assert!(mail.list("1", "mei@pens.example", (inbox, 10), false));
    assert!(mail.store.thread(&thread).unwrap().unread);
    assert!(!mail.list("2", "mei@pens.example", (inbox, 11), false), "it has to be downloaded");
}

#[test]
fn what_is_pinned_has_a_star_at_the_mail_service() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let [inbox, archive] = mail.mailboxes([Role::Inbox, Role::Archive]);
    let star = |on| Flags { seen: true, flagged: on };
    let thread = mail.receive_in(Role::Archive, Some((archive, 1)), "1", "mei@pens.example", "", "one");
    mail.receive_in(Role::Inbox, Some((inbox, 1)), "2", "mei@pens.example", "1", "two");
    let pinned = |mail: &Mail| {
        let listed = mail.store.threads(&Filter { view: View::Pinned, limit: 9, ..Filter::default() }).unwrap();
        listed.iter().any(|one| one.pinned && one.id == thread)
    };
    let wanted = |mail: &Mail| -> Vec<(String, ServerChange)> {
        let id = |want: &Want| mail.store.message(&want.message_id).unwrap().rfc_id;
        let wants = mail.store.wants(&mail.account).unwrap();
        wants.iter().filter(|w| !matches!(w.change, ServerChange::Move(_))).map(|w| (id(w), w.change)).collect()
    };
    mail.act(&Actor::User, Change::Done, &thread).unwrap();
    mail.store.server_flags(inbox, &[(1, star(false))]).unwrap();
    assert!(!pinned(&mail));

    // A star that somebody gave to any of its letters elsewhere is a pin, wherever the conversation is.
    mail.store.server_flags(archive, &[(1, star(true))]).unwrap();
    assert!(pinned(&mail));
    // Not to be pinned any more, it must not have any. One goes to the last letter, and comes back with Undo.
    let gone = mail.act(&Actor::User, Change::Unpin, &thread).unwrap();
    assert_eq!(wanted(&mail), [("1".to_owned(), ServerChange::Flag(Flag::Flagged, false))]);
    mail.store.server_flags(archive, &[(1, star(true))]).unwrap();
    assert!(!pinned(&mail), "what the user has just done holds");
    mail.undo(&gone);
    assert!(pinned(&mail) && wanted(&mail).is_empty());
    mail.act(&Actor::User, Change::Unpin, &thread).unwrap();
    mail.act(&Actor::User, Change::Pin, &thread).unwrap();
    let both = [("1", false), ("2", true)].map(|(id, on)| (id.to_owned(), ServerChange::Flag(Flag::Flagged, on)));
    assert_eq!(wanted(&mail), both);
    for want in mail.store.wants(&mail.account).unwrap() {
        if let ServerChange::Flag(flag, on) = want.change {
            mail.store.server_marked(&want, &want.locations[0], flag, on).unwrap();
        }
    }
    assert!(pinned(&mail) && wanted(&mail).is_empty());
    mail.store.server_flags(inbox, &[(1, star(false))]).unwrap();
    assert!(!pinned(&mail));
}

#[test]
fn a_letter_is_in_one_folder_at_a_time() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let roles = [Role::Inbox, Role::Sent, Role::Archive];
    let ([inbox, sent, archive], [bills, notes]) = mail.folders(roles, ["Bills", "Notes"], false);
    let thread = mail.receive_in(Role::Archive, Some((archive, 1)), "1", "mei@pens.example", "", "one");
    mail.receive_in(Role::Sent, Some((sent, 1)), "2", "hua@lihua.example", "1", "two");
    mail.receive_in(Role::Inbox, Some((inbox, 1)), "3", "mei@pens.example", "2", "three");
    let to = |folder: &str| Change::File { folder: folder.into(), new: false };
    let error = mail.act(&Actor::User, to("Taxes"), &thread).unwrap_err().to_string();
    assert!(error.contains("no folder \"Taxes\""), "{error}");

    // What came in goes there, wherever it is. What the user wrote stays in Sent.
    let filed = mail.act(&Actor::User, to("Bills"), &thread).unwrap();
    let shown = mail.store.thread(&thread).unwrap();
    assert_eq!((shown.place, shown.unread, &shown.folders[..]), (Place::Done, false, &["Bills".to_owned()][..]));
    assert_eq!((mail.filed("Bills"), mail.filed("Notes")), (vec![thread.clone()], vec![]));
    let folder = |id: &str, folder, on| (id.to_owned(), ServerChange::Folder(folder, on));
    let place = |id: &str, role| (id.to_owned(), ServerChange::Move(role));
    let into_bills = [folder("1", bills, true), folder("3", bills, true), place("3", Role::Archive)];
    assert_eq!(mail.to_move(), into_bills);
    mail.undo(&filed);
    assert!(mail.to_move().is_empty() && mail.filed("Bills").is_empty());
    mail.act(&Actor::User, to("Bills"), &thread).unwrap();
    for want in mail.store.wants(&mail.account).unwrap() {
        if let ServerChange::Folder(bills, true) = want.change {
            let at = want.locations[0].uid + want.locations[0].mailbox_id as u32;
            mail.store.server_moved(&want, &want.locations, Some((bills, at))).unwrap();
        }
    }

    // Another folder takes the place of the first, and so does the inbox. There the last letter is enough.
    mail.act(&Actor::User, to("Notes"), &thread).unwrap();
    assert_eq!((mail.filed("Bills"), mail.filed("Notes")), (vec![], vec![thread.clone()]));
    mail.undo(&mail.store.last_batch(&Actor::User).unwrap().unwrap());
    assert_eq!((mail.filed("Bills"), mail.filed("Notes")), (vec![thread.clone()], vec![]));
    let back = mail.act(&Actor::User, Change::Inbox, &thread).unwrap();
    assert!(mail.filed("Bills").is_empty());
    let out = [folder("1", bills, false), folder("3", bills, false), place("3", Role::Inbox)];
    assert_eq!(mail.to_move(), out);
    mail.undo(&back);
    assert_eq!((mail.place(&thread), mail.filed("Bills")), (Place::Done, vec![thread.clone()]));

    // Put somewhere else on another device, it is there here too. An answer brings it to the inbox, and leaves the rest.
    let bills_uids: Vec<u32> = mail.store.uids(bills).unwrap().into_iter().map(|(uid, _)| uid).collect();
    mail.store.server_gone(bills, &bills_uids[..1]).unwrap();
    assert!(mail.list("1", "mei@pens.example", (notes, 1), true));
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(mail.store.thread(&thread).unwrap().folders, ["Bills", "Notes"]);
    mail.receive_in(Role::Inbox, Some((inbox, 2)), "4", "mei@pens.example", "3", "four");
    assert_eq!((mail.place(&thread), mail.filed("Notes")), (Place::Inbox, vec![thread.clone()]));

    // A folder that is gone holds nothing.
    mail.folders(roles, ["Bills"], false);
    assert_eq!(mail.store.thread(&thread).unwrap().folders, ["Bills"]);
    assert_eq!(mail.store.accounts().unwrap()[0].folders, ["Bills"]);
}

#[test]
fn what_goes_into_a_folder_is_dealt_with() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let ([inbox], _) = mail.folders([Role::Inbox], ["Bills"], false);
    let thread = mail.receive_in(Role::Inbox, Some((inbox, 1)), "2", "mei@pens.example", "1", "two");
    let letter = mail.store.messages(&thread).unwrap().remove(0);
    let write = Write { body: "Paid".into(), ..mail.store.reply(&letter, false).unwrap() };
    mail.write(&agent(), None, write);
    std::thread::sleep(std::time::Duration::from_millis(2));

    mail.act(&Actor::User, Change::File { folder: "Bills".into(), new: false }, &thread).unwrap();
    let filed = mail.store.thread(&thread).unwrap();
    assert_eq!((filed.done_at.is_some(), filed.draft), (true, None));
    // An old letter of it that is still in the inbox does not bring it back.
    assert_eq!(mail.list_old("1", "", (inbox, 2)).as_ref(), Some(&thread));
    assert_eq!(mail.place(&thread), Place::Done);
}

#[test]
fn a_letter_can_have_several_labels() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let ([inbox, archive], [bills, notes]) = mail.folders([Role::Inbox, Role::Archive], ["Bills", "Notes"], true);
    let thread = mail.receive_in(Role::Inbox, Some((inbox, 1)), "1", "mei@pens.example", "", "one");
    mail.list("1", "mei@pens.example", (archive, 1), true);
    mail.list("1", "mei@pens.example", (bills, 1), true);
    let folders = |mail: &Mail| mail.store.thread(&thread).unwrap().folders;
    assert_eq!((mail.place(&thread), folders(&mail)), (Place::Inbox, vec!["Bills".to_owned()]));

    let into = |folder: &str| Change::File { folder: folder.into(), new: false };
    let filed = mail.act(&Actor::User, into("Bills"), &thread).unwrap();
    let logged = mail.store.thread_activity(&thread, 1).unwrap().remove(0);
    assert_eq!(logged.folder.as_deref(), Some("Bills"), "the log says where to, though it was there before");
    mail.undo(&filed);
    mail.act(&Actor::User, into("Notes"), &thread).unwrap();
    assert_eq!((mail.place(&thread), folders(&mail)), (Place::Done, vec!["Bills".to_owned(), "Notes".to_owned()]));
    mail.act(&Actor::User, Change::Inbox, &thread).unwrap();
    assert_eq!(folders(&mail), ["Bills", "Notes"], "the inbox is a label like any other");
    let out = mail.act(&Actor::User, Change::Unfile { folder: "Bills".into() }, &thread).unwrap();
    let change = |folder, on| ("1".to_owned(), ServerChange::Folder(folder, on));
    assert_eq!(mail.to_move(), [change(bills, false), change(notes, true)]);

    // What the server says of one does not touch what the user wants of the other.
    mail.store.server_gone(bills, &[1]).unwrap();
    assert_eq!((folders(&mail), mail.to_move()), (vec!["Notes".to_owned()], vec![change(notes, true)]));
    mail.undo(&out);
    assert_eq!(folders(&mail), ["Bills", "Notes"]);
    assert_eq!(mail.to_move(), [change(bills, true), change(notes, true)]);
    // Trash is a place of its own there too.
    mail.act(&Actor::User, Change::Trash, &thread).unwrap();
    assert!(folders(&mail).is_empty());
}

#[test]
fn a_folder_is_here_before_the_server_has_it() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let account = mail.account.clone();
    let make = |name: &str| Command::MakeFolder { account: account.clone(), name: name.into() };
    // It may not have told of any yet.
    assert_eq!(mail.order::<String>(&Actor::User, make(" Ink / Black ")), "Ink/Black");
    let ([inbox], _) = mail.folders([Role::Inbox], ["Bills"], true);
    assert_eq!((mail.names().len(), mail.untold()), (2, vec![(None, Some("Ink/Black".to_owned()))]));
    mail.order::<()>(&Actor::User, Command::DropFolder { account: account.clone(), folder: "Ink/Black".into() });
    let thread = mail.receive_in(Role::Inbox, Some((inbox, 1)), "1", "mei@pens.example", "", "one");
    assert!(mail.refused(&agent(), make("Taxes")).contains("only the user"));
    // Whoever puts a letter into a new folder makes it, and once.
    let into = |folder: &str| Change::File { folder: folder.into(), new: true };
    let filed = mail.act(&agent(), into("Taxes"), &thread).unwrap();
    mail.act(&Actor::User, into("taxes"), &thread).unwrap();
    assert_eq!((mail.names(), mail.filed("Taxes")), (vec!["Bills".into(), "Taxes".into()], vec![thread.clone()]));
    let made = mail.store.folder_changes(&account).unwrap().remove(0);
    assert_eq!(mail.untold(), [(None, Some("Taxes".to_owned()))]);
    let wanted = ("1".to_owned(), ServerChange::Folder(made.mailbox_id, true));
    assert!(mail.to_move().contains(&wanted));

    // The server knows of others only, and then it has made this one too.
    mail.folders([Role::Inbox], ["Bills"], true);
    assert_eq!((mail.untold().len(), mail.names().len()), (1, 2));
    let (_, [_, taxes]) = mail.folders([Role::Inbox], ["Bills", "Taxes"], true);
    assert_eq!((taxes, mail.untold()), (made.mailbox_id, vec![]));
    assert!(mail.to_move().contains(&wanted));
    mail.undo(&filed);
    assert_eq!((mail.names().len(), mail.filed("Taxes")), (2, vec![]));

    // One that it does not make is gone, and its letters are done all the same.
    mail.act(&Actor::User, into("INBOX/Taxes"), &thread).unwrap();
    let refused = mail.store.folder_changes(&account).unwrap().remove(0);
    mail.store.folder_refused(&refused).unwrap();
    mail.folders([Role::Inbox], ["Bills", "Taxes"], true);
    let shown = mail.store.thread(&thread).unwrap();
    assert_eq!((shown.place, shown.folders, mail.names().len()), (Place::Done, vec![], 2));
}

#[test]
fn a_folder_keeps_its_letters_under_another_name() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let account = mail.account.clone();
    let rename = |folder: &str, name: &str| Command::RenameFolder {
        account: account.clone(),
        folder: folder.into(),
        name: name.into(),
    };
    let ([inbox], [ink, blue, bills]) = mail.folders([Role::Inbox], ["Ink", "Ink/Blue", "Bills"], false);
    let thread = mail.receive_in(Role::Other, Some((blue, 1)), "1", "mei@pens.example", "", "one");
    let other = mail.receive_in(Role::Inbox, Some((inbox, 1)), "2", "mei@pens.example", "", "two");
    let filed = mail.act(&Actor::User, Change::File { folder: "Ink".into(), new: false }, &other).unwrap();
    assert!(mail.refused(&Actor::User, rename("Ink", "bills")).contains("there is a folder \"Bills\" already"));

    mail.order::<String>(&Actor::User, rename("Ink", "Pens/Ink"));
    assert_eq!(mail.names(), ["Bills", "Pens/Ink", "Pens/Ink/Blue"]);
    assert_eq!((mail.filed("Pens/Ink/Blue"), mail.filed("Pens/Ink")), (vec![thread.clone()], vec![other.clone()]));
    let to = |was: &str, now: &str| (Some(was.to_owned()), Some(now.to_owned()));
    let both = [to("Ink", "Pens/Ink"), to("Ink/Blue", "Pens/Ink/Blue")];
    assert_eq!(mail.untold(), both);
    mail.folders([Role::Inbox], ["Ink", "Ink/Blue", "Bills"], false);
    assert_eq!((mail.untold(), mail.names().len()), (both.to_vec(), 3), "what the user has just done holds");
    // What is known of it stays, and nothing has to be read again.
    let (_, now) = mail.folders([Role::Inbox], ["Pens/Ink", "Pens/Ink/Blue", "Bills"], false);
    assert_eq!((now, mail.untold()), ([ink, blue, bills], vec![]));
    assert_eq!(mail.store.uids(blue).unwrap().len(), 1);
    // What was put there by another name can still be taken out.
    mail.undo(&filed);
    assert_eq!((mail.place(&other), mail.filed("Pens/Ink")), (Place::Inbox, vec![]));

    // Where the server says no, all is as it was.
    mail.order::<String>(&Actor::User, rename("Pens/Ink", "INBOX"));
    assert_eq!(mail.filed("INBOX/Blue"), [thread.as_str()]);
    let refused = mail.store.folder_changes(&account).unwrap().remove(0);
    mail.store.folder_refused(&refused).unwrap();
    mail.folders([Role::Inbox], ["Pens/Ink", "Pens/Ink/Blue", "Bills"], false);
    assert_eq!(
        (mail.untold(), mail.names()),
        (vec![], ["Bills", "Pens/Ink", "Pens/Ink/Blue"].map(str::to_owned).into())
    );
    assert_eq!(mail.filed("Pens/Ink/Blue"), [thread.as_str()]);

    // Or put back, if it was taken out.
    let out = mail.act(&Actor::User, Change::Inbox, &thread).unwrap();
    mail.order::<String>(&Actor::User, rename("Pens/Ink", "Ink"));
    mail.undo(&out);
    assert_eq!(mail.filed("Ink/Blue"), [thread]);
}

#[test]
fn a_folder_goes_and_its_letters_stay() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let account = mail.account.clone();
    let drop = |folder: &str| Command::DropFolder { account: account.clone(), folder: folder.into() };
    let ([inbox], [bills]) = mail.folders([Role::Inbox], ["Bills"], false);
    let thread = mail.receive_in(Role::Other, Some((bills, 1)), "1", "mei@pens.example", "", "one");
    let other = mail.receive_in(Role::Inbox, Some((inbox, 1)), "2", "mei@pens.example", "", "two");
    let filed = mail.act(&Actor::User, Change::File { folder: "Bills".into(), new: false }, &other).unwrap();

    mail.order::<()>(&Actor::User, drop("Bills"));
    let folders = |mail: &Mail, id: &str| mail.store.thread(id).unwrap().folders;
    assert_eq!((mail.place(&thread), folders(&mail, &thread), mail.names()), (Place::Done, vec![], vec![]));
    assert_eq!(mail.to_move(), [("2".to_owned(), ServerChange::Move(Role::Archive))]);
    mail.undo(&filed);
    assert_eq!((mail.place(&other), folders(&mail, &other)), (Place::Inbox, vec![]));

    // Until the server hears of it, its letters can be found there.
    let there = |mail: &Mail| mail.store.mailboxes(&account).unwrap().iter().filter(|m| m.deleted).count();
    mail.folders([Role::Inbox], ["Bills"], false);
    assert_eq!((there(&mail), mail.names(), mail.untold()), (1, vec![], vec![(Some("Bills".to_owned()), None)]));
    let refused = mail.store.folder_changes(&account).unwrap().remove(0);
    mail.store.folder_refused(&refused).unwrap();
    mail.folders([Role::Inbox], ["Bills"], false);
    assert_eq!((mail.names(), mail.filed("Bills")), (vec!["Bills".to_owned()], vec![thread.clone()]));

    mail.order::<()>(&Actor::User, drop("Bills"));
    mail.folders([Role::Inbox], [], false);
    mail.store.settle(&account).unwrap();
    assert_eq!((there(&mail), mail.untold().len(), mail.place(&thread)), (0, 0, Place::Done));
    // One that the server has never heard of goes without a word.
    mail.order::<String>(&Actor::User, Command::MakeFolder { account: account.clone(), name: "Taxes".into() });
    mail.order::<()>(&Actor::User, drop("Taxes"));
    assert_eq!((mail.untold(), mail.names()), (vec![], vec![]));
}

#[test]
fn the_user_may_think_again_before_a_letter_is_seen_where_it_went() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let [inbox, trash] = mail.mailboxes([Role::Inbox, Role::Trash]);
    let thread = mail.receive_in(Role::Inbox, Some((inbox, 7)), "1", "mei@pens.example", "", "one");
    let batch = mail.act(&Actor::User, Change::Trash, &thread).unwrap();
    let want = moves(&mail).remove(0);
    // The server does not say where it is now.
    mail.store.server_moved(&want, &want.locations, None).unwrap();
    mail.undo(&batch);
    assert!(mail.list("1", "mei@pens.example", (trash, 1), true));
    let back = moves(&mail).remove(0);
    assert_eq!((back.change, back.locations[0].role), (ServerChange::Move(Role::Inbox), Role::Trash));
}

#[test]
fn old_mail_is_listed_first_and_says_more_later() {
    let mut mail = mail();
    let [inbox, archive] = mail.mailboxes([Role::Inbox, Role::Archive]);
    mail.clock -= 400 * DAY;
    let quote = mail.list_old("quote", "", (archive, 1)).unwrap();
    let ink = mail.list_old("ink", "", (inbox, 1)).unwrap();
    let found = |mail: &Mail, words: &str| search(&mail.store, &Actor::User, words).len();
    let reaches = |mail: &Mail| mail.store.account(&mail.account).unwrap().reaches;
    assert_eq!((found(&mail, "quote"), found(&mail, "nibs"), reaches(&mail)), (1, 0, Some(mail.clock)));

    let to_read = mail.store.to_read(&mail.account, 0, false, 9).unwrap();
    assert_eq!(to_read.iter().map(|(_, at, uid)| (*at, *uid)).collect::<Vec<_>>(), [(inbox, 1), (archive, 1)]);
    let (ink_id, quote_id) = (to_read[0].0.clone(), to_read[1].0.clone());
    let raw = "Content-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\n\r\nNibs are out\r\n\
               --x\r\nContent-Type: text/csv; name=nibs.csv\r\n\r\n1,2\r\n--x--\r\n";
    let words = || mime::read(raw.as_bytes(), 0, Held::Whole);
    mail.store.fill(&[(quote_id.clone(), words())], false).unwrap();
    let message = mail.store.message(&quote_id).unwrap();
    assert_eq!((&*message.text, found(&mail, "nibs")), ("Nibs are out", 1));
    assert_eq!((&*message.subject, mail.store.thread(&quote).unwrap().snippet.as_str()), ("quote", "Nibs are out"));
    // Its file comes when somebody wants it.
    assert_eq!((&*message.attachments[0].name, &message.attachments[0].path), ("nibs.csv", &None));
    mail.store.fill(&[(quote_id.clone(), words())], true).unwrap();
    let file = mail.store.message(&quote_id).unwrap().attachments.remove(0);
    assert_eq!(std::fs::read_to_string(file.path.unwrap()).unwrap(), "1,2");

    // Nothing more is to be had of the other one, until it turns up again.
    mail.store.fill(&[(ink_id, None)], false).unwrap();
    assert_eq!((mail.store.to_read(&mail.account, 0, false, 9).unwrap(), reaches(&mail)), (vec![], None));
    assert_eq!(mail.list_old("ink", "", (archive, 2)).as_ref(), Some(&ink));
    assert_eq!(mail.store.to_read(&mail.account, 0, false, 9).unwrap().len(), 2);
    // One mailbox has lost it, and nobody looks into the other any more.
    mail.store.server_gone(inbox, &[1]).unwrap();
    mail.mailboxes([Role::Inbox, Role::Other]);
    mail.store.settle(&mail.account).unwrap();
    assert_eq!((mail.store.to_read(&mail.account, 0, false, 9).unwrap(), reaches(&mail)), (vec![], None));
}

#[test]
fn old_mail_goes_where_the_server_has_it() {
    let mut mail = mail();
    let [inbox, sent, archive, trash] = mail.mailboxes([Role::Inbox, Role::Sent, Role::Archive, Role::Trash]);
    // What a letter that has just come says about its sender does not hold here.
    let left = mail.list_old("left", "", (inbox, 1)).unwrap();
    let filed = mail.list_old("filed", "", (archive, 1)).unwrap();
    assert_eq!([&left, &filed].map(|thread| mail.place(thread)), [Place::Inbox, Place::Done]);

    // The newest letters of a conversation come first.
    assert_eq!(mail.list_old("filed-before", "left", (archive, 2)).as_ref(), Some(&left));
    let answered = mail.list_old("answered", "", (sent, 1)).unwrap();
    assert_eq!(mail.place(&answered), Place::Done);
    assert_eq!(mail.list_old("open", "answered", (inbox, 2)).as_ref(), Some(&answered));
    assert_eq!([&left, &answered].map(|thread| mail.place(thread)), [Place::Inbox, Place::Inbox]);

    // Thrown away on another device, it is so here once all of it is.
    assert_eq!(mail.list_old("filed-after", "filed", (archive, 3)).as_ref(), Some(&filed));
    mail.store.server_gone(archive, &[1, 3]).unwrap();
    mail.list_old("filed", "", (trash, 2)).unwrap();
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(mail.place(&filed), Place::Done, "nobody knows where the other one is");
    mail.list_old("filed-after", "", (archive, 4)).unwrap();
    mail.store.server_gone(archive, &[4]).unwrap();
    mail.list_old("filed-after", "", (trash, 3)).unwrap();
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(mail.place(&filed), Place::Trash);

    // Where somebody has put it here, it stays.
    mail.act(&Actor::User, Change::Done, &left).unwrap();
    assert_eq!(mail.list_old("left-before", "left", (inbox, 3)).as_ref(), Some(&left));
    assert_eq!(mail.place(&left), Place::Done);
    let archived = |id: &str| (id.to_owned(), ServerChange::Move(Role::Archive));
    assert_eq!(moving(&mail), [archived("left"), archived("left-before")]);
}

#[test]
fn what_was_thrown_away_stays_by_itself() {
    let mut mail = mail();
    let [inbox, archive, spam, trash] = mail.mailboxes([Role::Inbox, Role::Archive, Role::Spam, Role::Trash]);
    let ours = mail.list_old("ours", "", (archive, 1)).unwrap();
    // Whatever it mentions.
    let caught = mail.list_old("caught", "ours", (spam, 1)).unwrap();
    let thrown = mail.list_old("thrown", "ours", (trash, 1)).unwrap();
    let found = [&ours, &caught, &thrown].map(|thread| mail.place(thread));
    assert_eq!(found, [Place::Done, Place::Spam, Place::Trash]);
    assert!(mail.store.contact("thrown@old.example").unwrap().is_none());
    let answer = mail.receive("answer", "Ben <ben@old.example>", "thrown", "Did you get this?");
    assert_ne!(answer, thrown);

    // Taken out of there, it is like any other, and so is who wrote it.
    mail.act(&Actor::User, Change::Inbox, &thrown).unwrap();
    assert_eq!(mail.store.contact("thrown@old.example").unwrap().unwrap().standing, Standing::Known);
    assert!(mail.list("thrown", "Ann <thrown@old.example>", (archive, 2), false));
    assert_eq!(mail.receive("next", "Ann <thrown@old.example>", "thrown", "Thank you"), thrown);
    // On another device: it comes as if it were new, to where it belongs.
    assert!(!mail.list("caught", "Ann <caught@old.example>", (inbox, 1), false));
    assert!(mail.store.thread(&caught).is_err());
    assert_eq!(mail.receive_in(Role::Inbox, Some((inbox, 1)), "caught", "caught@old.example", "ours", "Hi"), ours);
    assert_eq!(mail.place(&ours), Place::Inbox);
}

#[test]
fn what_is_answered_is_a_conversation_again() {
    let mut mail = mail();
    let [archive, spam] = mail.mailboxes([Role::Archive, Role::Spam]);
    let caught = mail.list_old("caught", "", (spam, 1)).unwrap();
    let letter = mail.store.messages(&caught).unwrap().remove(0);
    let write = mail.store.reply(&letter, false).unwrap();
    mail.write(&Actor::User, None, write);
    // Somebody takes the letter out of there on another device, while the user is writing here.
    assert!(mail.list("caught", "Ann <caught@old.example>", (archive, 1), false));
    assert_eq!(mail.store.thread_drafts(&caught).unwrap().len(), 1);
    assert_eq!(mail.receive("next", "Ann <caught@old.example>", "caught", "Never mind"), caught);

    // Whoever passes one on is not talking to its sender.
    let offer = mail.list_old("offer", "", (spam, 2)).unwrap();
    let letter = mail.store.messages(&offer).unwrap().remove(0);
    let write = mail.store.forward(&letter).unwrap();
    let forward = mail.write(&Actor::User, None, write);
    assert_ne!(mail.receive("reminder", "Ann <offer@old.example>", "offer", "Did you see it?"), offer);
    assert!(mail.list("offer", "Ann <offer@old.example>", (archive, 2), false));
    assert_eq!(mail.store.draft(&forward.id).unwrap().message_id, Some(letter.id));
}

#[test]
fn what_was_answered_is_no_longer_thrown_away() {
    let mut mail = mail();
    let [trash] = mail.mailboxes([Role::Trash]);
    let thread = mail.receive_in(Role::Trash, Some((trash, 1)), "1", "Mei <mei@pens.example>", "", "Lunch on Friday?");
    let letter = mail.store.messages(&thread).unwrap().remove(0);
    let post = |mail: &mut Mail, write: Write| {
        let draft = mail.write(&Actor::User, None, write).id;
        mail.send_and_take(&draft);
        let Outgoing { raw, rfc_id, .. } = mail.store.compose(&draft).unwrap();
        mail.store.draft_went_out(&draft, &rfc_id).unwrap();
        let copy = mime::read(&raw, lihua_core::now(), Held::Whole).unwrap();
        mail.store.file_draft(&draft, &copy).unwrap().thread_id
    };
    // Passing it on says nothing of the kind.
    let forward = Write { to: vec![Person::new("", "tom@pens.example")], ..mail.store.forward(&letter).unwrap() };
    let passed_on = post(&mut mail, forward);
    assert_ne!(passed_on, thread);
    let logged = mail.store.activity(&Actor::User, false, 1).unwrap().remove(0);
    let what = (logged.verb, logged.draft_kind, logged.thread_id);
    assert_eq!(what, (Verb::Send, Some(DraftKind::Forward), Some(passed_on)), "the log leads to what was sent");
    assert_eq!((mail.place(&thread), moving(&mail)), (Place::Trash, vec![]));

    let answer = Write { body: "Sorry, only now".into(), ..mail.store.reply(&letter, false).unwrap() };
    assert_eq!(post(&mut mail, answer), thread);
    assert_eq!(moving(&mail), [("1".to_owned(), ServerChange::Move(Role::Archive))]);
    let sent = mail.store.threads(&Filter { view: View::Sent, limit: 9, ..Filter::default() }).unwrap();
    assert!(sent.iter().any(|it| (&*it.id, it.place, &*it.snippet) == (&*thread, Place::Done, "Sorry, only now")));
}

#[test]
fn whoever_was_only_caught_as_spam_is_still_a_stranger() {
    let mut mail = mail();
    mail.tell("people");
    let from = "Rex <rex@pitch.example>";
    mail.arrive(Role::Spam, None, "1", from, "", "An offer");
    let knock = mail.arrive(Role::Inbox, None, "2", from, "", "Did you get it?");
    assert_eq!((mail.place(&knock.thread_id), knock.notify), (Place::Screener, true));

    // Also when it answers what was deleted.
    mail.act(&Actor::User, Change::Trash, &knock.thread_id).unwrap();
    let again = mail.arrive(Role::Inbox, None, "2b", from, "2", "Just checking");
    assert_eq!((again.thread_id, again.notify), (knock.thread_id.clone(), false));
    assert_eq!(mail.place(&knock.thread_id), Place::Screener);

    // And can be turned away before anything else of theirs is here.
    mail.arrive(Role::Spam, None, "3", "Max <max@pitch.example>", "", "An offer");
    mail.order::<Outcome>(&Actor::User, Command::Block { address: "max@pitch.example".into() });
    // But not the user, in whose name anybody can write.
    let (me, at_work) = ("hua@lihua.example", "hua@work.example");
    mail.receive("to-myself", at_work, "", "Buy ink");
    mail.store.add_account(at_work, "Li Hua", "Work", None).unwrap();
    let forged = mail.arrive(Role::Spam, None, "4", me, "", "An offer").thread_id;
    for own in [me, at_work] {
        assert!(mail.refused(&Actor::User, Command::Block { address: own.into() }).contains(own));
    }
    mail.act(&Actor::User, Change::Inbox, &forged).unwrap();
    assert!(mail.store.contact(me).unwrap().is_none());
    let blocked = mail.store.senders(Standing::Blocked).unwrap();
    assert_eq!(blocked.iter().map(|person| &*person.name).collect::<Vec<_>>(), ["Max"]);
}

#[test]
fn what_the_server_has_cleared_is_gone_here_too() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let [inbox, sent, trash] = mail.mailboxes([Role::Inbox, Role::Sent, Role::Trash]);
    let threads = [1, 2, 3, 4]
        .map(|uid| mail.receive_in(Role::Inbox, Some((inbox, uid)), &uid.to_string(), "mei@pens.example", "", "Ink"));
    let [alone, answered, open, rescued] = &threads;
    mail.receive_in(Role::Sent, Some((sent, 1)), "answer", "hua@lihua.example", "2", "Yes");
    mail.receive("only-here", "mei@pens.example", "4", "Ink");
    let letter = mail.store.messages(open).unwrap().remove(0);
    let write = mail.store.reply(&letter, false).unwrap();
    let draft = mail.write(&Actor::User, None, write);
    for thread in &threads {
        mail.act(&Actor::User, Change::Trash, thread).unwrap();
    }
    for (want, uid) in moves(&mail).iter().zip(1..) {
        mail.store.server_moved(want, &want.locations, Some((trash, uid))).unwrap();
    }
    let caught = mail.list_old("caught", "", (trash, 5)).unwrap();
    let last = mail.store.last_row().unwrap();

    // As long as the server says nothing of Trash, nothing is known of it.
    mail.mailboxes([Role::Inbox, Role::Sent]);
    mail.store.settle(&mail.account).unwrap();
    assert!(threads.iter().chain([&caught]).all(|thread| mail.place(thread) == Place::Trash));
    let [.., archive] = mail.mailboxes([Role::Inbox, Role::Sent, Role::Trash, Role::Archive]);
    mail.list("4", "mei@pens.example", (archive, 1), false);
    mail.store.settle(&mail.account).unwrap();
    assert!([alone, &caught].iter().all(|thread| mail.store.thread(thread).is_err()));
    // Somebody has taken one out of there, which is whole again.
    assert_eq!((mail.place(rescued), mail.store.messages(rescued).unwrap().len()), (Place::Done, 2));
    assert_eq!(search(&mail.store, &Actor::User, "in:trash ink").len(), 1);
    // The user's own answer is still there, and what they are answering now stays until they have.
    assert_eq!((mail.place(answered), mail.store.messages(answered).unwrap().len()), (Place::Done, 1));
    assert_eq!(mail.place(open), Place::Trash);
    mail.order::<()>(&Actor::User, Command::Discard { draft: draft.version });
    // Nor does an answer hold it that the user does without.
    let write = Write { body: "Gladly".into(), ..mail.store.reply(&letter, false).unwrap() };
    let theirs = mail.write(&agent(), None, write.clone()).version;
    mail.order::<Draft>(&Actor::User, Command::Decline { draft: theirs, feedback: String::new() });
    mail.store.settle(&mail.account).unwrap();
    assert!(mail.store.thread(open).is_err());
    // What they write to it now is a letter of its own.
    let mine = mail.write(&Actor::User, None, write.clone());
    assert_eq!((&*mine.body, mine.thread_id, mine.message_id), ("Gladly", None, None));
    assert!(
        mail.refused(&agent(), Command::Write { over: None, write, reason: None }).contains("nothing here is called")
    );

    // Nothing of that is to be undone any more, and whoever waits for news does not miss the next letter.
    let log = mail.store.activity(&Actor::User, false, 9).unwrap();
    let undoable = |verb| log.iter().filter(|it| it.verb == verb && it.undoable).count();
    assert_eq!(undoable(Verb::Trash), 2);
    mail.receive("5", "mei@pens.example", "", "Hello");
    assert_eq!(mail.store.arrived_after(&Actor::User, last, "").unwrap().len(), 1);
}

#[test]
fn what_the_user_deletes_for_good_is_gone_at_once() {
    use ServerChange::{Delete, Move};
    let mut mail = mail();
    mail.know("mei@pens.example");
    let roles = [Role::Inbox, Role::Sent, Role::Spam, Role::Trash];
    let ([inbox, sent, spam, trash], [notes]) = mail.folders(roles, ["Notes"], false);
    let threads = [1, 2, 3, 4]
        .map(|uid| mail.receive_in(Role::Inbox, Some((inbox, uid)), &uid.to_string(), "mei@pens.example", "", "Ink"));
    let [there, answered, moving, open] = &threads;
    mail.receive_in(Role::Sent, Some((sent, 1)), "answer", "hua@lihua.example", "2", "Yes");
    let caught = mail.list_old("caught", "", (spam, 1)).unwrap();
    let trashed = threads.each_ref().map(|thread| mail.act(&Actor::User, Change::Trash, thread).unwrap());
    for (want, uid) in moves(&mail).iter().zip([1, 2]) {
        mail.store.server_moved(want, &want.locations, Some((trash, uid))).unwrap();
    }
    // Another program has left a copy of one in a folder.
    mail.list("1", "mei@pens.example", (notes, 1), false);
    assert_eq!(mail.filed("Notes").len(), 1);
    // What the user is still writing in is not to go.
    let letter = mail.store.messages(open).unwrap().remove(0);
    let write = mail.store.reply(&letter, false).unwrap();
    mail.write(&Actor::User, None, write);
    // Nor is what they have not seen: somebody deletes another one while they are asked whether they mean it.
    let seen = mail.store.thrown(Place::Trash, None).unwrap();
    assert_eq!(seen.len(), 4);
    let late = mail.list_old("late", "", (trash, 9)).unwrap();
    mail.unlisted(trash, 7);

    let empty = |place, threads| Command::Empty { place, account: None, threads };
    assert!(mail.refused(&agent(), empty(Place::Trash, seen.clone())).contains("only the user"));
    assert!(mail.refused(&Actor::User, empty(Place::Done, vec![])).contains("Spam and Trash"));
    mail.order::<()>(&Actor::User, empty(Place::Trash, seen));
    let listed = |mail: &Mail, view| -> Vec<String> {
        let filter = Filter { view, limit: 9, ..Filter::default() };
        mail.store.threads(&filter).unwrap().into_iter().map(|thread| thread.id).collect()
    };
    let mut left = listed(&mail, View::Trash);
    left.sort();
    let mut stay = [open.clone(), late.clone()];
    stay.sort();
    assert_eq!((&left[..], listed(&mail, View::Spam)), (&stay[..], vec![caught.clone()]));
    assert_eq!(search(&mail.store, &Actor::User, "in:anywhere ink").len(), 1);
    assert_eq!((mail.filed("Notes"), mail.store.counts(None).unwrap().folders.len()), (vec![], 0));
    assert_eq!(mail.store.account(&mail.account).unwrap().older_trash, 0);
    // Nobody brings it back.
    assert!(mail.store.thread(there).is_err());
    assert_eq!(mail.undo(&trashed[0]).items[0].error.as_deref(), Some("the conversation is gone"));
    assert!(mail.act(&Actor::User, Change::Inbox, there).is_err());

    // The server hears of it, and of the one that is still on its way there first that it has to go there.
    let change = |id: &str, change| (id.to_owned(), change);
    let wanted = [change("1", Delete), change("2", Delete), change("3", Delete), change("3", Move(Role::Trash))];
    assert_eq!(mail.to_move(), [&wanted[..], &[change("4", Move(Role::Trash))]].concat());
    assert_eq!(mail.store.emptied(&mail.account).unwrap(), [(trash, 99)]);
    mail.unlisted(trash, 0);
    assert_eq!(mail.store.emptied(&mail.account).unwrap(), []);
    let want = moves(&mail).remove(0);
    mail.store.server_moved(&want, &want.locations, Some((trash, 10))).unwrap();
    mail.store.server_gone(notes, &[1]).unwrap();
    mail.store.server_gone(trash, &[1, 2, 10]).unwrap();
    mail.store.settle(&mail.account).unwrap();
    assert!([there, moving].iter().all(|thread| mail.store.messages(thread).unwrap().is_empty()));
    assert_eq!(mail.to_move(), [change("4", Move(Role::Trash))]);
    // What the user had answered stays among what they sent.
    assert_eq!((mail.place(answered), mail.store.messages(answered).unwrap().len()), (Place::Done, 1));
}

#[test]
fn what_comes_in_later_is_not_deleted_with_the_rest() {
    let mut mail = mail();
    let from = "mei@pens.example";
    mail.know(from);
    let [inbox, spam] = mail.mailboxes([Role::Inbox, Role::Spam]);
    let threads = [("goes-on", 1), ("taken-out", 2), ("offer", 3)]
        .map(|(id, uid)| mail.receive_in(Role::Inbox, Some((inbox, uid)), id, from, "", "Ink"));
    for thread in &threads {
        mail.act(&Actor::User, Change::Spam, thread).unwrap();
    }
    for (want, uid) in moves(&mail).iter().zip(1..) {
        mail.store.server_moved(want, &want.locations, Some((spam, uid))).unwrap();
    }
    let seen = mail.store.thrown(Place::Spam, Some(&mail.account)).unwrap();
    mail.order::<()>(&Actor::User, Command::Empty { place: Place::Spam, account: None, threads: seen });
    // Before the server has done it somebody answers, or takes a letter out of there with another program.
    let [goes_on, taken_out, offer] = &threads;
    assert_eq!(&mail.receive_in(Role::Inbox, Some((inbox, 4)), "next", from, "goes-on", "Well?"), goes_on);
    assert!(mail.list("taken-out", from, (inbox, 5), false));
    assert_eq!([goes_on, taken_out].map(|thread| mail.place(thread)), [Place::Inbox; 2]);
    // What was deleted goes all the same.
    mail.store.server_gone(spam, &[1]).unwrap();
    mail.store.settle(&mail.account).unwrap();
    let left = mail.store.messages(goes_on).unwrap().into_iter().map(|message| message.rfc_id);
    assert_eq!((mail.place(goes_on), left.collect::<Vec<_>>()), (Place::Inbox, vec!["next".into()]));
    assert_eq!(mail.store.thread(goes_on).unwrap().count, 1);
    // Or somebody whom the user has turned away writes again, which they have not seen.
    mail.order::<Outcome>(&Actor::User, Command::Block { address: from.into() });
    assert_eq!(&mail.receive_in(Role::Inbox, Some((inbox, 6)), "again", from, "offer", "Well?"), offer);
    for (want, uid) in moves(&mail).iter().zip(4..) {
        mail.store.server_moved(want, &want.locations, Some((spam, uid))).unwrap();
    }
    mail.store.server_gone(spam, &[3]).unwrap();
    mail.store.settle(&mail.account).unwrap();
    assert_eq!((mail.place(offer), mail.store.messages(offer).unwrap().len()), (Place::Spam, 1));
}

#[test]
fn nobody_is_a_stranger_before_all_mail_is_listed() {
    let mut mail = mail();
    let [_, archive] = mail.mailboxes([Role::Inbox, Role::Archive]);
    mail.unlisted(archive, 3);
    let early = mail.receive("1", "Mei <mei@pens.example>", "", "Hello");
    mail.list_old("tom", "", (archive, 1)).unwrap();
    mail.unlisted(archive, 0);
    let known = mail.receive("2", "Ann <tom@old.example>", "", "Hello");
    let late = mail.receive("3", "Rex <rex@pitch.example>", "", "Hello");
    assert_eq!([early, known, late].map(|id| mail.place(&id)), [Place::Inbox, Place::Inbox, Place::Screener]);
}

#[test]
fn what_may_still_be_listed_is_not_gone() {
    let mut mail = mail();
    let [inbox, _] = mail.mailboxes([Role::Inbox, Role::Archive]);
    mail.know("ann@old.example");
    let threads = [("old", 1), ("deleted", 2), ("newest", 3)]
        .map(|(id, uid)| mail.receive_in(Role::Inbox, Some((inbox, uid)), id, "ann@old.example", "", "Hello"));
    mail.act(&Actor::User, Change::Later { until: None }, &threads[0]).unwrap();
    let places = |mail: &Mail| [0, 1, 2].map(|i| mail.place(&threads[i]));

    // The server has numbered its mail anew. The newest shows first.
    mail.store.mailbox_renumbered(inbox).unwrap();
    assert!(mail.list("newest", "ann@old.example", (inbox, 9), false));
    mail.unlisted(inbox, 1);
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(places(&mail), [Place::Later, Place::Inbox, Place::Inbox]);
    assert!(mail.list("old", "ann@old.example", (inbox, 8), false));
    mail.unlisted(inbox, 0);
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(places(&mail), [Place::Later, Place::Done, Place::Inbox]);
}

#[test]
fn a_letter_that_got_another_message_id_is_still_known() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let [sent] = mail.mailboxes([Role::Sent]);
    let thread = mail.receive_in(Role::Sent, None, "mine", "hua@lihua.example", "", "Lunch on Friday?");
    // As QQ Mail files it, and sends it out.
    let header = "Message-ID: <theirs@qq.com>\r\nX-OQ-MSGID: <mine>\r\nFrom: hua@lihua.example\r\n\r\n";
    assert_eq!(mail.list_raw(header, (sent, 1), true, false).as_ref(), Some(&thread));
    assert_eq!(mail.receive("2", "mei@pens.example", "theirs@qq.com", "Yes"), thread);
    let messages = mail.store.messages(&thread).unwrap();
    assert_eq!((messages.len(), &*messages[0].rfc_id), (2, "theirs@qq.com"), "what the next answer mentions");
}

#[test]
fn what_has_no_uid_gets_one_and_keeps_it() {
    let mut mail = mail();
    let [inbox] = mail.mailboxes([Role::Inbox]);
    let account = mail.account.clone();
    // Two came in the same second, and one in the next.
    let second = 1_798_077_600;
    let came = [("b", 1_798_077_600_001), ("a", 1_798_077_600_900), ("c", 1_798_077_601_000)];
    let uids = mail.store.number(&account, &came).unwrap();
    assert_eq!(uids, [second, second + 1, second + 2]);
    assert_eq!(mail.store.number(&account, &[("c", 0), ("b", 0)]).unwrap(), [uids[2], uids[0]]);
    // What is here keeps its number, and nobody needs the others.
    mail.receive_in(Role::Inbox, Some((inbox, uids[1])), "1", "mei@pens.example", "", "Lunch?");
    mail.store.forget_numbers(&account).unwrap();
    assert_eq!(mail.store.names(&account, &uids).unwrap(), [(uids[1], "a".to_owned())].into());
    assert!(mail.store.by_name(inbox, None).unwrap().into_keys().eq(["a"]));
}

#[test]
fn a_letter_to_oneself_waits_in_the_inbox() {
    for copies in [[Role::Sent, Role::Inbox], [Role::Inbox, Role::Sent]] {
        let mut mail = mail();
        let mailboxes = mail.mailboxes(copies);
        let [ours, theirs] = ["lihua_abcdefghijkl@lihua.example", "other@lihua.example"].map(|id| {
            let [thread, again] = [0, 1].map(|copy| {
                // Microsoft writes another date into the one that it delivers.
                let second = if copies[copy] == Role::Inbox { 7 } else { 6 };
                let raw = format!(
                    "From: hua@lihua.example\r\nMessage-ID: <{id}>\r\nDate: Tue, 29 Dec 2026 16:14:0{second} +0000\r\n\r\n"
                );
                let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
                let at = Some((mailboxes[copy], id.len() as u32));
                let letter = Letter { at, ..Letter::new(copies[copy], &letter) };
                mail.store.arrive(&mail.account, &letter).unwrap().thread_id
            });
            assert_eq!(thread, again);
            thread
        });
        assert_eq!((mail.place(&ours), mail.place(&theirs)), (Place::Inbox, Place::Inbox));
        assert_eq!(mail.store.messages(&ours).unwrap().len(), 1, "Lihua knows what it has sent");
    }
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
    let [inbox, trash] = mail.mailboxes([Role::Inbox, Role::Trash]);
    mail.know("mei@pens.example");
    mail.clock = lihua_core::now() - 31 * DAY;
    let mut old =
        |uid: u32| mail.receive_in(Role::Inbox, Some((inbox, uid)), &uid.to_string(), "mei@pens.example", "", "Hello");
    let (left, later, thrown, filed) = (old(1), old(2), old(3), old(4));
    mail.act(&Actor::User, Change::Later { until: None }, &later).unwrap();
    mail.clock = lihua_core::now() - 2 * DAY;
    let recent = mail.receive_in(Role::Inbox, Some((inbox, 5)), "5", "mei@pens.example", "", "Hello");

    // As long as older mail shows, its age is not why one is gone.
    mail.store.server_gone(inbox, &[4]).unwrap();
    mail.store.settle(&mail.account).unwrap();
    assert_eq!(mail.place(&filed), Place::Done);

    mail.store.server_gone(inbox, &[1, 2, 3, 5]).unwrap();
    assert!(mail.list("3", "mei@pens.example", (trash, 1), false));
    mail.store.settle(&mail.account).unwrap();
    let places = [&left, &later, &thrown, &recent].map(|thread| mail.place(thread));
    assert_eq!(places, [Place::Inbox, Place::Later, Place::Trash, Place::Done]);
}

#[test]
fn only_what_a_change_is_about_moves_on_the_server() {
    use ServerChange::Move;
    let mut mail = mail();
    mail.know("mei@pens.example");
    let [inbox, archive, trash] = mail.mailboxes([Role::Inbox, Role::Archive, Role::Trash]);
    let thread = mail.receive_in(Role::Archive, Some((archive, 1)), "1", "mei@pens.example", "", "done long ago");
    mail.receive_in(Role::Inbox, Some((inbox, 1)), "2", "mei@pens.example", "1", "deleted on the phone");
    mail.receive_in(Role::Inbox, Some((inbox, 2)), "3", "mei@pens.example", "1", "new");
    mail.store.server_gone(inbox, &[1]).unwrap();
    assert!(mail.list("2", "mei@pens.example", (trash, 1), false));
    mail.store.settle(&mail.account).unwrap();

    // Reading it moves nothing, and Done moves only what is in the inbox.
    mail.act(&Actor::User, Change::Read, &thread).unwrap();
    assert_eq!(moving(&mail), []);
    let done = mail.act(&Actor::User, Change::Done, &thread).unwrap();
    assert_eq!(moving(&mail), [("3".to_owned(), Move(Role::Archive))]);

    // Undone while the server is at it, the message has to come back.
    let want = moves(&mail).remove(0);
    mail.undo(&done);
    assert_eq!(moving(&mail), []);
    mail.store.server_moved(&want, &want.locations, Some((archive, 2))).unwrap();
    assert_eq!(moving(&mail), [("3".to_owned(), Move(Role::Inbox))]);

    // Trash takes the whole conversation along, and Undo brings it all back:
    // what is new to the inbox, and the rest to where it was put away.
    let binned = mail.act(&Actor::User, Change::Trash, &thread).unwrap();
    assert_eq!(moving(&mail), [("1".to_owned(), Move(Role::Trash)), ("3".to_owned(), Move(Role::Trash))]);
    for (want, uid) in moves(&mail).iter().zip(2..) {
        mail.store.server_moved(want, &want.locations, Some((trash, uid))).unwrap();
    }
    assert_eq!(moving(&mail), []);
    mail.undo(&binned);
    let back = [("1", Role::Archive), ("2", Role::Archive), ("3", Role::Inbox)];
    assert_eq!(moving(&mail), back.map(|(id, role)| (id.to_owned(), Move(role))));
}

#[test]
fn undo_puts_back_what_was_in_the_servers_inbox() {
    use ServerChange::Move;
    let mut mail = mail();
    mail.know("mei@pens.example");
    let [inbox, archive] = mail.mailboxes([Role::Inbox, Role::Archive]);
    let thread = mail.receive_in(Role::Archive, Some((archive, 1)), "1", "mei@pens.example", "", "done long ago");
    mail.receive_in(Role::Inbox, Some((inbox, 1)), "2", "mei@pens.example", "1", "new");
    mail.receive_in(Role::Inbox, Some((inbox, 2)), "3", "mei@pens.example", "1", "newer");

    let done = mail.act(&Actor::User, Change::Done, &thread).unwrap();
    for (want, uid) in moves(&mail).iter().zip(2..) {
        mail.store.server_moved(want, &want.locations, Some((archive, uid))).unwrap();
    }
    // By hand it takes one message to bring the conversation back.
    let back = mail.act(&Actor::User, Change::Inbox, &thread).unwrap();
    assert_eq!(moving(&mail), [("3".to_owned(), Move(Role::Inbox))]);
    mail.undo(&back);
    assert_eq!(moving(&mail), []);

    mail.undo(&done);
    assert_eq!(moving(&mail), [("2".to_owned(), Move(Role::Inbox)), ("3".to_owned(), Move(Role::Inbox))]);
}

#[test]
fn a_removed_account_leaves_nothing_behind() {
    let mut mail = mail();
    for n in 0..60 {
        mail.receive(&format!("{n}@pens"), "Tom <tom@pens.example>", "", &"The blue bicycle is yours. ".repeat(300));
    }
    let [trash] = mail.mailboxes([Role::Trash]);
    let cleared = mail.list_old("cleared", "", (trash, 1)).unwrap();
    mail.act(&Actor::User, Change::Read, &cleared).unwrap();
    mail.store.server_gone(trash, &[1]).unwrap();
    mail.store.settle(&mail.account).unwrap();
    assert!(mail.store.thread(&cleared).is_err());
    let id = mail.account.clone();
    mail.order::<()>(&Actor::User, Command::RemoveAccount { id });
    assert_eq!(mail.store.activity(&Actor::User, false, 9).unwrap(), []);
    let Mail { store, _dir: dir, .. } = mail;
    let file = dir.path().join("lihua.db");
    drop(store);
    let left = std::fs::read(file).unwrap();
    assert!(!left.windows(12).any(|bytes| bytes == b"blue bicycle"));
    assert!(left.len() < 400_000, "{} bytes are left", left.len());
}

#[test]
fn accounts_stand_in_the_order_the_user_likes() {
    let mut mail = mail();
    let add = |mail: &mut Mail, name: &str| {
        mail.store.add_account(&format!("hua@{name}.example"), "Li Hua", name, None).unwrap().id
    };
    let [work, boats] = ["work", "boats"].map(|name| add(&mut mail, name));
    let home = mail.account.clone();
    let order = |mail: &Mail| -> Vec<_> { mail.store.accounts().unwrap().into_iter().map(|it| it.id).collect() };
    let arrange = |ids: &[&String]| Command::ArrangeAccounts { ids: ids.iter().copied().cloned().collect() };
    assert!(mail.refused(&agent(), arrange(&[&boats])).contains("only the user"));
    mail.order::<()>(&Actor::User, arrange(&[&boats, &home, &work]));
    assert_eq!(order(&mail), [&boats, &home, &work].map(String::as_str));

    // On another device one was removed meanwhile, and one came.
    mail.order::<()>(&Actor::User, Command::RemoveAccount { id: home.clone() });
    let pens = add(&mut mail, "pens");
    mail.order::<()>(&Actor::User, arrange(&[&work, &home, &boats]));
    assert_eq!(order(&mail), [&work, &boats, &pens].map(String::as_str));
}

#[test]
fn a_new_account_has_a_color_that_no_other_has() {
    let mut mail = mail();
    for n in 1..6 {
        mail.store.add_account(&format!("hua@{n}.example"), "Li Hua", "", None).unwrap();
    }
    let colors = |mail: &Mail| -> Vec<_> { mail.store.accounts().unwrap().into_iter().map(|it| it.color).collect() };
    assert_eq!(colors(&mail), [0, 1, 2, 3, 4, 5]);
    for n in [2, 4] {
        let id = mail.store.account(&format!("hua@{n}.example")).unwrap().id;
        mail.order::<()>(&Actor::User, Command::RemoveAccount { id });
        mail.store.add_account(&format!("hua@{n}{n}.example"), "Li Hua", "", None).unwrap();
    }
    assert_eq!(colors(&mail), [0, 1, 3, 5, 2, 4]);
    // There are no more than these in the theme.
    mail.store.add_account("hua@7.example", "Li Hua", "", None).unwrap();
    assert_eq!(colors(&mail).last(), Some(&0));
}

#[test]
fn a_letter_leaves_from_where_its_reader_knows_the_user() {
    let mut mail = mail();
    let work = mail.store.add_account("hua@work.example", "Li Hua", "Work", None).unwrap().id;
    let boats = mail.account_with("aliases", json!(["hua@boats.example"]));
    mail.order::<()>(&Actor::User, boats);
    let home = mail.account.clone();
    let from = |mail: &Mail, to: &str| mail.store.known_to(to).unwrap();
    let sent = |mail: &mut Mail, id: &str, from: &str, to: &str| {
        mail.clock += 60_000;
        let raw = format!("From: {from}\r\nTo: {to}\r\nMessage-ID: <{id}>\r\n\r\nHello\r\n");
        let letter = mime::read(raw.as_bytes(), mail.clock, Held::Whole).unwrap();
        mail.store.arrive(&mail.account, &Letter::new(Role::Sent, &letter)).unwrap();
    };
    assert_eq!(from(&mail, "tom@pens.example"), None);

    // Whatever Tom writes to, he was written to from here last.
    sent(&mut mail, "1", "hua@lihua.example", "Tom <Tom@pens.example>");
    sent(&mut mail, "2", "hua@boats.example", "ann@pens.example, tom@pens.example");
    // Through one account in the name of another, as Gmail does it.
    sent(&mut mail, "3", "hua@work.example", "bo@pens.example");
    mail.account = work.clone();
    mail.receive("4", "tom@pens.example", "", "Hello at work");
    mail.receive("5", "mei@pens.example", "", "Hello at work");
    for (whom, account, address) in [
        ("Tom@pens.example ", &home, "hua@boats.example"),
        ("bo@pens.example", &work, "hua@work.example"),
        ("mei@pens.example", &work, "hua@work.example"),
    ] {
        assert_eq!(from(&mail, whom), Some((account.clone(), address.into())), "{whom}");
    }
}

#[test]
fn an_address_can_get_a_mailbox_of_its_own() {
    let mut mail = mail();
    let both = mail.account_with("aliases", json!(["hua@boats.example", "hua@work.example"]));
    mail.order::<()>(&Actor::User, both);
    let mut add = || mail.store.add_account("Hua@work.example", "Li Hua", "Work", None);
    let work = add().unwrap();
    assert!(add().is_err(), "it is here now");
    assert_eq!(mail.store.account("hua@work.example").unwrap().id, work.id);
    assert_eq!(mail.store.account(&mail.account).unwrap().aliases, ["hua@boats.example"]);
}

#[test]
fn an_answer_leaves_from_the_address_its_letter_came_to() {
    let mut mail = mail();
    let raw = |id: &str, from: &str, to: &str| {
        let raw = format!("From: {from}\r\nTo: {to}\r\nMessage-ID: <{id}>\r\nSubject: Boats\r\n\r\nHello\r\n");
        mime::read(raw.as_bytes(), lihua_core::now() - DAY, Held::Whole).unwrap()
    };
    // What the user has written from before is an address of theirs. Whoever
    // mostly writes to them is not, even when they pass that mail on as it is.
    for n in 0..3 {
        for (role, id, from, to) in [
            (Role::Sent, "boats", "Li Hua <Hua@boats.example>", "mei@pens.example"),
            (Role::Sent, "passed", "Tom <tom@pens.example>", "mei@pens.example"),
            (Role::Inbox, "came", "Tom <tom@pens.example>", "hua@lihua.example"),
        ] {
            let mail_of_old = raw(&format!("{id}{n}"), from, to);
            let flags = Flags { seen: true, flagged: false };
            let letter = Letter { flags, old: true, ..Letter::new(role, &mail_of_old) };
            mail.store.arrive(&mail.account, &letter).unwrap();
        }
    }
    mail.store.synced(&mail.account, None).unwrap();
    let account = mail.store.account("hua@boats.example").unwrap();
    assert_eq!((account.id == mail.account, &account.aliases[..]), (true, &["hua@boats.example".to_owned()][..]));

    let letter = raw("1", "Mei <mei@pens.example>", "hua@boats.example, tom@pens.example");
    let came = mail.store.arrive(&mail.account, &Letter::new(Role::Inbox, &letter)).unwrap();
    let write = mail.store.reply(&mail.store.message(&came.message_id).unwrap(), true).unwrap();
    let to: Vec<_> = write.to.iter().map(|person| person.address.as_str()).collect();
    assert_eq!((write.from.as_str(), to), ("hua@boats.example", vec!["mei@pens.example", "tom@pens.example"]));
    let write = Write { body: "Yes".into(), ..write };
    let draft = mail.write(&Actor::User, None, write.clone());
    let outgoing = mail.store.compose(&draft.id).unwrap();
    assert_eq!(outgoing.from, "hua@boats.example");
    assert!(String::from_utf8(outgoing.raw).unwrap().contains("<hua@boats.example>"));

    // Nobody writes from an address that is not the user's.
    let other = Write { from: "tom@pens.example".into(), ..write };
    assert!(
        mail.refused(&agent(), Command::Write { over: None, write: other, reason: None }).contains("is no address of")
    );
    let wrong = mail.account_with("aliases", json!(["not an address"]));
    assert!(mail.refused(&Actor::User, wrong).contains("is no mail address"));
    let none = mail.account_with("aliases", json!([]));
    mail.order::<()>(&Actor::User, none);
    let now = mail.store.draft(&draft.id).unwrap();
    assert_eq!(now.from, "hua@lihua.example");
    assert_ne!(now.version, draft.version, "whoever looked at it has not seen this");
}
