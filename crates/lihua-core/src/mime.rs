//! Reads a message as it comes from the server.

use std::{cmp::Reverse, collections::BTreeSet};

use mail_parser::{AddressList, HeaderName, Message as Parsed, MessageParser, MessagePart, PartKind};
use sanitize_filename::Options;

use crate::{
    Attachment, Held, Kind, Meeting, Method, Person, Unsubscribe,
    body::Document,
    classify::{self, Sorted},
    ids, meeting,
};

/// The header fields that [`read`] goes by. A message is listed with these
/// alone, and is the same one once all of it is here.
pub const HEADER: &str = "FROM SENDER TO CC BCC REPLY-TO SUBJECT DATE MESSAGE-ID X-OQ-MSGID IN-REPLY-TO REFERENCES \
    LIST-UNSUBSCRIBE LIST-UNSUBSCRIBE-POST LIST-ID LIST-POST PRECEDENCE AUTO-SUBMITTED RETURN-PATH X-SES-OUTGOING \
    X-SG-EID X-MAILGUN-SID X-MSFBL X-PM-MESSAGE-ID X-MC-USER CONTENT-TYPE";

/// A message on its way into the store.
#[derive(Clone, Debug)]
pub struct Incoming {
    /// Its Message-ID, by which answers mention it.
    pub rfc_id: String,
    /// The one it was sent with, where a server has put its own in the place.
    pub sent_as: Option<String>,
    /// The ids it answers, oldest first.
    pub references: Vec<String>,
    pub from: Person,
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    pub bcc: Vec<Person>,
    pub reply_to: Vec<Person>,
    pub subject: String,
    pub date: i64,
    /// What its own `Date` says, 0 without one.
    pub written: i64,
    pub kind: Kind,
    /// Whether nothing in it says that a machine sent it, though it looks so.
    pub guessed: bool,
    pub code: Option<String>,
    pub snippet: String,
    /// What the author wrote, then what they quoted.
    pub text: String,
    pub history: String,
    pub html: Option<String>,
    pub unsubscribe: Option<Unsubscribe>,
    pub files: Vec<File>,
    /// What it asks the user to, calls off or answers.
    pub meeting: Option<Meeting>,
    /// How much of the message this was read from. `Nothing` is its header.
    pub held: Held,
}

#[derive(Clone, Debug)]
pub struct File {
    pub name: String,
    pub mime: String,
    pub content_id: Option<String>,
    pub inline: bool,
    pub data: Vec<u8>,
    /// Whether that is all of it.
    pub whole: bool,
}

/// Reads `raw`, which is so much of a message that the server got at
/// `received`. `None` when it is no message at all.
pub fn read(raw: &[u8], received: i64, held: Held) -> Option<Incoming> {
    let message = MessageParser::default().parse(raw)?;
    let from = author(&message);
    let subject = message.subject().map(one_line).unwrap_or_default();
    let written = written(&message);
    // A date in the future would hold a message at the top of the list.
    let date = if written > 0 { written.min(received) } else { received };

    let (html, document) = body(&message);
    let document = document.fold(&subject);
    let text = document.text();
    let mut files = files(&message, html.as_deref());
    if held != Held::Whole
        && let Some(last) = files.last_mut()
    {
        // The end of a cut message is missing, and so is the end of its last file.
        last.whole = false;
    }
    let meeting = about(&mut files, date);
    let Sorted { kind, code, guessed } = match meeting.as_ref().map(|meeting| meeting.method) {
        // Whoever or whatever sent it makes no difference then.
        Some(Method::Request | Method::Cancel) => Sorted { kind: Kind::Invitation, code: None, guessed: false },
        Some(Method::Reply) => Sorted { kind: Kind::Notice, code: None, guessed: false },
        None => classify::sort(&message, &from, &subject, &text),
    };

    let [to, cc, bcc] = [message.to(), message.cc(), message.bcc()].map(people);
    // An id the sender left out is made up from the header, so the same message
    // always gets the same one.
    let rfc_id = message.message_id().map(str::to_owned).unwrap_or_else(|| {
        let when = if written > 0 { written } else { received }.to_string();
        let to = to.iter().chain(&cc).map(|person| &*person.address);
        ids::derived("none", &[&*from.address, &when, &subject].into_iter().chain(to).collect::<Vec<_>>())
    });
    let mut references: Vec<String> = vec![];
    let answers = [message.references(), message.in_reply_to()].into_iter().flatten().flat_map(|list| list.iter());
    let returned = if kind == Kind::Returned { brought_back(raw) } else { vec![] };
    for id in answers.chain(returned.iter().map(|id| &**id)).filter(|id| *id != rfc_id) {
        if !references.iter().any(|known| known == id) {
            references.push(id.to_owned());
        }
    }

    let history = document.history_text();
    let snippet = document.without_title(&subject).snippet(&to);

    Some(Incoming {
        rfc_id,
        sent_as: sent_as(&message),
        references,
        to,
        cc,
        bcc,
        reply_to: people(message.reply_to()),
        from,
        subject,
        date,
        written,
        kind,
        guessed,
        code,
        snippet,
        history,
        text,
        html,
        unsubscribe: unsubscribe(&message),
        files,
        meeting,
        held,
    })
}

/// Takes the largest files out of a letter that Lihua has written, until no more
/// than so many bytes are left of it. Gives what is left, and the files.
pub fn lighten(raw: &[u8], most: usize) -> (Vec<u8>, Vec<File>) {
    let message = MessageParser::default().parse(raw);
    let mut parts: Vec<_> = message.iter().flat_map(|message| message.attachments()).collect();
    parts.sort_by_key(|part| Reverse(part.offset_end() - part.offset_header()));
    let (mut left, mut files, mut cuts) = (raw.len(), vec![], vec![]);
    for (i, part) in parts.iter().enumerate() {
        if left <= most {
            break;
        }
        // It goes with the line that parts it from what comes before.
        let header = part.offset_header() as usize;
        let start = raw[..header].windows(4).rposition(|bytes| bytes == b"\r\n--").unwrap_or(header);
        cuts.push(start..part.offset_end() as usize);
        left -= part.offset_end() as usize - start;
        let content_id = part.content_id().map(str::to_owned);
        let (name, mime) = named(part, i);
        let inline = content_id.is_some();
        files.push(File { name, mime, content_id, inline, data: part.decoded().into_owned(), whole: true });
    }
    let mut raw = raw.to_vec();
    cuts.sort_by_key(|cut| Reverse(cut.start));
    cuts.into_iter().for_each(|cut| drop(raw.drain(cut)));
    (raw, files)
}

impl Incoming {
    /// This message, of which there was a header before. Some services write another
    /// date into the message itself, by which nobody would know it again.
    pub fn as_listed(self, header: Incoming) -> Incoming {
        let Incoming { rfc_id, sent_as, from, date, written, .. } = header;
        Incoming { rfc_id, sent_as, from, date, written, ..self }
    }

    /// Its id in the store of an account.
    ///
    /// Some senders give everything they send one Message-ID, so that alone does
    /// not tell messages apart. When the server got it does not count: that
    /// differs between copies of one message. Nor does the date of what Lihua
    /// sent, for Microsoft writes another one into what it delivers.
    pub fn id(&self, account_id: &str) -> String {
        let rfc_id = self.sent_as.as_ref().unwrap_or(&self.rfc_id);
        let written = if rfc_id.starts_with("lihua_") { 0 } else { self.written };
        ids::derived("msg", &[account_id, rfc_id, &self.from.address, &written.to_string()])
    }
}

/// Tencent (QQ Mail) gives what it sends a Message-ID of its own, also in the
/// sender's copy, and keeps the first one here.
fn sent_as(message: &Parsed) -> Option<String> {
    let id = message.headers().value("X-OQ-MSGID")?.as_text()?;
    Some(id.trim().trim_matches(['<', '>']).to_owned())
}

fn author(message: &Parsed) -> Person {
    people(message.from().or_else(|| message.sender())).into_iter().next().unwrap_or_default()
}

fn written(message: &Parsed) -> i64 {
    message.date().map_or(0, |d| d.to_timestamp() * 1000).max(0)
}

/// The ids of the letters that a message brings back. Few post offices answer by
/// id. Most add the letter or its header, and some write that into their words.
fn brought_back(raw: &[u8]) -> Vec<String> {
    let raw = String::from_utf8_lossy(raw);
    let mut lines = raw.lines();
    let mut ids = vec![];
    while let Some(line) = lines.next() {
        if let Some((name, id)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("message-id")
        {
            // A long one is on the next line.
            let id = if id.trim().is_empty() { lines.next().unwrap_or_default() } else { id };
            ids.push(id.trim().trim_matches(['<', '>']).to_owned());
        }
    }
    ids
}

/// The body as the sender's HTML, if they wrote any, and as a document.
fn body(message: &Parsed) -> (Option<String>, Document) {
    let parts: Vec<_> = message.html_body().collect();
    let html = parts.iter().any(|part| matches!(part.kind(), PartKind::Html)).then(|| {
        // Some clients cut one body into several parts around its pictures.
        let texts = parts.iter().filter_map(|part| match part.kind() {
            PartKind::Html => part.text().map(|t| t.into_owned()),
            PartKind::Text => part.text().map(|t| mail_parser::text_to_html(&t)),
            _ => None,
        });
        texts.collect::<String>()
    });
    let page = html.as_deref().map(Document::from_html).filter(|page| !page.is_empty());
    let document = page.unwrap_or_else(|| {
        let parts = message.text_body().filter(|part| matches!(part.kind(), PartKind::Text));
        Document::from_text(&parts.filter_map(|part| part.text()).collect::<Vec<_>>().join("\n"))
    });
    (html, document)
}

fn files(message: &Parsed, html: Option<&str>) -> Vec<File> {
    // A picture between two texts counts as body, not as an attachment.
    let media = message.html_body().filter(|part| matches!(part.kind(), PartKind::Binary | PartKind::InlineBinary));
    let mut parts: Vec<_> = message.attachments().chain(media).collect();
    parts.sort_by_key(|part| part.offset_header());
    parts.dedup_by_key(|part| part.offset_header());
    // Looked up, not searched for: a letter can have thousands of files.
    let shown: BTreeSet<_> = html.unwrap_or_default().split("cid:").skip(1).collect();
    parts
        .into_iter()
        .filter(|part| !is_for_programs(part))
        .enumerate()
        .map(|(i, part)| {
            let content_id = part.content_id().map(str::to_owned);
            // Shown in the text when the text shows it, whatever it claims.
            let inline =
                content_id.as_deref().is_some_and(|id| shown.range(id..).next().is_some_and(|it| it.starts_with(id)));
            let (name, mime) = named(&part, i);
            let data = match part.nested() {
                Some(_) => part.raw_body().to_vec(),
                None => part.decoded().into_owned(),
            };
            File { name, mime, content_id, inline, data, whole: true }
        })
        .collect()
}

/// Whether a part is there for programs only: the text once more in a form of
/// its own, a signature, or what a report says of a letter.
fn is_for_programs(part: &MessagePart) -> bool {
    let within = |kind| part.parent().is_some_and(|parent| parent.is_content_type("multipart", kind));
    let mime = mime(part);
    // What a script puts in the wrong place has a name. And a calendar says what a letter asks the user to.
    within("alternative") && part.is_text() && part.attachment_name().is_none() && mime != "text/calendar"
        || within("signed") && mime.ends_with("-signature")
        || within("report") && mime.starts_with("message/") && !part.is_message()
}

/// The meeting that a letter is about, by its calendar file. That is often in
/// it twice, for programs and for people. One is enough, and what it says is
/// shown, so it is not listed under the letter.
fn about(files: &mut Vec<File>, date: i64) -> Option<Meeting> {
    let read = |(i, file): (usize, &File)| {
        let is_calendar = matches!(&*file.mime, "text/calendar" | "application/ics");
        let text = (is_calendar && file.whole).then(|| String::from_utf8_lossy(&file.data));
        Some((i, meeting::read(&text?, date)?))
    };
    let mut found: Vec<_> = files.iter().enumerate().filter_map(read).collect();
    let (last, meeting) = found.pop()?;
    files[last].inline = true;
    for (i, other) in found.iter().rev() {
        if other.uid == meeting.uid {
            files.remove(*i);
        }
    }
    Some(meeting)
}

fn mime(part: &MessagePart) -> String {
    match part.content_type() {
        Some(t) => format!("{}/{}", t.ctype(), t.subtype().unwrap_or("octet-stream")).to_lowercase(),
        None => "application/octet-stream".to_owned(),
    }
}

fn named(part: &MessagePart, index: usize) -> (String, String) {
    let mime = mime(part);
    let name = part.attachment_name().map(file_name);
    let name = name.filter(|name| !name.is_empty()).unwrap_or_else(|| {
        let extension = match &*mime {
            "message/rfc822" => "eml",
            "text/calendar" => "ics",
            "text/plain" => "txt",
            "image/jpeg" => "jpg",
            "image/svg+xml" => "svg",
            other => other.rsplit(['/', '.', '-']).next().unwrap_or("bin"),
        };
        // It may say `image/*`.
        file_name(&format!("attachment-{}.{extension}", index + 1))
    });
    (name, mime)
}

/// A file name as it can be on any machine: one path component, and never a
/// hidden one. It leaves its own names as they are, for a device takes no others.
pub(crate) fn file_name(name: &str) -> String {
    let name = shortened(one_line(name).trim_start_matches(['.', ' ']));
    sanitize_filename::sanitize_with_options(name, Options { windows: true, truncate: false, replacement: "-" })
}

/// Disks take names of up to 255 bytes, which is 85 Chinese characters. The
/// extension stays: it says what opens the file.
fn shortened(name: &str) -> String {
    const LONGEST: usize = 200;
    if name.len() <= LONGEST {
        return name.to_owned();
    }
    let dot = name.rfind('.').filter(|dot| name.len() - dot <= 16).unwrap_or(name.len());
    let (stem, extension) = name.split_at(dot);
    format!("{}{extension}", &stem[..stem.floor_char_boundary(LONGEST - extension.len())])
}

fn people(list: Option<AddressList>) -> Vec<Person> {
    let Some(list) = list else { return vec![] };
    list.mailboxes()
        .filter_map(|mailbox| {
            // `@example.com` stands for everybody there, and no letter can be from that.
            let address = mailbox.address()?.trim().trim_start_matches('@').to_lowercase();
            let name = mailbox.name().map(|name| name_of(name, &address)).unwrap_or_default();
            Some(Person::new(name, address))
        })
        .collect()
}

/// A name without the address, which Outlook writes behind it. One with somebody
/// else's address in it passes for them, and is none.
pub(crate) fn name_of(name: &str, address: &str) -> String {
    let mut name = one_line(name);
    if let Some(at) = name.to_ascii_lowercase().find(address) {
        name.replace_range(at..at + address.len(), "");
        name = ["()", "<>", "[]", "（）"].iter().fold(name, |name, empty| name.replace(empty, ""));
    }
    let claims = |word: &str| word.split_once('@').is_some_and(|(_, domain)| domain.contains('.'));
    if name.split_whitespace().any(claims) { String::new() } else { name.trim_matches(['"', '\'', ' ']).to_owned() }
}

fn unsubscribe(message: &Parsed) -> Option<Unsubscribe> {
    let list = message.list_unsubscribe()?;
    let ways: Vec<&str> = list.mailboxes().filter_map(|m| m.address()).collect();
    let find = |scheme: &str| ways.iter().find(|w| w.to_lowercase().starts_with(scheme)).map(|w| (*w).to_owned());
    let (url, mailto) = (find("https:").or_else(|| find("http:")), find("mailto:"));
    let one_click = url.as_deref().is_some_and(|u| u.starts_with("https:"))
        && message.headers().contains(HeaderName::from("List-Unsubscribe-Post"));
    (url.is_some() || mailto.is_some()).then_some(Unsubscribe { url, mailto, one_click })
}

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl File {
    pub(crate) fn describe(&self, message_id: &str, index: usize, path: Option<String>) -> Attachment {
        Attachment {
            id: ids::derived("att", &[message_id, &index.to_string()]),
            message_id: message_id.to_owned(),
            name: self.name.clone(),
            mime: self.mime.clone(),
            size: self.whole.then_some(self.data.len() as u64),
            inline: self.inline,
            content_id: self.content_id.clone(),
            path,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const RECEIVED: i64 = 1_800_000_000_000;

    fn read(raw: &str) -> Incoming {
        super::read(raw.replace('\n', "\r\n").as_bytes(), RECEIVED, Held::Whole).unwrap()
    }

    #[test]
    fn reads_who_wrote_what_to_whom() {
        let mail = read(
            "From: =?utf-8?B?5p6X5qKF?= <Mei@Letters.example>\nTo: \"li@hua.example\" <li@hua.example>, Tom <tom@pens.example>\n\
             Subject: Re: =?utf-8?Q?Caf=C3=A9?=\n  on Friday\nDate: Thu, 24 Dec 2026 10:00:00 +0800\nMessage-ID: <2@letters.example>\n\
             References: <0@hua.example> <1@hua.example>\nIn-Reply-To: <1@hua.example>\n\nSee you there.\n",
        );
        assert_eq!(mail.from, Person::new("林梅", "mei@letters.example"));
        assert_eq!(mail.to, [Person::new("", "li@hua.example"), Person::new("Tom", "tom@pens.example")]);
        assert_eq!(mail.subject, "Re: Café on Friday");
        assert_eq!(mail.date, 1_798_077_600_000);
        assert_eq!(mail.rfc_id, "2@letters.example");
        assert_eq!(mail.references, ["0@hua.example", "1@hua.example"]);
        assert_eq!((mail.kind, &*mail.text), (Kind::Person, "See you there."));
    }

    #[test]
    fn what_comes_back_names_the_letter() {
        let with = |from: &str, kind: &str, part: &str| {
            read(&format!("From: {from}\nContent-Type: {kind}; boundary=x\n\n--x\n\nSee below.\n--x\n{part}\n--x--\n"))
                .references
        };
        let report = "multipart/report; report-type=delivery-status";
        let letter = "Content-Type: message/rfc822\n\nMessage-Id:\n <a-long-one@hua.example>\nSubject: Lunch\n\nHi";
        let header = "Content-Type: text/rfc822-headers\n\nSubject: Lunch\nMessage-ID: <a-long-one@hua.example>";
        for part in [letter, header] {
            assert_eq!(with("Postmaster@163.example", report, part), ["a-long-one@hua.example"]);
        }
        let words =
            "From: MAILER-DAEMON@mx.example\n\nThis is a copy of your message:\n\nMessage-ID: <1@hua.example>\n";
        assert_eq!(read(words).references, ["1@hua.example"]);
        // Whoever passes a letter on has not answered it.
        assert!(with("mei@letters.example", "multipart/mixed", letter).is_empty());
    }

    #[test]
    fn a_name_cannot_pass_for_an_address() {
        let from = |name: &str| read(&format!("From: \"{name}\" <a@evil.example>\n\nhi")).from.name;
        assert_eq!([from("service@bank.example"), from("Bank (service@bank.example)")], ["", ""]);
        assert_eq!([from("Mei @ Harbour"), from("@mei")], ["Mei @ Harbour", "@mei"]);
        // Outlook writes everybody's own behind their name.
        assert_eq!([from("Mei Lin (A@evil.example)"), from("林梅(a@evil.example)")], ["Mei Lin", "林梅"]);
    }

    #[test]
    fn nobody_writes_as_everybody_at_a_domain() {
        for from in ["<@bank.example>", "@bank.example", "Bank <@bank.example>"] {
            assert_eq!(read(&format!("From: {from}\n\nhi")).from.address, "bank.example");
        }
    }

    #[test]
    fn a_date_in_the_future_is_when_it_came() {
        assert_eq!(read("From: a@b.example\nDate: Thu, 24 Dec 2099 10:00:00 +0000\n\nhi").date, RECEIVED);
    }

    #[test]
    fn a_message_is_the_same_by_its_header_alone() {
        let id = |header: &str| {
            let header = format!("From: Bank <notice@bank.example>\n{header}\n\n").replace('\n', "\r\n");
            let whole = super::read(format!("{header}Hello\r\n").as_bytes(), RECEIVED, Held::Whole).unwrap();
            let listed = super::read(header.as_bytes(), RECEIVED, Held::Nothing).unwrap();
            assert_eq!((listed.id("acc"), &*listed.text), (whole.id("acc"), ""));
            whole.id("acc")
        };
        let ids = [
            "Message-ID: <1@bank.example>\nDate: Mon, 21 Dec 2026 10:00:00 +0800",
            "Message-ID: <1@bank.example>\nDate: Tue, 22 Dec 2026 10:00:00 +0800",
            "Date: Tue, 22 Dec 2026 10:00:00 +0800",
            "To: li@hua.example",
            "To: mei@letters.example",
            "Subject: Your statement",
        ]
        .map(id);
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
    }

    #[test]
    fn pictures_in_the_text_are_not_attachments() {
        let mail = read(
            "From: a@b.example\nMIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=x\n\n\
             --x\nContent-Type: text/html; charset=utf-8\n\n<p>Look: <img src=\"cid:cat@b\"></p>\n\
             --x\nContent-Type: image/png; name=cat.png\nContent-ID: <cat@b>\nContent-Transfer-Encoding: base64\n\niVBORw0KGgo=\n\
             --x\nContent-Type: application/pdf\nContent-Disposition: attachment; filename=\"../../notes?.pdf\"\nContent-Transfer-Encoding: base64\n\nJVBERi0=\n--x--\n",
        );
        let files: Vec<_> = mail.files.iter().map(|f| (&*f.name, f.inline, f.data.len())).collect();
        assert_eq!(files, [("cat.png", true, 8), ("-..-notes-.pdf", false, 5)]);
    }

    #[test]
    fn what_is_there_for_programs_is_no_file() {
        let files = |kind: &str, parts: &[&str]| {
            let parts: String =
                parts.iter().map(|part| format!("--x\nContent-Type: {part}\n\nSubject: hi\n\nhi\n")).collect();
            let head = format!("From: a@b.example\nMIME-Version: 1.0\nContent-Type: multipart/{kind}; boundary=x\n\n");
            let mail = read(&format!("{head}{parts}--x--\n"));
            mail.files.into_iter().map(|file| file.name).collect::<Vec<_>>()
        };
        let none: [&str; 0] = [];
        assert_eq!(files("alternative", &["text/plain", "text/x-amp-html", "text/html"]), none);
        assert_eq!(files("signed", &["text/plain", "application/pgp-signature; name=signature.asc"]), none);
        // A letter that came back is one of them.
        let report = ["text/plain", "message/delivery-status", "message/rfc822"];
        assert_eq!(files("report", &report), ["attachment-1.eml"]);
        // Some scripts put everything in there.
        assert_eq!(files("alternative", &["text/html", "text/csv; name=sales.csv"]), ["sales.csv"]);
        assert_eq!(files("alternative", &["text/plain", "text/calendar"]), ["attachment-1.ics"]);
    }

    #[test]
    fn a_letter_gets_lighter_by_its_largest_files() {
        let (cat, plan) = ("iVBORw0KGgo=", "JVBERi0x".repeat(500));
        let raw = format!(
            "From: a@b.example\nMIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=x\n\n\
             --x\nContent-Type: multipart/related; boundary=y\n\n\
             --y\nContent-Type: text/html\n\n<p>Look: <img src=\"cid:cat@b\"></p>\n\
             --y\nContent-Type: image/png; name=cat.png\nContent-ID: <cat@b>\nContent-Transfer-Encoding: base64\n\n{cat}\n--y--\n\
             --x\nContent-Type: application/pdf; name=plan.pdf\nContent-Transfer-Encoding: base64\n\n{plan}\n\
             --x\nContent-Type: text/plain; name=note.txt\nContent-Disposition: attachment\n\nhi\n--x--\n"
        );
        let raw = raw.replace('\n', "\r\n");
        let whole = lighten(raw.as_bytes(), raw.len());
        assert_eq!((whole.0.len(), whole.1.len()), (raw.len(), 0));
        let names = |files: &[File]| files.iter().map(|file| file.name.clone()).collect::<Vec<_>>();
        let (rest, files) = lighten(raw.as_bytes(), 600);
        assert_eq!((names(&files), files[0].data.len()), (vec!["plan.pdf".to_owned()], 3000));
        let rest = super::read(&rest, RECEIVED, Held::Whole).unwrap();
        assert_eq!(
            (&*rest.text, names(&rest.files)),
            ("Look: [image]", vec!["cat.png".to_owned(), "note.txt".to_owned()])
        );
        // A picture in the text is one when it is put there on its own, too.
        let (rest, files) = lighten(raw.as_bytes(), 0);
        assert_eq!((files[1].content_id.as_deref(), files[1].inline), (Some("cat@b"), true));
        assert_eq!(names(&super::read(&rest, RECEIVED, Held::Whole).unwrap().files), Vec::<String>::new());
    }

    #[test]
    fn every_machine_takes_the_name_of_a_file() {
        for (head, name) in [
            ("Content-Type: image/*\nContent-Disposition: attachment", "attachment-1.-"),
            ("Content-Type: text/csv; name=\". sales.csv\"", "sales.csv"),
            ("Content-Type: text/csv; name=\"aux.csv\"", "-"),
        ] {
            let mail = read(&format!("From: a@b.example\nMIME-Version: 1.0\n{head}\n\nx"));
            assert_eq!(mail.files[0].name, name);
            assert_eq!(file_name(name), name);
        }
    }

    #[test]
    fn a_long_file_name_fits_on_the_disk() {
        let name = format!("{}.pdf", "梨花院落溶溶月".repeat(20));
        let mail = read(&format!(
            "From: a@b.example\nContent-Type: application/pdf\nContent-Disposition: attachment; filename=\"{name}\"\n\nx"
        ));
        let kept = &mail.files[0].name;
        assert!(kept.len() <= 200 && kept.starts_with("梨花院落") && kept.ends_with(".pdf"), "{kept}");
    }

    #[test]
    fn reads_how_to_unsubscribe() {
        let mail = read(
            "From: a@b.example\nList-Unsubscribe: <mailto:out@b.example>, <https://b.example/out?u=1>\n\
             List-Unsubscribe-Post: List-Unsubscribe=One-Click\n\nhi",
        );
        assert_eq!(
            mail.unsubscribe,
            Some(Unsubscribe {
                url: Some("https://b.example/out?u=1".into()),
                mailto: Some("mailto:out@b.example".into()),
                one_click: true
            })
        );
        assert_eq!(mail.kind, Kind::Newsletter);
    }
}
