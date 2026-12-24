//! Reads a message as it comes from the server.

use mail_parser::{AddressList, HeaderName, Message as Parsed, MessageParser, MessagePart, PartKind};
use sanitize_filename::Options;

use crate::{Attachment, Held, Kind, Person, Unsubscribe, body::Document, classify, ids};

/// The header fields that tell a message from all others.
pub const IDENTITY: &str = "MESSAGE-ID X-OQ-MSGID FROM SENDER DATE";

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
    pub code: Option<String>,
    pub snippet: String,
    /// What the author wrote, then what they quoted.
    pub text: String,
    pub history: String,
    pub html: Option<String>,
    pub unsubscribe: Option<Unsubscribe>,
    pub files: Vec<File>,
    /// Only the beginning of the message was downloaded.
    pub partial: bool,
}

#[derive(Clone, Debug)]
pub struct File {
    pub name: String,
    pub mime: String,
    pub content_id: Option<String>,
    pub inline: bool,
    pub data: Vec<u8>,
}

/// Reads `raw`, which the server got at `received`. `None` when it is no
/// message at all.
pub fn read(raw: &[u8], received: i64, partial: bool) -> Option<Incoming> {
    let message = MessageParser::default().parse(raw)?;
    let from = author(&message);
    let subject = message.subject().map(one_line).unwrap_or_default();
    let written = written(&message);
    // A date in the future would hold a message at the top of the list.
    let date = if written > 0 { written.min(received) } else { received };

    let (html, document) = body(&message);
    let document = document.fold(&subject);
    let text = document.text();
    let files = files(&message, html.as_deref());
    let (kind, code) = classify::sort(&message, &from, &subject, &text);

    // An id the sender left out is made up from the message itself, so the
    // same message always gets the same one.
    let rfc_id = message
        .message_id()
        .map(str::to_owned)
        .unwrap_or_else(|| ids::derived("none", &[&from.address, &written.to_string(), &subject, &text]));
    let mut references: Vec<String> = vec![];
    for list in [message.references(), message.in_reply_to()].into_iter().flatten() {
        for id in list.iter().filter(|id| *id != rfc_id) {
            if !references.iter().any(|known| known == id) {
                references.push(id.to_owned());
            }
        }
    }

    let history = document.history_text();
    let snippet = document.without_title(&subject).snippet();

    Some(Incoming {
        rfc_id,
        sent_as: sent_as(&message),
        references,
        to: people(message.to()),
        cc: people(message.cc()),
        bcc: people(message.bcc()),
        reply_to: people(message.reply_to()),
        from,
        subject,
        date,
        written,
        kind,
        code,
        snippet,
        history,
        text,
        html,
        unsubscribe: unsubscribe(&message),
        files,
        partial,
    })
}

impl Incoming {
    /// Its id in the store of an account.
    pub fn id(&self, account_id: &str) -> String {
        id(account_id, self.sent_as.as_ref().unwrap_or(&self.rfc_id), &self.from, self.written)
    }

    pub(crate) fn held(&self) -> Held {
        if self.partial { Held::Beginning } else { Held::Whole }
    }
}

/// The id [`Incoming::id`] gives a message, and its Message-ID, from its header
/// alone. `None` when it has no Message-ID: its id is then made from everything
/// in it.
pub(crate) fn identify(account_id: &str, header: &[u8]) -> Option<(String, String)> {
    let message = MessageParser::default().parse_headers(header)?;
    let rfc_id = message.message_id()?.to_owned();
    let sent_as = sent_as(&message);
    let id = id(account_id, sent_as.as_ref().unwrap_or(&rfc_id), &author(&message), written(&message));
    Some((id, rfc_id))
}

/// Tencent (QQ Mail) gives what it sends a Message-ID of its own, also in the
/// sender's copy, and keeps the first one here.
fn sent_as(message: &Parsed) -> Option<String> {
    let id = message.headers().value("X-OQ-MSGID")?.as_text()?;
    Some(id.trim().trim_matches(['<', '>']).to_owned())
}

/// Some senders give everything they send one Message-ID, so that alone does
/// not tell messages apart. When the server got it does not count: that
/// differs between copies of one message.
fn id(account_id: &str, rfc_id: &str, from: &Person, written: i64) -> String {
    ids::derived("msg", &[account_id, rfc_id, &from.address, &written.to_string()])
}

fn author(message: &Parsed) -> Person {
    people(message.from().or_else(|| message.sender())).into_iter().next().unwrap_or_default()
}

fn written(message: &Parsed) -> i64 {
    message.date().map_or(0, |d| d.to_timestamp() * 1000).max(0)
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
    parts
        .into_iter()
        .enumerate()
        .map(|(i, part)| {
            let content_id = part.content_id().map(str::to_owned);
            // Shown in the text when the text shows it, whatever it claims.
            let inline = content_id.as_deref().is_some_and(|id| html.is_some_and(|h| h.contains(&format!("cid:{id}"))));
            let (name, mime) = named(&part, i);
            let data = match part.nested() {
                Some(_) => part.raw_body().to_vec(),
                None => part.decoded().into_owned(),
            };
            File { name, mime, content_id, inline, data }
        })
        .collect()
}

fn named(part: &MessagePart, index: usize) -> (String, String) {
    let mime = match part.content_type() {
        Some(t) => format!("{}/{}", t.ctype(), t.subtype().unwrap_or("octet-stream")).to_lowercase(),
        None => "application/octet-stream".to_owned(),
    };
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
        format!("attachment-{}.{extension}", index + 1)
    });
    (name, mime)
}

/// A file name as it can be on any machine: one path component, and never a
/// hidden one.
pub(crate) fn file_name(name: &str) -> String {
    let name = shortened(one_line(name).trim_start_matches('.'));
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
            let address = mailbox.address()?.trim().to_lowercase();
            let name = mailbox.name().map(one_line).unwrap_or_default();
            // A name that only repeats the address says nothing.
            let name = name.trim_matches(['"', '\'']).trim();
            Some(Person::new(if name.eq_ignore_ascii_case(&address) { "" } else { name }, address))
        })
        .collect()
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

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl File {
    pub(crate) fn describe(&self, message_id: &str, index: usize, path: Option<String>) -> Attachment {
        Attachment {
            id: ids::derived("att", &[message_id, &index.to_string()]),
            message_id: message_id.to_owned(),
            name: self.name.clone(),
            mime: self.mime.clone(),
            size: self.data.len() as u64,
            inline: self.inline,
            content_id: self.content_id.clone(),
            path,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECEIVED: i64 = 1_800_000_000_000;

    fn read(raw: &str) -> Incoming {
        super::read(raw.replace('\n', "\r\n").as_bytes(), RECEIVED, false).unwrap()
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
    fn a_date_in_the_future_is_when_it_came() {
        assert_eq!(read("From: a@b.example\nDate: Thu, 24 Dec 2099 10:00:00 +0000\n\nhi").date, RECEIVED);
    }

    #[test]
    fn the_header_tells_which_message_it_is() {
        let header = |id: &str, date: &str| {
            format!("From: Bank <notice@bank.example>\nDate: {date}\nMessage-ID: <{id}>\n\n").replace('\n', "\r\n")
        };
        let (monday, tuesday) = ("Mon, 21 Dec 2026 10:00:00 +0800", "Tue, 22 Dec 2026 10:00:00 +0800");
        let mail = read(&format!("Subject: Your statement\n{}Hello\n", header("1@bank.example", monday)));
        let id = |header: &str| identify("acc", header.as_bytes()).map(|(id, _)| id);
        assert_eq!(id(&header("1@bank.example", monday)), Some(mail.id("acc")));
        assert_ne!(id(&header("1@bank.example", tuesday)), Some(mail.id("acc")));
        assert_eq!(id("From: a@b.example\r\n\r\n"), None);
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
