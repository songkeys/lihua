//! An IMAP server that behaves like Gmail's, Yahoo's or QQ Mail's, as far as
//! Lihua talks to it. No server that runs on this machine does what they do.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

/// Whatever is in Gmail and neither in Trash nor in Spam.
pub const ALL_MAIL: &str = "[Gmail]/All Mail";
pub const TRASH: &str = "[Gmail]/Trash";
pub const SPAM: &str = "[Gmail]/Spam";
pub const DRAFTS: &str = "[Gmail]/Drafts";
/// What QQ Mail keeps the user's own mailboxes in.
const OWN: &str = "&UXZO1mWHTvZZOQ-";
/// For how many messages Yahoo answers at once. Really it is a thousand.
const LIMIT: usize = 4;

#[derive(Clone, Copy, PartialEq)]
pub enum Service {
    Gmail,
    Yahoo,
    QqMail,
}

#[derive(Clone)]
pub struct Imap {
    pub at: SocketAddr,
    state: Arc<Mutex<State>>,
}

type Work = Box<dyn FnOnce() + Send>;

struct State {
    service: Service,
    mailboxes: Vec<Mailbox>,
    mails: Vec<Mail>,
    /// Goes up with every change.
    mod_seq: u32,
    /// Comes to the inbox when the mailboxes are listed the next time.
    late: Option<String>,
    /// Hands over no message at all, and takes none.
    down: bool,
    /// Yahoo hides the older messages of a mailbox beyond its limit, and QQ
    /// Mail the mailboxes of the user's own.
    hides: bool,
    said: Vec<String>,
    /// What happens before the answer to the next command that begins like this.
    meanwhile: Option<(&'static str, Work)>,
}

struct Mailbox {
    name: String,
    attributes: &'static str,
    /// The uids, and which mail each stands for.
    holds: Vec<(u32, usize)>,
    /// The next uid.
    next: u32,
}

struct Mail {
    raw: String,
    flags: Vec<String>,
    mod_seq: u32,
    shown: Shown,
}

#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Whole,
    /// Counted, and not listed yet.
    NotYet,
    /// Neither counted nor listed.
    LeftOut,
    /// Listed, but it cannot be read.
    Broken,
    /// The same, but for its header.
    Cut,
}

impl Imap {
    pub fn new(service: Service) -> Imap {
        let names: &[(&str, &str)] = match service {
            Service::Gmail => &[
                ("INBOX", ""),
                ("[Gmail]", "\\Noselect"),
                (ALL_MAIL, "\\All"),
                (DRAFTS, "\\Drafts"),
                ("[Gmail]/Important", "\\Important"),
                ("[Gmail]/Sent Mail", "\\Sent"),
                (SPAM, "\\Junk"),
                ("[Gmail]/Starred", "\\Flagged"),
                (TRASH, "\\Trash"),
            ],
            Service::Yahoo => {
                &[("INBOX", ""), ("Archive", "\\Archive"), ("Sent", "\\Sent"), ("Trash", "\\Trash"), ("Bulk", "\\Junk")]
            }
            Service::QqMail => &[
                ("INBOX", ""),
                ("Sent Messages", ""),
                ("Drafts", ""),
                ("Deleted Messages", ""),
                ("Junk", ""),
                (OWN, "\\NoSelect"),
            ],
        };
        let mailbox = |(name, attributes): &(&str, &'static str)| Mailbox {
            name: (*name).to_owned(),
            attributes,
            holds: vec![],
            next: 1,
        };
        let mailboxes = names.iter().map(mailbox).collect();
        let hides = service == Service::Yahoo;
        let state = State {
            service,
            mailboxes,
            mails: vec![],
            mod_seq: 1,
            late: None,
            down: false,
            hides,
            said: vec![],
            meanwhile: None,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let imap = Imap { at: listener.local_addr().unwrap(), state: Arc::new(Mutex::new(state)) };
        let state = imap.state.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = state.clone();
                let stream = BufReader::new(stream);
                let hides = state.lock().unwrap().hides;
                let connection = Connection { stream, state, open: None, told: 0, shows_from: HashMap::new(), hides };
                thread::spawn(move || connection.serve());
            }
        });
        imap
    }

    fn with<T>(&self, work: impl FnOnce(&mut State) -> T) -> T {
        work(&mut self.state.lock().unwrap())
    }

    /// Makes a folder of the user's, by its name on the wire.
    pub fn make(&self, name: &str) {
        self.with(|state| state.make(name));
    }

    /// Puts a message into mailboxes. On Gmail it is in All Mail as well, unless
    /// it is thrown away.
    pub fn put(&self, mailboxes: &[&str], raw: &str) {
        self.with(|state| state.put(mailboxes, raw, Shown::Whole));
    }

    /// Counts a message in a mailbox that it does not list yet.
    pub fn put_hidden(&self, mailbox: &str, raw: &str) {
        self.with(|state| state.put(&[mailbox], raw, Shown::NotYet));
    }

    /// Leaves everything out of its lists for a while.
    pub fn hide(&self) {
        self.with(|state| state.mails.iter_mut().for_each(|mail| mail.shown = Shown::NotYet));
    }

    /// Acts as if letters about these were not there.
    pub fn leave_out(&self, subjects: &[&str]) {
        self.with(|state| {
            let is_one = |mail: &&mut Mail| subjects.contains(&field(&mail.raw, "Subject"));
            state.mails.iter_mut().filter(is_one).for_each(|mail| mail.shown = Shown::LeftOut);
        });
    }

    /// Lists a message in a mailbox that nobody can read.
    pub fn put_broken(&self, mailbox: &str, raw: &str) {
        self.with(|state| state.put(&[mailbox], raw, Shown::Broken));
    }

    /// Has no more than the header of a message in the inbox.
    pub fn put_cut(&self, raw: &str) {
        self.with(|state| state.put(&["INBOX"], raw, Shown::Cut));
    }

    /// Makes whole whatever is hidden or broken.
    pub fn mend(&self) {
        self.with(|state| state.mails.iter_mut().for_each(|mail| mail.shown = Shown::Whole));
    }

    /// Whether the service hides what it may hide. QQ Mail goes by how it was
    /// when a connection began.
    pub fn hides_some(&self, hides: bool) {
        self.with(|state| state.hides = hides);
    }

    pub fn is_down(&self, down: bool) {
        self.with(|state| state.down = down);
    }

    /// Has a letter come between a look at the inbox and one at the others.
    pub fn deliver_after_the_inbox(&self, raw: &str) {
        self.with(|state| state.late = Some(raw.to_owned()));
    }

    /// Has something happen once the next command that begins like this has come, before its answer.
    pub fn meanwhile(&self, like: &'static str, work: impl FnOnce() + Send + 'static) {
        self.with(|state| state.meanwhile = Some((like, Box::new(work))));
    }

    /// Refuses the next command that begins like this.
    pub fn refuse(&self, like: &'static str) {
        let (now, then) = (self.clone(), self.clone());
        self.meanwhile(like, move || {
            now.is_down(true);
            now.meanwhile("", move || then.is_down(false));
        });
    }

    /// Leaves a gap in the uids of a mailbox.
    pub fn skip_uid(&self, mailbox: &str) {
        self.with(|state| state.mailbox(mailbox).next += 1);
    }

    /// Gives the letter about this a flag, or takes it away, as another client does.
    pub fn mark(&self, subject: &str, flag: &str, on: bool) {
        self.with(|state| {
            let mail = state.mails.iter().position(|mail| field(&mail.raw, "Subject") == subject).unwrap();
            state.mark(mail, flag, on);
        });
    }

    /// The flags of the letter about this.
    pub fn flags(&self, subject: &str) -> Vec<String> {
        self.with(|state| {
            let mut mails = state.mails.iter();
            mails.find(|mail| field(&mail.raw, "Subject") == subject).unwrap().flags.clone()
        })
    }

    /// The subjects of the messages in a mailbox, if there is one.
    pub fn subjects(&self, mailbox: &str) -> Vec<String> {
        self.with(|state| {
            let holds = state.mailboxes.iter().filter(|m| m.name == mailbox).flat_map(|m| &m.holds);
            holds.map(|(_, mail)| field(&state.mails[*mail].raw, "Subject").to_owned()).collect()
        })
    }

    /// The commands that begin like this.
    pub fn commands(&self, like: &str) -> Vec<String> {
        self.with(|state| state.said.iter().filter(|said| said.starts_with(like)).cloned().collect())
    }
}

fn field<'a>(raw: &'a str, name: &str) -> &'a str {
    raw.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": ")).unwrap_or_default()
}

impl State {
    fn make(&mut self, name: &str) {
        self.mailboxes.push(Mailbox { name: name.to_owned(), attributes: "", holds: vec![], next: 1 });
    }

    fn has(&self, name: &str) -> bool {
        self.mailboxes.iter().any(|m| m.name == name)
    }

    fn mailbox(&mut self, name: &str) -> &mut Mailbox {
        self.mailboxes.iter_mut().find(|m| m.name == name).unwrap_or_else(|| panic!("no mailbox {name}"))
    }

    fn put(&mut self, mailboxes: &[&str], raw: &str, shown: Shown) {
        self.mod_seq += 1;
        self.mails.push(Mail { raw: raw.to_owned(), flags: vec![], mod_seq: self.mod_seq, shown });
        let mail = self.mails.len() - 1;
        for name in mailboxes {
            self.add(name, mail);
        }
        if self.service == Service::Gmail && !mailboxes.iter().any(|name| [SPAM, TRASH].contains(name)) {
            self.add(ALL_MAIL, mail);
        }
    }

    /// Puts a mail into a mailbox, unless it is there. Returns its uid.
    fn add(&mut self, name: &str, mail: usize) -> u32 {
        let mailbox = self.mailbox(name);
        if let Some((uid, _)) = mailbox.holds.iter().find(|(_, held)| *held == mail) {
            return *uid;
        }
        mailbox.holds.push((mailbox.next, mail));
        mailbox.next += 1;
        mailbox.next - 1
    }

    fn mark(&mut self, mail: usize, flag: &str, on: bool) {
        self.mod_seq += 1;
        let mail = &mut self.mails[mail];
        mail.mod_seq = self.mod_seq;
        mail.flags.retain(|had| had != flag);
        mail.flags.extend(on.then(|| flag.to_owned()));
    }

    fn labels(&self, mail: usize) -> String {
        let holds =
            |name: &str| self.mailboxes.iter().any(|m| m.name == name && m.holds.iter().any(|(_, held)| *held == mail));
        let known = [("INBOX", r#""\\Inbox""#), ("[Gmail]/Sent Mail", r#""\\Sent""#), (DRAFTS, r#""\\Draft""#)];
        known.iter().filter(|(name, _)| holds(name)).map(|(_, label)| *label).collect::<Vec<_>>().join(" ")
    }
}

struct Connection {
    stream: BufReader<TcpStream>,
    state: Arc<Mutex<State>>,
    open: Option<String>,
    /// How many messages it was told are in there.
    told: usize,
    /// The first uid Yahoo shows in each mailbox.
    shows_from: HashMap<String, u32>,
    /// Whether QQ Mail hides the user's own mailboxes from it.
    hides: bool,
}

impl Connection {
    fn say(&mut self, line: &str) -> Option<()> {
        self.stream.get_mut().write_all(format!("{line}\r\n").as_bytes()).ok()
    }

    fn line(&mut self) -> Option<String> {
        let mut line = String::new();
        (self.stream.read_line(&mut line).ok()? > 0).then(|| line.trim_end().to_owned())
    }

    /// What there is in the mailbox that is open. What Yahoo has hidden of it
    /// stays hidden until the next connection.
    fn holds(&mut self, state: &mut State) -> Option<Vec<(u32, usize)>> {
        let open = self.open.clone()?;
        let mut holds = state.mailbox(&open).holds.clone();
        holds.retain(|(_, mail)| state.mails[*mail].shown != Shown::LeftOut);
        if state.service == Service::Yahoo && state.hides {
            let from = self.shows_from.entry(open).or_default();
            if let Some((uid, _)) = holds.iter().rev().nth(LIMIT - 1) {
                *from = (*from).max(*uid);
            }
            holds.retain(|(uid, _)| uid >= from);
        }
        Some(holds)
    }

    fn serve(mut self) -> Option<()> {
        let service = self.state.lock().unwrap().service;
        self.say(match service {
            Service::Gmail => "* OK Gimap ready",
            Service::Yahoo => "* OK Welcome! IMAP Server up and ready to accept your request",
            Service::QqMail => "* OK [CAPABILITY IMAP4 IMAP4rev1 ID AUTH=PLAIN AUTH=LOGIN] QQMail XMIMAP4Server ready",
        })?;
        loop {
            let mut line = self.line()?;
            // The words one searches for come as literals.
            while line.contains(" SEARCH ")
                && let Some(length) = line.strip_suffix('}').and_then(|line| line.rsplit_once('{')?.1.parse().ok())
            {
                self.say("+ go ahead")?;
                let mut words = vec![0; length];
                self.stream.read_exact(&mut words).ok()?;
                line.push_str(&String::from_utf8(words).unwrap());
                line.push_str(&self.line()?);
            }
            let (tag, command) = line.split_once(' ')?;
            let meanwhile = {
                let mut state = self.state.lock().unwrap();
                state.said.push(command.to_owned());
                state.meanwhile.take_if(|(like, _)| command.starts_with(*like))
            };
            if let Some((_, work)) = meanwhile {
                work();
            }
            let end = self.answer(command)?;
            self.say(&format!("{tag} {end}"))?;
        }
    }

    /// Does what the command says and returns the last line of the answer.
    fn answer(&mut self, command: &str) -> Option<String> {
        let state = self.state.clone();
        let service = state.lock().unwrap().service;
        let (verb, rest) = command.split_once(' ').unwrap_or((command, ""));
        let quoted: Vec<&str> = command.split('"').skip(1).step_by(2).collect();
        let mut end = "OK fine".to_owned();
        match verb {
            "CAPABILITY" => self.say(match service {
                Service::Gmail => {
                    "* CAPABILITY IMAP4rev1 IDLE NAMESPACE ID X-GM-EXT-1 UIDPLUS MOVE CONDSTORE LIST-EXTENDED LIST-STATUS SPECIAL-USE"
                }
                Service::Yahoo => {
                    "* CAPABILITY IMAP4rev1 ID MOVE XYMHIGHESTMODSEQ UIDPLUS IDLE LIST-EXTENDED SPECIAL-USE MESSAGELIMIT=4"
                }
                Service::QqMail => "* CAPABILITY IMAP4rev1 XLIST MOVE IDLE NAMESPACE CHILDREN ID UIDPLUS ",
            })?,
            "LIST" => {
                // Whoever asks Gmail for anything more hears what each is for only by asking for that too.
                let what_for = !command.contains("RETURN") || command.contains("SPECIAL-USE");
                let listed = |m: &Mailbox| {
                    let attributes = if what_for || m.attributes == "\\Noselect" { m.attributes } else { "" };
                    format!("* LIST ({attributes}) \"/\" \"{}\"", m.name)
                };
                let shows = |m: &&Mailbox| !(self.hides && m.name.starts_with(OWN));
                let mut state = state.lock().unwrap();
                if let Some(late) = state.late.take() {
                    state.put(&["INBOX"], &late, Shown::Whole);
                }
                let mut lines: Vec<_> = state.mailboxes.iter().filter(shows).map(listed).collect();
                if command.contains("STATUS") {
                    let status = |Mailbox { name, holds, next, .. }: &Mailbox| {
                        let is_there = |(_, mail): &&(u32, usize)| state.mails[*mail].shown != Shown::LeftOut;
                        let (count, mod_seq) = (holds.iter().filter(is_there).count(), state.mod_seq);
                        format!("* STATUS \"{name}\" (MESSAGES {count} UIDNEXT {next} UIDVALIDITY 1 HIGHESTMODSEQ {mod_seq})")
                    };
                    lines.extend(state.mailboxes.iter().filter(|m| m.attributes != "\\Noselect").map(status));
                }
                lines.iter().try_for_each(|line| self.say(line))?;
            }
            "CREATE" => {
                let is_own = service == Service::QqMail && !quoted[0].starts_with(OWN);
                let name = if is_own { format!("{OWN}/{}", quoted[0]) } else { quoted[0].to_owned() };
                let mut state = state.lock().unwrap();
                if state.has(&name) {
                    return Some("NO there is one".into());
                }
                state.make(&name);
            }
            "RENAME" => {
                let mut state = state.lock().unwrap();
                if state.has(quoted[1]) {
                    return Some("NO there is one".into());
                }
                state.mailbox(quoted[0]).name = quoted[1].to_owned();
            }
            // Whatever is in no other mailbox goes with it.
            "DELETE" => state.lock().unwrap().mailboxes.retain(|m| m.name != quoted[0]),
            "SELECT" if quoted[0].starts_with("Shared/") => end = "NO Permission denied".into(),
            "SELECT" | "EXAMINE" => {
                let mut state = state.lock().unwrap();
                self.open = Some(quoted[0].to_owned());
                self.told = state.mailbox(quoted[0]).holds.len();
                let exists = self.holds(&mut state)?.len();
                let (mod_seq, next) = (state.mod_seq, state.mailbox(quoted[0]).next);
                self.say(&format!("* {exists} EXISTS"))?;
                self.say(&format!("* OK [UIDVALIDITY 1] fine\r\n* OK [UIDNEXT {next}] fine"))?;
                if service != Service::QqMail {
                    self.say(&format!("* OK [HIGHESTMODSEQ {mod_seq}]"))?;
                }
            }
            "IDLE" => self.idle()?,
            "UID" if rest.starts_with("SEARCH ") => {
                let mut state = state.lock().unwrap();
                let holds = self.holds(&mut state)?;
                let set = rest.split_once("UID ")?.1.split(' ').next()?;
                let mut found = state.named(&holds, set, true);
                match service {
                    Service::Gmail => {
                        let query = rest.split_once('}')?.1;
                        found.retain(|(_, _, mail)| finds(&state.mails[*mail].raw.to_lowercase(), &mut &*query));
                    }
                    // Tencent does not look at the words, and does not say so. That
                    // Yahoo is no better is made up: some other service may be like it.
                    Service::QqMail | Service::Yahoo => {}
                }
                let uids: String = found.iter().map(|(_, uid, _)| format!(" {uid}")).collect();
                self.say(&format!("* SEARCH{uids}"))?;
            }
            "APPEND" => {
                let length: usize = rest.rsplit_once('{')?.1.trim_end_matches('}').parse().ok()?;
                self.say("+ go ahead")?;
                let mut raw = vec![0; length + 2];
                self.stream.read_exact(&mut raw).ok()?;
                let mut state = state.lock().unwrap();
                if state.down {
                    return Some("NO not now".into());
                }
                let raw = String::from_utf8(raw).unwrap();
                // Reports differ on when Gmail takes a message for one that it has.
                let id = field(&raw, "Message-ID");
                let had = state.mails.iter().position(|mail| field(&mail.raw, "Message-ID") == id);
                if let Some(mail) = had.filter(|_| service == Service::Gmail) {
                    return Some(format!("OK [APPENDUID 1 {}] fine", state.add(quoted[0], mail)));
                }
                state.put(&[quoted[0]], &raw, Shown::Whole);
                let flags = rest.split_once('(')?.1.split_once(')')?.0;
                state.mails.last_mut()?.flags = flags.split(' ').map(str::to_owned).collect();
                // Not every service says which uid it has got.
                if service != Service::QqMail {
                    end = format!("OK [APPENDUID 1 {}] fine", state.mailbox(quoted[0]).next - 1);
                }
            }
            "UID" | "FETCH" => {
                let by_uid = verb == "UID";
                let (what, rest) = if by_uid { rest.split_once(' ')? } else { (verb, rest) };
                let set = rest.split(' ').next()?;
                let mut state = state.lock().unwrap();
                let holds = self.holds(&mut state)?;
                let mut named = state.named(&holds, set, by_uid);
                if state.down && ["STORE", "EXPUNGE", "COPY", "MOVE"].contains(&what) {
                    return Some("NO not now".into());
                }
                match what {
                    "FETCH" => {
                        // Lihua asks for a hundred texts at most, well below the real limit.
                        if service == Service::Yahoo && named.len() > LIMIT && !command.contains("BODY") {
                            named.drain(..named.len() - LIMIT);
                            end = format!("OK [MESSAGELIMIT {LIMIT} {}] these are the newest", named[0].1);
                        }
                        let since = command.split_once("CHANGEDSINCE ").map(|(_, n)| n.trim_end_matches(')').parse());
                        let mut said = String::new();
                        for (number, uid, at) in named {
                            let mail = &state.mails[at];
                            if since.as_ref().is_some_and(|since| mail.mod_seq <= *since.as_ref().unwrap()) {
                                continue;
                            }
                            let lacks = match mail.shown {
                                Shown::Broken => command.contains("BODY"),
                                Shown::Cut => command.contains("BODY.PEEK[]"),
                                _ => command.contains("BODY") && state.down,
                            };
                            if lacks {
                                end = "NO Some messages could not be FETCHed (Failure)".into();
                                continue;
                            }
                            said.push_str(&format!("* {number} FETCH (UID {uid}"));
                            if command.contains("X-GM-LABELS") {
                                said.push_str(&format!(" X-GM-LABELS ({})", state.labels(at)));
                            }
                            said.push_str(&format!("{})\r\n", fetched(command, mail)));
                        }
                        self.stream.get_mut().write_all(said.as_bytes()).ok()?;
                    }
                    "STORE" => {
                        let flag = command.rsplit_once('(')?.1.trim_end_matches(')');
                        for (_, _, mail) in named {
                            state.mark(mail, flag, command.contains("+FLAGS"));
                        }
                    }
                    "EXPUNGE" => {
                        let open = self.open.clone()?;
                        named.retain(|(_, _, mail)| state.mails[*mail].flags.iter().any(|flag| flag == "\\Deleted"));
                        state.mod_seq += 1;
                        for (_, _, mail) in named {
                            // Gmail throws a draft away, and deletes for good only what is in Trash.
                            let thrown = service == Service::Gmail && open == DRAFTS;
                            for from in state.mailboxes.iter_mut().filter(|m| thrown || m.name == open) {
                                from.holds.retain(|(_, held)| *held != mail);
                            }
                            if thrown {
                                state.add(TRASH, mail);
                            }
                        }
                    }
                    "COPY" | "MOVE" => {
                        let (mut old, mut new) = (vec![], vec![]);
                        let (open, to) = (self.open.clone()?, quoted[0]);
                        if what == "MOVE" && open == DRAFTS {
                            return Some("NO [ALERT] Cannot MOVE messages out of the Drafts folder (Failure)".into());
                        }
                        // On Gmail nothing else holds what is in one of these.
                        let thrown = [SPAM, TRASH].contains(&to);
                        state.mod_seq += 1;
                        for (_, uid, mail) in named {
                            let leaves = |m: &&mut Mailbox| thrown || what == "MOVE" && m.name == open;
                            for from in state.mailboxes.iter_mut().filter(leaves) {
                                from.holds.retain(|(_, held)| *held != mail);
                            }
                            state.mails[mail].mod_seq = state.mod_seq;
                            old.push(uid.to_string());
                            new.push(state.add(to, mail).to_string());
                            if service == Service::Gmail && !thrown {
                                state.add(ALL_MAIL, mail);
                            }
                        }
                        end = format!("OK [COPYUID 1 {} {}] fine", old.join(","), new.join(","));
                    }
                    _ => end = "BAD what?".into(),
                }
            }
            "LOGIN" | "ID" | "SUBSCRIBE" | "UNSUBSCRIBE" => {}
            "LOGOUT" => self.say("* BYE")?,
            _ => end = "BAD what?".into(),
        }
        Some(end)
    }

    /// Says how many messages there are whenever that changes, until DONE. It
    /// may have since the mailbox was opened.
    fn idle(&mut self) -> Option<()> {
        self.say("+ idling")?;
        let open = self.open.clone()?;
        self.stream.get_mut().set_read_timeout(Some(Duration::from_millis(20))).ok()?;
        let mut line = String::new();
        loop {
            match self.stream.read_line(&mut line) {
                Ok(0) => return None,
                Ok(_) => break,
                Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return None,
            }
            let now = self.state.lock().unwrap().mailbox(&open).holds.len();
            if now != self.told {
                self.say(&format!("* {now} EXISTS"))?;
                self.told = now;
            }
        }
        self.stream.get_mut().set_read_timeout(None).ok()
    }
}

impl State {
    /// The messages a set names: number, uid, and which mail it is.
    fn named(&self, holds: &[(u32, usize)], set: &str, by_uid: bool) -> Vec<(u32, u32, usize)> {
        // QQ Mail reads no further than the first comma, and says nothing.
        let set = if self.service == Service::QqMail { set.split(',').next().unwrap() } else { set };
        let last = holds.last().map_or(0, |(uid, _)| if by_uid { *uid } else { holds.len() as u32 });
        let number = |text: &str| if text == "*" { last } else { text.parse().unwrap() };
        let ranges: Vec<_> = set
            .split(',')
            .map(|range| {
                let (from, to) = range.split_once(':').unwrap_or((range, range));
                (number(from).min(number(to)), number(from).max(number(to)))
            })
            .collect();
        let numbered = holds.iter().zip(1..).map(|((uid, mail), number)| (number, *uid, *mail));
        let is_named = |(number, uid, _): &(u32, u32, usize)| {
            let it = if by_uid { *uid } else { *number };
            ranges.iter().any(|(from, to)| (*from..=*to).contains(&it))
        };
        numbered.filter(is_named).filter(|(_, _, mail)| self.mails[*mail].shown != Shown::NotYet).collect()
    }
}

/// Whether Gmail's own search finds a letter: `{"ink" ("see you" "tea")}` is the
/// first or both of the others. Takes what it has read from the query.
fn finds(raw: &str, query: &mut &str) -> bool {
    *query = query.trim_start();
    let (sign, rest) = query.split_at(1);
    *query = rest;
    match sign {
        "\"" => {
            let (words, rest) = rest.split_once('"').unwrap();
            *query = rest;
            raw.contains(&words.to_lowercase())
        }
        "(" | "{" => {
            let mut found = vec![];
            while !query.starts_with([')', '}']) {
                found.push(finds(raw, query));
            }
            *query = &query[1..];
            if sign == "(" { !found.contains(&false) } else { found.contains(&true) }
        }
        _ => panic!("what is {sign}{rest}?"),
    }
}

/// What a FETCH asks about a message. It came to the server when it was written.
fn fetched(command: &str, mail: &Mail) -> String {
    let mut said = String::new();
    if command.contains("FLAGS") {
        said.push_str(&format!(" FLAGS ({})", mail.flags.join(" ")));
    }
    if command.contains("INTERNALDATE") {
        let written = jiff::fmt::rfc2822::parse(field(&mail.raw, "Date")).unwrap();
        said.push_str(&format!(" INTERNALDATE \"{}\"", written.strftime("%d-%b-%Y %H:%M:%S %z")));
    }
    if command.contains("RFC822.SIZE") {
        said.push_str(&format!(" RFC822.SIZE {}", mail.raw.len()));
    }
    if let Some((_, fields)) = command.split_once("HEADER.FIELDS (") {
        let fields = fields.split_once(')').unwrap().0;
        let is_asked = |line: &&str| fields.split(' ').any(|f| line.to_uppercase().starts_with(&format!("{f}:")));
        let header = mail.raw.split_once("\r\n\r\n").unwrap().0;
        let header: String = header.split("\r\n").filter(is_asked).map(|line| format!("{line}\r\n")).collect();
        said.push_str(&format!(" BODY[HEADER.FIELDS ({fields})] {{{}}}\r\n{header}\r\n", header.len() + 2));
    } else if let Some((_, part)) = command.split_once("BODY.PEEK[]") {
        // A part is `<start.length>`.
        let part = part.strip_prefix('<').and_then(|part| part.split_once('>')?.0.split_once('.'));
        let (start, length) =
            part.map_or((0, usize::MAX), |(at, length)| (at.parse().unwrap(), length.parse().unwrap()));
        let text: String = mail.raw.chars().skip(start).take(length).collect();
        let at = part.map(|(at, _)| format!("<{at}>")).unwrap_or_default();
        said.push_str(&format!(" BODY[]{at} {{{}}}\r\n{text}", text.len()));
    }
    said
}
