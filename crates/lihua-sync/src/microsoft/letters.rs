//! Messages as Microsoft tells of them, and as the rest of Lihua reads them.

use jiff::{Timestamp, fmt::rfc2822::DateTimePrinter};
use lihua_core::{mime::HEADER, store};
use serde::Deserialize;
use serde_json::Value;

use crate::service::{Fetched, Flags};

/// What there is to know about a message before it is downloaded: its header or, if
/// Microsoft has none, what it is made up from. `0x1042` and `0x1039` are what it
/// answers, and `0x0E08` is its size.
pub const ABOUT: &str = "$select=receivedDateTime,isRead,isDraft,flag,parentFolderId,internetMessageHeaders,\
    internetMessageId,sentDateTime,from,sender,toRecipients,ccRecipients,replyTo,subject\
    &$expand=singleValueExtendedProperties(\
    $filter=id%20eq%20'String%200x1042'%20or%20id%20eq%20'String%200x1039'%20or%20id%20eq%20'Integer%200x0E08')";

/// What Microsoft says about a message, as far as it was asked. Of one that has only
/// been read since, it says no more than that.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Said {
    pub id: String,
    #[serde(rename = "@odata.etag")]
    pub etag: String,
    /// It is not in the folder any more.
    #[serde(rename = "@removed")]
    pub removed: Option<Value>,
    pub received_date_time: Option<String>,
    pub last_modified_date_time: Option<String>,
    is_read: Option<bool>,
    pub is_draft: bool,
    flag: Option<FollowUp>,
    pub parent_folder_id: String,
    internet_message_headers: Vec<Field>,
    internet_message_id: Option<String>,
    sent_date_time: Option<String>,
    from: Option<Recipient>,
    sender: Option<Recipient>,
    to_recipients: Vec<Recipient>,
    cc_recipients: Vec<Recipient>,
    reply_to: Vec<Recipient>,
    subject: Option<String>,
    single_value_extended_properties: Vec<Property>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FollowUp {
    flag_status: String,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Property {
    id: String,
    value: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recipient {
    email_address: Address,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Address {
    name: Option<String>,
    address: Option<String>,
}

/// When something was, in milliseconds.
pub fn millis(at: &str) -> i64 {
    at.parse().map_or(0, Timestamp::as_millisecond)
}

/// When this second is over. Microsoft goes by parts of a second, which it does not
/// tell, so only what is asked for up to then has all that came in this second.
pub fn end_of(second: i64) -> Timestamp {
    Timestamp::from_second(second + 1).unwrap_or(Timestamp::MAX)
}

impl Said {
    /// Its flags, where it is known which it had before.
    pub fn flags(&self, were: store::Flags) -> store::Flags {
        store::Flags {
            seen: self.is_read.unwrap_or(were.seen),
            flagged: self.flag.as_ref().map_or(were.flagged, |flag| flag.flag_status == "flagged"),
        }
    }

    /// The second in which it came.
    pub fn second(&self) -> Option<i64> {
        self.received_date_time.as_deref().map(|at| millis(at) / 1000)
    }

    /// When it came, if it is one that has.
    pub fn came(&self) -> Option<i64> {
        self.received_date_time.as_deref().filter(|_| !self.is_draft && self.removed.is_none()).map(millis)
    }

    /// What there is to know of it as a message in this folder.
    pub fn fetched(&self, uid: u32, folder: &str) -> Fetched {
        let kept = self.flags(store::Flags::default());
        Fetched {
            uid,
            flags: Flags { kept, deleted: self.parent_folder_id != folder, draft: self.is_draft },
            received: self.received_date_time.as_deref().map(millis),
            size: self.property("0xe08").and_then(|size| size.parse().ok()).unwrap_or_default(),
            text: Some(self.header().into_bytes()),
            ..Fetched::default()
        }
    }

    /// Microsoft writes the number in another way than it was asked for.
    fn property(&self, number: &str) -> Option<&str> {
        let found = self.single_value_extended_properties.iter().find(|property| property.id.ends_with(number));
        found.map(|property| &*property.value)
    }

    /// As much of its header as [`lihua_core::mime::read`] goes by. Microsoft has
    /// decoded it, and has none of what was written in Outlook.
    fn header(&self) -> String {
        let is_wanted =
            |field: &&Field| HEADER.split_whitespace().any(|wanted| wanted.eq_ignore_ascii_case(&field.name));
        let line = |name: &str, value: &str| {
            let value: String = value.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            format!("{name}: {value}\r\n")
        };
        let has = self.internet_message_headers.iter().filter(is_wanted).map(|field| line(&field.name, &field.value));
        let mut header: String = has.collect();
        if header.is_empty() {
            let author = self.from.as_ref().or(self.sender.as_ref()).map(Recipient::written);
            let all = |people: &[Recipient]| people.iter().map(Recipient::written).collect::<Vec<_>>().join(", ");
            let sent = self.sent_date_time.as_ref().and_then(|at| at.parse().ok());
            let sent = sent.and_then(|at| DateTimePrinter::new().timestamp_to_string(&at).ok());
            for (name, value) in [
                ("From", author.unwrap_or_default()),
                ("To", all(&self.to_recipients)),
                ("Cc", all(&self.cc_recipients)),
                ("Reply-To", all(&self.reply_to)),
                ("Subject", self.subject.clone().unwrap_or_default()),
                ("Date", sent.unwrap_or_default()),
                ("Message-ID", self.internet_message_id.clone().unwrap_or_default()),
                ("In-Reply-To", self.property("0x1042").unwrap_or_default().to_owned()),
                ("References", self.property("0x1039").unwrap_or_default().to_owned()),
            ] {
                if !value.is_empty() {
                    header.push_str(&line(name, &value));
                }
            }
        }
        header + "\r\n"
    }
}

impl Recipient {
    fn written(&self) -> String {
        let Address { name, address } = &self.email_address;
        let address = address.as_deref().unwrap_or_default();
        match name.as_deref().filter(|name| !name.is_empty() && *name != address) {
            Some(name) => format!("\"{}\" <{address}>", name.replace('\\', r"\\").replace('"', "\\\"")),
            None => format!("<{address}>"),
        }
    }
}

#[cfg(test)]
mod tests {
    use lihua_core::{Held, mime};
    use serde_json::json;

    use super::*;

    fn read(said: Value) -> mime::Incoming {
        let said: Said = serde_json::from_value(said).unwrap();
        mime::read(&said.fetched(1, "here").text.unwrap(), 0, Held::Nothing).unwrap()
    }

    #[test]
    fn a_header_is_read_as_microsoft_has_decoded_it() {
        let mail = read(json!({ "internetMessageHeaders": [
            { "name": "Received", "value": "from somewhere" },
            { "name": "From", "value": "\"Müller, Jan\" <jan@pens.example>" },
            { "name": "To", "value": "\"Lihua, Tests\" <me@outlook.example>, <x@pens.example>" },
            { "name": "Subject", "value": "梨花 – Rechnung,\r\n\tüber 5 €" },
            { "name": "Date", "value": "Tue, 29 Dec 2026 15:00:00 +0100" },
            { "name": "Message-ID", "value": "<a1@pens.example>" },
            { "name": "References", "value": "<a0@pens.example>" },
            { "name": "List-Id", "value": "\"A, list\" <l.pens.example>" },
        ], "from": { "emailAddress": { "name": "Whoever invites", "address": "other@pens.example" } } }));
        assert_eq!((&*mail.from.name, &*mail.from.address), ("Müller, Jan", "jan@pens.example"));
        assert_eq!(mail.to.iter().map(|p| &*p.address).collect::<Vec<_>>(), ["me@outlook.example", "x@pens.example"]);
        assert_eq!(mail.subject, "梨花 – Rechnung, über 5 €");
        assert_eq!((&*mail.rfc_id, &*mail.references.concat()), ("a1@pens.example", "a0@pens.example"));
        assert_eq!(mail.written, millis("2026-12-29T14:00:00Z"));
    }

    #[test]
    fn what_was_written_in_outlook_gets_a_header() {
        let person = |name: &str, address: &str| json!({ "emailAddress": { "name": name, "address": address } });
        let mail = read(json!({
            "internetMessageId": "<b1@outlook.example>", "sentDateTime": "2026-12-29T14:00:00Z", "subject": "你好",
            "from": person("梅 \"Mei\" Lin", "mei@outlook.example"), "toRecipients": [person("a@b.example", "a@b.example")],
            "ccRecipients": [person("Lin, C", "c@b.example")],
            "singleValueExtendedProperties": [
                { "id": "String 0x1042", "value": "<a2@pens.example>" },
                { "id": "String 0x1039", "value": "<a1@pens.example> <a2@pens.example>" },
            ],
        }));
        assert_eq!((&*mail.from.name, &*mail.from.address), ("梅 \"Mei\" Lin", "mei@outlook.example"));
        assert_eq!((&*mail.to[0].name, &*mail.to[0].address), ("", "a@b.example"));
        assert_eq!((&*mail.cc[0].name, &*mail.cc[0].address), ("Lin, C", "c@b.example"));
        assert_eq!((&*mail.rfc_id, &*mail.subject), ("b1@outlook.example", "你好"));
        assert_eq!(mail.references, ["a1@pens.example", "a2@pens.example"]);
        assert_eq!(mail.written, millis("2026-12-29T14:00:00Z"));
    }
}
