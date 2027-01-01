//! What becomes of letters that ask the user to a meeting, move it, call it
//! off or answer. The calendar files are as Google and Outlook write them.

use lihua_core::{
    Answer, Draft, DraftState, Every, Held, Kind, Level, Method, Person, Place, Problem, ProblemKind, Repeats, Role,
    Store, Thread,
    mime::{self, Incoming},
    store::{Actor, Change, Command, Filter, Letter, ListEntry, Outcome, Part, ThreadRef, View, Write},
};

const ME: &str = "hua@lihua.example";
/// 2 March 2027, 12:00 in UTC.
const NOW: i64 = 1_803_988_800_000;
const HOUR: i64 = 3_600_000;

/// What Google says of a weekly meeting. `more` are lines of its own.
fn event(method: &str, more: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\nPRODID:-//Google Inc//Google Calendar 70.9054//EN\nVERSION:2.0\nMETHOD:{method}\nBEGIN:VEVENT\n\
         {more}\n\
         ORGANIZER;CN=Mei Lin:mailto:Mei@pens.example\n\
         UID:77abc@google.com\n\
         ATTENDEE;CUTYPE=INDIVIDUAL;ROLE=REQ-PARTICIPANT;PARTSTAT=ACCEPTED;CN=Mei Lin;X-NUM-GUESTS=0:mailto:mei@pens.example\n\
         ATTENDEE;CUTYPE=INDIVIDUAL;ROLE=REQ-PARTICIPANT;PARTSTAT=NEEDS-ACTION;RSVP=\n TRUE;CN=hua@lihua.example;X-NUM-GUESTS=0:mailto:hua@lihua.example\n\
         ATTENDEE;CUTYPE=INDIVIDUAL;ROLE=OPT-PARTICIPANT;PARTSTAT=TENTATIVE;CN=Tom:mailto:tom@pens.example\n\
         ATTENDEE;CUTYPE=RESOURCE;ROLE=REQ-PARTICIPANT;PARTSTAT=ACCEPTED;CN=Room 3:mailto:r3@resource.example\n\
         X-GOOGLE-CONFERENCE:https://meet.google.com/abc-defg-hij\n\
         DESCRIPTION:Bring the paper signs\\, please.\\n\\n-::~:~::~:~:~::~:~::-\\nJoin with Google Meet: h\n ttps://meet.google.com/abc-defg-hij\\n-::~:~::~:~:~::~:~::-\n\
         SEQUENCE:0\nSTATUS:CONFIRMED\nSUMMARY:Signs\\, weekly\nEND:VEVENT\nEND:VCALENDAR\n"
    )
}

/// Every Tuesday at nine in New York, but for the 9th.
const WEEKLY: &str = "DTSTART;TZID=America/New_York:20270302T090000\nDTEND;TZID=America/New_York:20270302T093000\n\
    RRULE:FREQ=WEEKLY;BYDAY=TU\nEXDATE;TZID=America/New_York:20270309T090000";

/// A letter with a calendar file twice, for programs and for people.
fn letter(id: &str, from: &str, to: &str, at: i64, file: &str) -> Incoming {
    let raw = format!(
        "From: {from}\nTo: {to}\nMessage-ID: <{id}@google.example>\nSubject: Invitation: Signs, weekly @ Weekly\n\
         MIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=m\n\n\
         --m\nContent-Type: multipart/alternative; boundary=a\n\n\
         --a\nContent-Type: text/plain; charset=utf-8\n\nYou have been invited.\n\
         --a\nContent-Type: text/calendar; charset=utf-8; method=REQUEST\n\n{file}\n--a--\n\
         --m\nContent-Type: application/ics; name=invite.ics\nContent-Disposition: attachment; filename=invite.ics\n\n{file}\n--m--\n"
    );
    mime::read(raw.replace('\n', "\r\n").as_bytes(), at, Held::Whole).unwrap()
}

struct Mail {
    store: Store,
    account: String,
    _dir: tempfile::TempDir,
}

fn mail() -> Mail {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let account = store.add_account(ME, "Li Hua", "Letters", None).unwrap().id;
    Mail { store, account, _dir: dir }
}

impl Mail {
    fn arrive(&mut self, role: Role, mail: &Incoming) -> Thread {
        let id = self.store.arrive(&self.account, &Letter::new(role, mail)).unwrap().thread_id;
        self.store.thread(&id).unwrap()
    }

    fn all(&self, view: View, part: Option<Part>) -> Vec<Thread> {
        self.store.threads(&Filter { view, part, limit: 9, ..Filter::default() }).unwrap()
    }

    fn know(&mut self, address: &str) {
        self.arrive(Role::Inbox, &letter("hello", address, ME, NOW - HOUR, ""));
        self.store.order::<Outcome>(&Actor::User, Command::Welcome { address: address.into() }).unwrap();
    }

    /// Says to the meeting in a conversation whether the user comes.
    fn answer(&mut self, actor: &Actor, thread: &str, answer: Answer) -> Draft {
        let message = self.store.messages(thread).unwrap().pop().unwrap();
        let write = self.store.answer(&message, answer).unwrap();
        let draft =
            self.store.order::<Draft>(actor, Command::Write { over: None, write, reason: None }).unwrap().version;
        self.store.order(actor, Command::Send { draft, at: None, reason: None }).unwrap()
    }
}

#[test]
fn an_invitation_is_read_from_its_calendar_file() {
    let mail = letter("1", "Mei Lin <mei@pens.example>", ME, NOW, &event("REQUEST", WEEKLY));
    assert_eq!((mail.kind, mail.files.len()), (Kind::Invitation, 1));
    assert_eq!((&*mail.files[0].name, mail.files[0].inline), ("invite.ics", true));

    let meeting = mail.meeting.unwrap();
    assert_eq!((meeting.method, &*meeting.title), (Method::Request, "Signs, weekly"));
    assert_eq!((meeting.start, meeting.end, meeting.all_day), (NOW + 2 * HOUR, NOW + 5 * HOUR / 2, false));
    assert_eq!((&*meeting.place, &*meeting.notes), ("", "Bring the paper signs, please."));
    assert!(meeting.form);
    assert_eq!(meeting.link.as_deref(), Some("https://meet.google.com/abc-defg-hij"));
    assert_eq!(meeting.organizer, Person::new("Mei Lin", "mei@pens.example"));
    let guests: Vec<_> = meeting.guests.iter().map(|it| (it.person.display(), it.answer, it.optional)).collect();
    assert_eq!(
        guests,
        [("Mei Lin", Some(Answer::Accepted), false), ("hua", None, false), ("Tom", Some(Answer::Tentative), true)]
    );
    // It goes on at nine in New York, whose clocks go forward on the 14th.
    let Repeats { every, interval, until, dates, .. } = meeting.repeats.unwrap();
    assert_eq!((every, interval, until), (Every::Week, 1, None));
    let days = dates.iter().map(|at| (at - NOW) as f64 / (24 * HOUR) as f64 * 24.0).take(3).collect::<Vec<_>>();
    assert_eq!(days, [2.0, 14.0 * 24.0 + 1.0, 21.0 * 24.0 + 1.0]);
}

#[test]
fn a_series_goes_on_for_as_long_as_its_letter_is_kept() {
    let mut mail = mail();
    let file = event("REQUEST", &WEEKLY.replace("2027", "2010"));
    let long_ago = NOW - 17 * 365 * 24 * HOUR;
    let thread = mail.arrive(Role::Inbox, &letter("1", "mei@pens.example", ME, long_ago, &file));
    let (now, week) = (lihua_core::now(), 7 * 24 * HOUR);
    let dates = thread.meeting.unwrap().repeats.unwrap().dates;
    assert_eq!(dates.len(), 7);
    // The clocks go forward in some week.
    assert!((now - HOUR..now + week + HOUR).contains(&dates[0]), "{dates:?}");
}

#[test]
fn an_invitation_to_a_series_that_is_on_begins_with_today() {
    let first = |lines: &str, at: i64| {
        let meeting = letter("1", "mei@pens.example", ME, at, &event("REQUEST", lines)).meeting.unwrap();
        meeting.repeats.unwrap().dates[0]
    };
    // Asked to come in the middle of it, and on the day itself.
    assert_eq!(first(WEEKLY, NOW + 2 * HOUR + HOUR / 4), NOW + 2 * HOUR);
    let days = "DTSTART;VALUE=DATE:20270302\nDTEND;VALUE=DATE:20270303\nRRULE:FREQ=DAILY";
    assert_eq!(first(days, NOW), NOW - 12 * HOUR);
}

#[test]
fn a_calendar_file_may_say_it_in_other_ways() {
    let read = |lines: &str| {
        let file = event("REQUEST", lines).replace("STATUS:CONFIRMED\n", "").replace("X-GOOGLE-CONFERENCE", "X-OTHER");
        letter("1", "mei@pens.example", ME, NOW, &file).meeting.unwrap()
    };
    // Outlook has names of its own for time zones.
    let outlook =
        read("DTSTART;TZID=\"Eastern Standard Time\":20270302T090000\nDURATION:PT30M\nLOCATION:Pier 2\\, by the ferry");
    assert_eq!((outlook.start, outlook.end), (NOW + 2 * HOUR, NOW + 5 * HOUR / 2));
    assert_eq!((&*outlook.place, outlook.link), ("Pier 2, by the ferry", None));

    let days =
        read("DTSTART;VALUE=DATE:20270302\nDTEND;VALUE=DATE:20270304\nLOCATION:https://us02web.zoom.us/j/1?pwd=2");
    assert_eq!((days.start, days.end, days.all_day), (NOW - 12 * HOUR, NOW + 36 * HOUR, true));
    assert_eq!((&*days.place, days.link.as_deref()), ("", Some("https://us02web.zoom.us/j/1?pwd=2")));

    assert_eq!(read("DTSTART:20270302T140000Z\nSTATUS:CANCELLED").method, Method::Cancel);
    // One that asks nothing is a file to open.
    let ticket = letter("1", "mei@pens.example", ME, NOW, &event("PUBLISH", WEEKLY));
    assert!(ticket.meeting.is_none() && ticket.files.iter().all(|file| !file.inline));
}

#[test]
fn all_letters_about_a_meeting_are_one_conversation() {
    let mut mail = mail();
    let asked = letter("1", "Mei Lin <mei@pens.example>", ME, NOW, &event("REQUEST", WEEKLY));
    let thread = mail.arrive(Role::Inbox, &asked);
    // Whoever is not known waits, with what they ask to as well.
    assert_eq!((thread.place, thread.kind), (Place::Screener, Kind::Invitation));
    mail.store.order::<Outcome>(&Actor::User, Command::Welcome { address: "mei@pens.example".into() }).unwrap();

    // Later letters mention none of those before.
    let moved = "DTSTART:20270309T150000Z\nRECURRENCE-ID:20270309T140000Z";
    let file = event("REQUEST", moved).replace("Signs\\, weekly", "Signs, at the pier");
    let thread = mail.arrive(Role::Inbox, &letter("2", "Mei Lin <mei@pens.example>", ME, NOW + HOUR, &file));
    assert_eq!((thread.count, thread.place, &*thread.subject), (2, Place::Inbox, "Signs, at the pier"));
    let now = thread.meeting.unwrap();
    assert_eq!((now.one, now.start), (Some(NOW + 170 * HOUR), NOW + 171 * HOUR));
    assert!(now.guests.is_empty() && now.notes.is_empty());

    let off = letter("3", "Mei Lin <mei@pens.example>", ME, NOW + 2 * HOUR, &event("CANCEL", WEEKLY));
    let thread = mail.arrive(Role::Inbox, &off);
    assert_eq!((thread.count, thread.meeting.map(|it| it.method)), (3, Some(Method::Cancel)));
    assert_eq!(mail.all(View::Inbox, Some(Part::Invitations)).len(), 1);
    let counts = mail.store.counts(None).unwrap();
    assert_eq!((counts.inbox, counts.invitations, counts.people, counts.unread), (1, 1, 0, 1));
}

#[test]
fn old_letters_about_a_meeting_find_each_other_once_they_are_read() {
    let mut mail = mail();
    let entry = ListEntry { name: "Archive".into(), role: Role::Archive, folder: None };
    let archive = mail.store.set_mailboxes(&mail.account, &[entry], false).unwrap()[0].id;
    let letters = ["1", "2"].map(|id| letter(id, "mei@pens.example", ME, NOW, &event("REQUEST", WEEKLY)));
    for (uid, whole) in letters.iter().enumerate() {
        let listed = Incoming { held: Held::Nothing, files: vec![], meeting: None, ..whole.clone() };
        let at = Some((archive, uid as u32 + 1));
        let letter = Letter { at, old: true, ..Letter::new(Role::Archive, &listed) };
        mail.store.list(&mail.account, &[letter]).unwrap();
    }
    assert_eq!(mail.all(View::Done, None).len(), 2);
    let whole = letters.map(|letter| (letter.id(&mail.account), Some(letter)));
    mail.store.fill(&whole, true).unwrap();
    let done = mail.all(View::Done, None);
    assert_eq!((done.len(), done[0].count, done[0].kind), (1, 2, Kind::Invitation));
}

#[test]
fn an_answer_goes_to_the_organizers_calendar() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let now = lihua_core::now();
    let asked = letter("1", "mei@pens.example", ME, now - HOUR, &event("REQUEST", WEEKLY));
    let thread = mail.arrive(Role::Inbox, &asked);
    assert_eq!(thread.meeting.unwrap().answer, None);

    let draft = mail.answer(&Actor::User, &thread.id, Answer::Accepted);
    assert_eq!((draft.state, &*draft.subject), (DraftState::Queued, "Accepted: Signs, weekly"));
    assert_eq!((&*draft.from, &draft.to[..]), (ME, &[Person::new("Mei Lin", "mei@pens.example")][..]));

    let raw = mail.store.compose(&draft.id).unwrap().raw;
    let text = String::from_utf8_lossy(&raw);
    assert!(text.contains("text/calendar; method=\"REPLY\"") || text.contains("text/calendar; method=REPLY"), "{text}");
    let sent = mime::read(&raw, now + HOUR, Held::Whole).unwrap();
    assert_eq!((sent.kind, &*sent.text), (Kind::Notice, "Li Hua has accepted this invitation."));
    let said = sent.meeting.as_ref().unwrap();
    assert_eq!((said.method, &*said.uid, said.one), (Method::Reply, "77abc@google.com", None));
    assert_eq!((said.guests.len(), &*said.guests[0].person.address), (1, ME));
    assert_eq!((said.answer, said.start), (Some(Answer::Accepted), NOW + 2 * HOUR));

    mail.store.draft_went_out(&draft.id, &sent.rfc_id).unwrap();
    mail.store.file_draft(&draft.id, &sent).unwrap();
    // The invitation says so, and is otherwise as it was and where it was.
    let answered = mail.store.thread(&thread.id).unwrap();
    assert_eq!((answered.place, answered.count, answered.date), (Place::Inbox, 1, thread.date));
    assert_eq!((answered.kind, &*answered.senders), (Kind::Invitation, &["Mei Lin".to_owned()][..]));
    assert_eq!(answered.meeting.unwrap().answer, Some(Answer::Accepted));
    assert_eq!(mail.all(View::Sent, None)[0].id, thread.id);
    assert_eq!(mail.store.messages(&thread.id).unwrap()[0].meeting.as_ref().unwrap().answer, Some(Answer::Accepted));

    // Once it is moved, nobody knows whether they come then, also if they had only not seen that when they answered.
    for (id, at) in [("2", now - HOUR / 2), ("3", now + HOUR)] {
        let moved = letter(id, "mei@pens.example", ME, at, &event("REQUEST", "DTSTART:20270302T150000Z"));
        assert_eq!(mail.arrive(Role::Inbox, &moved).meeting.unwrap().answer, None);
    }

    // What they said is none of the letters that they have seen, which are read then.
    let mut read = |seen| {
        let threads = vec![ThreadRef { id: thread.id.clone(), seen: Some(seen) }];
        let read = Command::Act { change: Change::Read, threads, reason: None };
        mail.store.order::<Outcome>(&Actor::User, read).unwrap();
        mail.store.thread(&thread.id).unwrap().unread
    };
    assert_eq!((read(2), read(3)), (true, false));
}

#[test]
fn an_answer_counts_as_long_as_it_is_on_its_way() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let thread = mail.arrive(Role::Inbox, &letter("1", "mei@pens.example", ME, NOW, &event("REQUEST", WEEKLY))).id;
    let said = |mail: &Mail| {
        let letters = mail.store.messages(&thread).unwrap().into_iter().map(|it| it.meeting.unwrap().answer);
        (letters.collect::<Vec<_>>(), mail.store.thread(&thread).unwrap().meeting.unwrap().answer)
    };
    let (yes, no) = (Some(Answer::Accepted), Some(Answer::Declined));
    let draft = mail.answer(&Actor::User, &thread, Answer::Accepted);
    assert_eq!(said(&mail), (vec![yes], yes));
    mail.store.order::<()>(&Actor::User, Command::Discard { draft: draft.version }).unwrap();
    assert_eq!(said(&mail), (vec![None], None));

    // Of two on their way it is the one that they chose last.
    let first = mail.answer(&Actor::User, &thread, Answer::Accepted);
    mail.store.take_draft(&mail.account, lihua_core::now() + HOUR).unwrap().unwrap();
    mail.answer(&Actor::User, &thread, Answer::Declined);
    std::thread::sleep(std::time::Duration::from_millis(2));
    mail.store.draft_went_out(&first.id, "1@lihua.example").unwrap();

    // What they say to the series is not what they say to one of its dates.
    let one = "DTSTART:20270309T150000Z\nRECURRENCE-ID:20270309T140000Z";
    mail.arrive(Role::Inbox, &letter("2", "mei@pens.example", ME, NOW + HOUR, &event("REQUEST", one)));
    assert_eq!(said(&mail), (vec![no, None], None));
    let draft = mail.answer(&Actor::User, &thread, Answer::Accepted);
    assert_eq!(said(&mail), (vec![no, yes], yes));
    let error = Problem { kind: ProblemKind::Refused, host: None, said: None, text: "no".into() };
    mail.store.draft_failed(&draft.id, &error).unwrap();
    assert_eq!(said(&mail), (vec![no, None], None));
}

#[test]
fn an_agent_answers_as_it_may_write() {
    let mut mail = mail();
    mail.know("mei@pens.example");
    let agent = Actor::Agent("claude-code".into());
    mail.store.order::<()>(&agent, Command::Meet).unwrap();
    let thread = mail.arrive(Role::Inbox, &letter("1", "mei@pens.example", ME, NOW, &event("REQUEST", WEEKLY))).id;
    assert_eq!(mail.answer(&agent, &thread, Answer::Declined).state, DraftState::Queued);
    mail.store
        .order::<()>(&Actor::User, Command::AgentLevel { name: "claude-code".into(), level: Level::Read })
        .unwrap();
    let message = mail.store.messages(&thread).unwrap().pop().unwrap();
    let write: Write = mail.store.answer(&message, Answer::Accepted).unwrap();
    assert!(mail.store.order::<Draft>(&agent, Command::Write { over: None, write, reason: None }).is_err());
}

#[test]
fn a_canceled_meeting_takes_no_answer_and_a_guests_answer_is_a_notice() {
    let mut mail = mail();
    mail.know("tom@pens.example");
    let off = mail.arrive(Role::Inbox, &letter("1", "tom@pens.example", ME, NOW, &event("CANCEL", WEEKLY)));
    let message = mail.store.messages(&off.id).unwrap().pop().unwrap();
    assert!(mail.store.answer(&message, Answer::Accepted).is_err());

    let title = message.meeting.unwrap().title;
    let file = event("REPLY", WEEKLY).replace("77abc", "88def");
    let said = mail.arrive(Role::Inbox, &letter("2", "tom@pens.example", ME, NOW, &file));
    assert_eq!((said.kind, said.meeting.unwrap().method, said.subject), (Kind::Notice, Method::Reply, title));
}
