//! What a phone tells of mail while Lihua is not open. The app cannot say it
//! then, for nothing of it runs, so it leaves its words here.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Account, Answer, Draft, DraftState, Error, Event, Kind, Meeting, Message, Method, Notify, Place, Result, Store,
    Thread, Way, now,
    store::{Actor, Change, Command, Filter, ThreadRef, View},
};

/// How the app says things, in the language the user has chosen for it.
/// `%{name}`, `%{code}` and `%{title}` stand where these go, once in each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Phrases {
    /// How it writes times, such as `en-US-u-hc-h23`.
    pub locale: String,
    /// What the user finds these notices under in the system's settings.
    pub mail: String,
    /// Somebody new wrote.
    pub stranger: String,
    pub code: String,
    /// The conversation is back that the user had put off,
    pub due: String,
    /// or in which nobody has answered them.
    pub unanswered: String,
    /// What a letter is called that has no subject.
    pub untitled: String,
    /// What somebody does about a meeting, said after their name.
    pub asks: String,
    pub moves: String,
    pub cancels: String,
    pub accepted: String,
    pub tentative: String,
    pub declined: String,
    /// A letter to somebody was not sent, or may not have been.
    pub not_sent: String,
    pub unsure: String,
    /// A button did nothing, for the letter is not here and the server is out of
    /// reach.
    pub undone: String,
    /// What stands on the buttons,
    pub buttons: BTreeMap<Way, String>,
    /// and the letters that go out when the user answers an invitation by one.
    pub answers: BTreeMap<Answer, Words>,
}

/// A letter that the app writes for the user.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Words {
    pub subject: String,
    pub body: String,
}

/// One thing to tell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    /// The conversation it is about, or the letter that did not leave.
    pub id: String,
    /// Who it is from,
    pub title: String,
    /// what it is called,
    pub subject: String,
    /// and how it begins. Of a conversation that is back it says that instead.
    pub text: String,
    /// Who wrote, for their face to stand beside it.
    pub sender: Option<Sender>,
    /// What can be done about it right there.
    pub buttons: Vec<Button>,
    /// When that came, or came back: the user had put it off until then.
    pub at: i64,
    pub back: bool,
}

/// Whom a face belongs to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sender {
    pub address: String,
    /// It has a logo, if anything.
    pub machine: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Button {
    /// What the app hears when it is pressed.
    pub id: String,
    pub label: String,
    /// Whether it leads to the app, which comes to the front for it. Anything else is done where the user is.
    pub front: bool,
    /// Whether a letter goes out in the user's name, so that a phone has to know that it is them.
    #[serde(default)]
    pub sends: bool,
}

/// What the system is to say at its time, since nothing of Lihua may run then: a
/// conversation is back that the user had put off.
#[derive(Serialize, Deserialize)]
struct Reminder {
    notice: Notice,
    /// Whether it has said so. This store may hear of it only later.
    said: bool,
}

/// How many the system has at a time. An iPhone takes no more than 64.
const REMINDERS: u32 = 50;

/// What an iPhone asks its server when it was called. The call itself says no
/// more than the `id`.
#[derive(Serialize, Deserialize)]
pub struct Asked {
    pub id: String,
    pub phrases: Phrases,
    /// What the phone still shows.
    pub lying: Vec<String>,
}

/// What the server answers.
#[derive(Serialize, Deserialize)]
pub struct Told {
    pub notice: Notice,
    /// The number of a change at the server since which that is so. The phone may
    /// not have heard of it yet.
    pub change: i64,
    /// The time that the phone writes in the place of `%{time}` in its text.
    pub when: Option<Span>,
    /// What whoever wrote looks like, as a PNG in Base64.
    pub face: Option<String>,
    /// What of all that does not wait for the user any more. This one may be
    /// among them.
    pub over: Vec<String>,
    /// The number for the icon of the app.
    pub unread: u32,
}

/// When a meeting takes place, for the system to write it as the user is used to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub from: i64,
    pub to: i64,
    /// It takes whole days, from the one in UTC that `from` is in to that of `to`.
    pub days: bool,
}

impl Span {
    /// The next time, or the last once it is over.
    fn of(meeting: &Meeting) -> Span {
        let next = meeting.repeats.as_ref().and_then(|repeats| repeats.dates.first());
        let from = *next.unwrap_or(&meeting.start);
        let to = from + meeting.end - meeting.start;
        Span { from, to: if meeting.all_day { from.max(to - 1) } else { to }, days: meeting.all_day }
    }
}

impl Store {
    /// Keeps how the app says things now.
    pub fn leave_phrases(&self, phrases: &Phrases) -> Result<()> {
        Ok(std::fs::write(self.dir().join("phrases.json"), serde_json::to_vec(phrases)?)?)
    }

    /// `None` as long as the app has left none.
    pub fn phrases(&self) -> Option<Phrases> {
        serde_json::from_slice(&std::fs::read(self.dir().join("phrases.json")).ok()?).ok()
    }

    /// What there is to tell of what has happened, as far as it still waits for
    /// the user: what matters most first, and each conversation once.
    pub fn notices(&self, events: &[Event], phrases: &Phrases, time: impl Fn(Span) -> String) -> Result<Vec<Notice>> {
        let mut news = vec![];
        for event in events {
            if !matches!(event, Event::Due { thread_id } if self.was_reminded(thread_id)?) {
                news.push(event);
            }
        }
        self.waiting(news)?.iter().map(|id| self.notice(id, phrases, &time)).collect()
    }

    /// The same as what each is about: a conversation, or a letter that did not leave.
    pub fn waiting<'a>(&self, events: impl IntoIterator<Item = &'a Event>) -> Result<Vec<String>> {
        let about = events.into_iter().filter_map(|event| match event {
            Event::Arrived { thread_id, .. } | Event::Due { thread_id } => Some(thread_id),
            Event::NotSent { draft_id, .. } => Some(draft_id),
            _ => None,
        });
        let mut waiting = vec![];
        for id in about.collect::<BTreeSet<_>>() {
            if !self.still_waits(id)? {
                continue;
            }
            let matters = if is_draft(id) {
                ([true; 4], self.draft(id)?.updated_at)
            } else {
                let thread = self.thread(id)?;
                let human = matches!(thread.kind, Kind::Person | Kind::Invitation | Kind::Returned);
                ([false, thread.code.is_some(), thread.priority.is_some(), human], came(&thread))
            };
            waiting.push((Reverse(matters), id));
        }
        waiting.sort();
        Ok(waiting.into_iter().map(|(_, id)| id.clone()).collect())
    }

    /// What there is to say of one of them now.
    pub fn notice(&self, id: &str, phrases: &Phrases, time: impl Fn(Span) -> String) -> Result<Notice> {
        if is_draft(id) {
            let stuck = Some(self.draft(id)?).filter(is_stuck);
            // It may have left since.
            return stuck.map(|draft| phrases.unsent(&draft)).ok_or_else(|| Error::NotFound(id.to_owned()));
        }
        let thread = self.thread(id)?;
        self.news(phrases, &thread, back_since(&thread), &time)
    }

    /// When the newest letter of a conversation came, or since when it is back.
    pub fn came(&self, thread_id: &str) -> Result<i64> {
        self.thread(thread_id).map(|thread| came(&thread))
    }

    /// Whether what a phone was told of is here: a conversation, or a letter that
    /// did not leave.
    pub fn knows(&self, id: &str) -> Result<bool> {
        let known = if is_draft(id) { self.draft(id).map(drop) } else { self.thread(id).map(drop) };
        match known {
            Err(Error::NotFound(_)) => Ok(false),
            known => known.map(|()| true),
        }
    }

    /// Whether something that was told still waits for the user, so that nobody
    /// has read it or put it away since.
    pub fn still_waits(&self, id: &str) -> Result<bool> {
        let waits = if is_draft(id) {
            self.draft(id).map(|draft| is_stuck(&draft))
        } else {
            let open = |thread: &Thread| matches!(thread.place, Place::Inbox | Place::Screener);
            self.thread(id).map(|thread| open(&thread) && thread.unread || back_since(&thread).is_some())
        };
        match waits {
            Err(Error::NotFound(_)) => Ok(false),
            waits => waits,
        }
    }

    /// What there is to say of a conversation, with what can be done about it.
    /// It may be `back` since some time.
    fn news(
        &self,
        phrases: &Phrases,
        thread: &Thread,
        back: Option<i64>,
        time: &impl Fn(Span) -> String,
    ) -> Result<Notice> {
        let messages = self.messages(&thread.id)?;
        let buttons = self.ways_of(thread, &messages)?.into_iter().filter_map(|way| phrases.button(way)).collect();
        Ok(Notice { buttons, ..phrases.news(thread, &messages, back, time) })
    }

    /// The ways to deal with the newest letter of a conversation right where the
    /// user is told of it, the likeliest first.
    pub fn ways(&self, thread_id: &str) -> Result<Vec<Way>> {
        self.ways_of(&self.thread(thread_id)?, &self.messages(thread_id)?)
    }

    fn ways_of(&self, thread: &Thread, messages: &[Message]) -> Result<Vec<Way>> {
        if thread.code.is_some() {
            return Ok(vec![Way::Copy]);
        }
        if thread.place == Place::Screener {
            return Ok(vec![Way::Welcome, Way::Block]);
        }
        let last = messages.last().filter(|last| !last.outgoing);
        if let Some(meeting) = last.and_then(|last| last.meeting.as_ref())
            && meeting.answer.is_none()
            && self.asks(meeting)?
        {
            return Ok(vec![Way::Accepted, Way::Tentative, Way::Declined]);
        }
        Ok(match thread.kind {
            Kind::Person | Kind::Invitation => vec![Way::Reply, Way::Done],
            _ => vec![Way::Done],
        })
    }

    /// Whether somebody else asks the user to a meeting that is still to come.
    fn asks(&self, meeting: &Meeting) -> Result<bool> {
        let accounts = self.accounts()?;
        let is_own = accounts.iter().flat_map(Account::addresses).any(|own| *own == meeting.organizer.address);
        let is_over = Span::of(meeting).from <= meeting.over(now(), &TimeZone::system());
        Ok(meeting.method == Method::Request && !is_own && !is_over)
    }

    /// Deals with the newest letter of a conversation in one of these ways, for a
    /// user who does not see the app. To copy its code and to write a reply is
    /// not for a store.
    pub fn deal(&mut self, thread_id: &str, way: Way) -> Result<()> {
        let Thread { address, count, .. } = self.thread(thread_id)?;
        // A letter that has come to another device meanwhile is not put away with it.
        let threads = vec![ThreadRef { id: thread_id.to_owned(), seen: Some(count) }];
        let act = |change| Command::Act { change, threads, reason: None };
        if let Some(answer) = way.answer()
            && !self.respond(thread_id, answer)?
        {
            return Ok(());
        }
        let command = match way {
            Way::Copy | Way::Reply => return Ok(()),
            Way::Welcome => Command::Welcome { address },
            Way::Block => Command::Block { address },
            Way::Accepted | Way::Tentative | Way::Declined => act(Change::Read),
            Way::Done => act(Change::Done),
        };
        self.order::<Value>(&Actor::User, command).map(drop)
    }

    /// Says to whoever asks the user to a meeting if they come, in the words that
    /// the app left here. False if there is still something to read: what has come
    /// since, or that it is too late to answer.
    fn respond(&mut self, thread_id: &str, answer: Answer) -> Result<bool> {
        let messages = self.messages(thread_id)?;
        let last = messages.iter().rfind(|it| !it.outgoing);
        // Another letter may have come after the invitation, or one that calls it off.
        let asked = messages.iter().rfind(|it| !it.outgoing && it.meeting.is_some());
        let (asked, meeting) = asked
            .and_then(|asked| Some((asked, asked.meeting.as_ref()?)))
            .ok_or_else(|| Error::NotFound(thread_id.to_owned()))?;
        if !self.asks(meeting)? {
            return Ok(false);
        }
        let mut write = self.answer(asked, answer)?;
        if let Some(Words { subject, body }) = self.phrases().and_then(|mut phrases| phrases.answers.remove(&answer)) {
            let Account { name, .. } = self.account(&write.account_id)?;
            write.subject = subject.replacen("%{title}", &meeting.title, 1);
            write.body = spaced(&body.replacen("%{name}", if name.is_empty() { &write.from } else { &name }, 1));
        }
        let mut draft: Draft = self.order(&Actor::User, Command::Write { over: None, write, reason: None })?;
        // It waits for a moment to be taken back, and the second time it leaves at once: nobody sees that here.
        for _ in 0..2 {
            draft = self.order(&Actor::User, Command::Send { draft: draft.version, at: None, reason: None })?;
        }
        Ok(last.is_some_and(|last| last.id == asked.id))
    }

    /// What the system is to say from now on, the soonest first, in place of what
    /// it was to say before.
    pub fn plan_reminders(&self, phrases: &Phrases) -> Result<Vec<Notice>> {
        let known = self.reminders();
        let mut reminders = vec![];
        for thread in self.threads(&Filter { view: View::Later, limit: REMINDERS, ..Filter::default() })? {
            let Some(at) = thread.later_until else { continue };
            // Somebody may have answered by then, and nobody here would know.
            let text = phrases.due.clone();
            let notice = self.news(phrases, &thread, Some(at), &|_| String::new())?;
            let said = known.iter().any(|it| it.said && it.notice.id == thread.id && it.notice.at == at);
            reminders.push(Reminder { notice: Notice { text, ..notice }, said });
        }
        self.keep_reminders(&reminders)?;
        Ok(reminders.into_iter().filter(|it| !it.said).map(|it| it.notice).collect())
    }

    /// What of that has come due since this was asked last, and still waits for
    /// the user: this store may have heard meanwhile that it is dealt with.
    pub fn due_reminders(&self) -> Result<Vec<Notice>> {
        let mut reminders = self.reminders();
        let mut due = vec![];
        for reminder in reminders.iter_mut().filter(|it| !it.said && it.notice.at <= now()) {
            reminder.said = true;
            if self.still_waits(&reminder.notice.id)? {
                due.push(reminder.notice.clone());
            }
        }
        self.keep_reminders(&reminders)?;
        Ok(due)
    }

    /// Whether the system has said already that a conversation is back, now that
    /// this store hears of it. That counts once.
    pub fn was_reminded(&self, thread_id: &str) -> Result<bool> {
        let (said, others): (Vec<_>, _) =
            self.reminders().into_iter().partition(|it| it.said && it.notice.id == thread_id);
        self.keep_reminders(&others)?;
        Ok(!said.is_empty())
    }

    fn reminders(&self) -> Vec<Reminder> {
        let kept = std::fs::read(self.dir().join("reminders.json")).ok();
        kept.and_then(|kept| serde_json::from_slice(&kept).ok()).unwrap_or_default()
    }

    fn keep_reminders(&self, reminders: &[Reminder]) -> Result<()> {
        Ok(std::fs::write(self.dir().join("reminders.json"), serde_json::to_vec(reminders)?)?)
    }

    /// The number for the icon of the app: how much is not read yet in the
    /// accounts that the user is told of.
    pub fn unread(&self) -> Result<u32> {
        let told = self.accounts()?.into_iter().filter(|account| account.notify != Notify::Nothing);
        told.map(|account| Ok(self.counts(Some(&account.id))?.unread)).sum()
    }
}

fn is_draft(id: &str) -> bool {
    id.starts_with("drf_")
}

/// Whether it waits for the user since it did not leave, or may not have.
fn is_stuck(draft: &Draft) -> bool {
    matches!(draft.state, DraftState::Failed | DraftState::Unsure)
}

/// Since when a conversation is back that the user had put off, if they have not
/// dealt with it since. This store may not have brought it back yet.
fn back_since(thread: &Thread) -> Option<i64> {
    thread.woken_at.or(thread.later_until.filter(|at| *at <= now()))
}

fn came(thread: &Thread) -> i64 {
    back_since(thread).unwrap_or(thread.date)
}

impl Phrases {
    fn button(&self, way: Way) -> Option<Button> {
        let (id, label) = (way.to_string(), self.buttons.get(&way)?.clone());
        Some(Button { id, label, front: way == Way::Reply, sends: way.answer().is_some() })
    }

    /// What there is to say of the newest letter in a conversation, or of one
    /// that is `back`.
    fn news(&self, thread: &Thread, messages: &[Message], back: Option<i64>, time: &impl Fn(Span) -> String) -> Notice {
        let name = thread.senders.iter().rfind(|name| !name.is_empty()).or(thread.recipients.first());
        let name = name.unwrap_or(&thread.address);
        let meeting = messages.last().filter(|last| !last.outgoing).and_then(|last| last.meeting.as_ref());
        let title = match meeting {
            _ if thread.place == Place::Screener => self.stranger.replacen("%{name}", name, 1),
            Some(meeting) => format!("{name} {}", self.deed(meeting, &messages[..messages.len() - 1])),
            None => name.clone(),
        };
        // The user wrote last, and to somebody who may answer.
        let awaits = thread.kind == Kind::Person && thread.senders.last().is_some_and(String::is_empty);
        let text = match meeting {
            _ if back.is_some() && awaits => self.unanswered.clone(),
            _ if back.is_some() => self.due.clone(),
            Some(meeting) => time(Span::of(meeting)),
            None => thread.snippet.clone(),
        };
        let subject = match &thread.code {
            Some(code) => self.code.replacen("%{code}", code, 1),
            None => self.called(&thread.subject),
        };
        let machine = !matches!(thread.kind, Kind::Person | Kind::Invitation);
        Notice {
            id: thread.id.clone(),
            title: spaced(&title),
            subject,
            text,
            sender: Some(Sender { address: thread.address.clone(), machine }),
            buttons: vec![],
            at: back.unwrap_or(thread.date),
            back: back.is_some(),
        }
    }

    /// What whoever sent a letter does about a meeting. `earlier` are the letters
    /// before it.
    fn deed(&self, meeting: &Meeting, earlier: &[Message]) -> &str {
        let same = |it: &Meeting| it.uid == meeting.uid && (it.one.is_none() || it.one == meeting.one);
        let mut asked = earlier.iter().filter_map(|message| message.meeting.as_ref());
        match (meeting.method, meeting.answer) {
            (Method::Cancel, _) => &self.cancels,
            (Method::Reply, Some(Answer::Declined)) => &self.declined,
            (Method::Reply, Some(Answer::Tentative)) => &self.tentative,
            (Method::Reply, _) => &self.accepted,
            (Method::Request, _) if asked.any(|it| it.method == Method::Request && same(it)) => &self.moves,
            (Method::Request, _) => &self.asks,
        }
    }

    fn unsent(&self, draft: &Draft) -> Notice {
        let people: Vec<_> = draft.to.iter().chain(&draft.cc).chain(&draft.bcc).collect();
        let first = people.first().map_or("", |it| if it.name.is_empty() { &it.address } else { &it.name });
        let name = if people.len() > 1 { format!("{first} +{}", people.len() - 1) } else { first.to_owned() };
        let phrase = if draft.state == DraftState::Unsure { &self.unsure } else { &self.not_sent };
        Notice {
            id: draft.id.clone(),
            title: spaced(&phrase.replacen("%{name}", &name, 1)),
            subject: self.called(&draft.subject),
            text: String::new(),
            sender: None,
            buttons: vec![],
            at: draft.updated_at,
            back: false,
        }
    }

    fn called(&self, subject: &str) -> String {
        if subject.is_empty() { self.untitled.clone() } else { subject.to_owned() }
    }
}

/// A sentence with a name in it: Chinese puts a space next to Latin words, but
/// none between its own.
fn spaced(text: &str) -> String {
    let is_han = |c: char| matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}');
    let parts: Vec<&str> = text.split(' ').collect();
    let mut spaced = parts[0].to_owned();
    for part in &parts[1..] {
        if !(spaced.ends_with(is_han) && part.starts_with(is_han)) {
            spaced.push(' ');
        }
        spaced.push_str(part);
    }
    spaced
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Held, Problem, ProblemKind, Role, mime, sample,
        store::{Actor, Change, Command, Letter, Outcome},
    };

    /// The sample mailbox in Chinese, with what the app leaves there.
    fn sample() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        sample::fill(&mut store, true, None).unwrap();
        assert_eq!(store.phrases(), None);
        let phrases = Phrases {
            locale: "zh-u-hc-h23".into(),
            mail: "新邮件".into(),
            stranger: "%{name}，第一次来信".into(),
            code: "验证码 %{code}".into(),
            due: "到时间了".into(),
            unanswered: "还没人回".into(),
            untitled: "无主题".into(),
            asks: "邀请你".into(),
            moves: "更新了邀请".into(),
            cancels: "取消了会议".into(),
            accepted: "会参加".into(),
            tentative: "可能参加".into(),
            declined: "不参加".into(),
            not_sent: "给 %{name} 的信没发出去".into(),
            unsure: "给 %{name} 的信可能没发出去".into(),
            undone: "没有办成".into(),
            buttons: BTreeMap::from([(Way::Accepted, "参加".into()), (Way::Reply, "回复".into())]),
            answers: BTreeMap::from([(
                Answer::Accepted,
                Words { subject: "参加：%{title}".into(), body: "%{name} 会参加。".into() },
            )]),
        };
        store.leave_phrases(&phrases).unwrap();
        (dir, store)
    }

    fn threads(store: &Store, view: View) -> Vec<Thread> {
        store.threads(&Filter { view, limit: 100, ..Filter::default() }).unwrap()
    }

    fn tell(store: &Store, events: &[Event]) -> Vec<Notice> {
        let phrases = store.phrases().unwrap();
        store.notices(events, &phrases, |span| format!("{} h", (span.to - span.from) / 3_600_000)).unwrap()
    }

    #[test]
    fn a_phone_says_who_it_is_from_and_what_matters_most_first() {
        let (_dir, store) = sample();
        let all = [View::Inbox, View::Screener].map(|view| threads(&store, view)).concat();
        let arrived = |it: &Thread| Event::Arrived { thread_id: it.id.clone(), message_id: String::new() };
        let notices = tell(&store, &all.iter().map(arrived).collect::<Vec<_>>());
        let first = notices.iter().map(|it| (&*it.title, &*it.subject)).take(5).collect::<Vec<_>>();
        assert_eq!(
            first,
            [
                ("小蜂快递", "验证码 482913"),
                ("Tom Whitfield", "Come to Beijing"),
                ("林梅邀请你", "带着纸样去码头"),
                ("林梅", "博物馆的指示牌，选 A 还是 B？"),
                ("Yuki Tanaka，第一次来信", "Are you the Li Hua?"),
            ]
        );
        assert_eq!(notices[2].text, "1 h");
        assert!(notices[3].text.starts_with("两个方案都按比例画好了"));
        assert!(notices.iter().any(|it| it.title == "Leslie Grant 邀请你"));
        // What was read already on another device is no news.
        assert_eq!(notices.len(), all.iter().filter(|it| it.unread).count());
    }

    #[test]
    fn how_a_letter_can_be_dealt_with_goes_by_what_it_wants() {
        let (_dir, mut store) = sample();
        let all = [View::Inbox, View::Screener].map(|view| threads(&store, view)).concat();
        let one = |subject: &str| all.iter().find(|it| it.subject == subject).unwrap().id.clone();
        let ways = |store: &Store, subject| store.ways(&one(subject)).unwrap();
        assert_eq!(ways(&store, "你的登录验证码"), [Way::Copy]);
        assert_eq!(ways(&store, "Are you the Li Hua?"), [Way::Welcome, Way::Block]);
        assert_eq!(ways(&store, "Come to Beijing"), [Way::Reply, Way::Done]);
        assert_eq!(ways(&store, "12 月账单出来了"), [Way::Done]);

        let invitation = "带着纸样去码头";
        assert_eq!(ways(&store, invitation), [Way::Accepted, Way::Tentative, Way::Declined]);
        let arrived = Event::Arrived { thread_id: one(invitation), message_id: String::new() };
        let accept = Button { id: "accepted".into(), label: "参加".into(), front: false, sends: true };
        assert_eq!(tell(&store, &[arrived])[0].buttons, [accept], "as far as the app said what they are called");

        for (subject, way, place) in [
            (invitation, Way::Accepted, Place::Inbox),
            ("Come to Beijing", Way::Done, Place::Done),
            ("Are you the Li Hua?", Way::Welcome, Place::Inbox),
            ("李华老师，耽误您一分钟", Way::Block, Place::Spam),
        ] {
            store.deal(&one(subject), way).unwrap();
            assert_eq!(store.thread(&one(subject)).unwrap().place, place);
        }
        assert_eq!(ways(&store, invitation), [Way::Reply, Way::Done]);
        let draft = store.drafts().unwrap().into_iter().find(|it| it.answer.is_some()).unwrap();
        assert_eq!((&*draft.subject, &*draft.body), ("参加：带着纸样去码头", "李华会参加。"));
        assert!(
            draft.state == DraftState::Queued && draft.send_at.unwrap() <= now(),
            "nobody is there to take it back"
        );
    }

    #[test]
    fn what_came_after_an_invitation_is_still_to_be_read() {
        let (_dir, mut store) = sample();
        let invitation = threads(&store, View::Inbox).into_iter().find(|it| it.subject == "带着纸样去码头").unwrap();
        let sql = "SELECT rfc_id FROM messages WHERE thread_id = ?";
        let about: String = store.db.query_row(sql, [&invitation.id], |r| r.get(0)).unwrap();
        let mail = format!(
            "From: mei@pens.example\r\nTo: lihua@letters.example\r\nMessage-ID: <coat@pens.example>\r\n\
             In-Reply-To: <{about}>\r\n\r\nIt is cold there, so wear a coat."
        );
        let mail = mime::read(mail.as_bytes(), now(), Held::Whole).unwrap();
        let later = store.arrive(&invitation.account_id, &Letter::new(Role::Inbox, &mail)).unwrap();
        assert_eq!(later.thread_id, invitation.id);
        store.deal(&invitation.id, Way::Accepted).unwrap();
        assert!(store.drafts().unwrap().iter().any(|it| it.thread_id.as_ref() == Some(&invitation.id)));
        assert!(store.thread(&invitation.id).unwrap().unread);
    }

    #[test]
    fn nobody_answers_when_it_is_too_late() {
        let (_dir, mut store) = sample();
        let invitation = threads(&store, View::Inbox).into_iter().find(|it| it.subject == "带着纸样去码头").unwrap();
        let sql = "UPDATE messages SET meeting = json_set(meeting, '$.start', 0, '$.end', 1) WHERE thread_id = ?";
        store.db.execute(sql, [&invitation.id]).unwrap();
        store.deal(&invitation.id, Way::Accepted).unwrap();
        assert!(!store.drafts().unwrap().iter().any(|it| it.thread_id.as_ref() == Some(&invitation.id)));
        assert!(store.thread(&invitation.id).unwrap().unread);
    }

    #[test]
    fn what_is_back_is_told_until_somebody_has_dealt_with_it() {
        let (_dir, mut store) = sample();
        let read = threads(&store, View::Inbox).into_iter().find(|it| !it.unread).unwrap();
        let mail =
            "From: lihua@letters.example\r\nTo: mei@pens.example\r\nMessage-ID: <tea@letters.example>\r\n\r\nTea?";
        let mail = mime::read(mail.as_bytes(), now(), Held::Whole).unwrap();
        let written = store.arrive(&read.account_id, &Letter::new(Role::Sent, &mail)).unwrap();
        let ids = [read.id, written.thread_id];
        let act = |store: &mut Store, change| {
            let threads = ids.iter().map(|id| (&**id).into()).collect();
            store.order::<Outcome>(&Actor::User, Command::Act { change, threads, reason: None }).unwrap();
        };
        let at = now() + 60_000;
        act(&mut store, Change::Later { until: Some(at) });
        let due = store.wake(at).unwrap();
        assert_eq!(due.len(), 2);
        let due = due.into_iter().map(|thread_id| Event::Due { thread_id }).collect::<Vec<_>>();
        let notices = tell(&store, &due);
        let said = ids.each_ref().map(|id| &*notices.iter().find(|it| it.id == *id).unwrap().text);
        assert_eq!(said, ["到时间了", "还没人回"]);
        assert!(notices.iter().all(|it| it.back && it.at == at));
        act(&mut store, Change::Done);
        assert!(tell(&store, &due).is_empty() && !store.still_waits(&ids[0]).unwrap());
    }

    #[test]
    fn the_system_says_at_its_time_what_nobody_says_again() {
        let (_dir, mut store) = sample();
        let phrases = store.phrases().unwrap();
        let [tea, answer]: [Thread; 2] =
            threads(&store, View::Inbox).drain(..2).collect::<Vec<_>>().try_into().unwrap();
        let act = |store: &mut Store, id: &str, change| {
            let command = Command::Act { change, threads: vec![id.into()], reason: None };
            store.order::<Outcome>(&Actor::User, command).unwrap();
        };
        let come_due = |store: &Store, id: &str| {
            let sql = "UPDATE threads SET later_until = ?2 WHERE id = ?1";
            store.db.execute(sql, (id, now() - 1000)).unwrap();
        };
        let ids = |notices: Vec<Notice>| notices.into_iter().map(|it| it.id).collect::<Vec<_>>();
        let sample = store.plan_reminders(&phrases).unwrap();
        act(&mut store, &tea.id, Change::Later { until: Some(now() + 60_000) });
        act(&mut store, &answer.id, Change::Later { until: None });
        let planned = store.plan_reminders(&phrases).unwrap();
        assert_eq!((&*planned[0].id, &*planned[0].text, planned.len()), (&*tea.id, "到时间了", sample.len() + 1));
        assert!(store.due_reminders().unwrap().is_empty() && !store.still_waits(&tea.id).unwrap());

        come_due(&store, &tea.id);
        assert_eq!(ids(store.plan_reminders(&phrases).unwrap())[0], tea.id);
        assert_eq!(ids(store.due_reminders().unwrap()), [&*tea.id]);
        // From here on it was said, whether this store has heard that it is so or not.
        assert!(store.due_reminders().unwrap().is_empty() && store.still_waits(&tea.id).unwrap());
        assert_eq!(store.plan_reminders(&phrases).unwrap().len(), sample.len());
        let due = store.wake(now()).unwrap().into_iter().map(|thread_id| Event::Due { thread_id }).collect::<Vec<_>>();
        assert_eq!((due.len(), tell(&store, &due).len()), (1, 0));
        assert_eq!(ids(tell(&store, &due)), [&*tea.id], "and the next time it is news again");

        // What another device has dealt with meanwhile is not said, though it was to be.
        act(&mut store, &answer.id, Change::Later { until: Some(now() + 60_000) });
        come_due(&store, &answer.id);
        assert_eq!(ids(store.plan_reminders(&phrases).unwrap())[0], answer.id);
        act(&mut store, &answer.id, Change::Done);
        assert!(store.due_reminders().unwrap().is_empty());
    }

    #[test]
    fn a_phone_may_be_told_of_a_letter_before_it_has_it() {
        let (_dir, store) = sample();
        let Thread { id, date, .. } = threads(&store, View::Inbox).remove(0);
        assert_eq!(store.came(&id).unwrap(), date);
        assert!(store.knows(&id).unwrap() && !store.knows("thr_new").unwrap());
    }

    #[test]
    fn a_letter_that_did_not_leave_says_to_whom() {
        let (_dir, store) = sample();
        let Draft { id, .. } = store.drafts().unwrap().remove(0);
        let to = r#"{"to":[{"name":"林梅","address":"mei@pens.example"},{"name":"","address":"tom@pens.example"}]}"#;
        let sql = "UPDATE drafts SET state = 'failed', recipients = json_patch(recipients, ?2) WHERE id = ?1";
        store.db.execute(sql, [&id, to]).unwrap();
        let error = Problem { kind: ProblemKind::Other, host: None, said: None, text: String::new() };
        let events = [Event::NotSent { draft_id: id.clone(), error }];
        assert_eq!(tell(&store, &events)[0].title, "给林梅 +1 的信没发出去");
        // A call for it may come to a phone long after the user has dealt with it.
        store.db.execute("UPDATE drafts SET state = 'sent' WHERE id = ?", [&id]).unwrap();
        assert!(tell(&store, &events).is_empty());
        let late = store.notice(&id, &store.phrases().unwrap(), |_| String::new());
        assert!(matches!(late, Err(Error::NotFound(_))));
    }
}
