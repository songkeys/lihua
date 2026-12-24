//! Turns a draft into the message that goes out: its Markdown as HTML and as
//! plain text, with what it answers quoted under it.

use std::path::{Path, PathBuf};

use jiff::{Timestamp, tz::TimeZone};
use mail_builder::{MessageBuilder, headers::address::Address, mime::MimePart};
use pulldown_cmark::{Event, Options, Parser};

use crate::{
    Account, Draft, DraftKind, Error, Message, Person, Result,
    body::{self, Document},
    ids,
};

pub struct Outgoing {
    pub raw: Vec<u8>,
    pub from: String,
    /// Everyone it goes to, the hidden ones too.
    pub recipients: Vec<String>,
}

/// `files` are where the draft's files are, in their order, and `zone` is where
/// its author is.
pub fn compose(
    draft: &Draft,
    account: &Account,
    original: Option<&Message>,
    files: &[PathBuf],
    zone: &TimeZone,
) -> Result<Outgoing> {
    let body = markdown(&draft.body);
    let mut text = body.text();
    let mut html =
        body.html().replace("<table>", "<table border=\"1\" cellpadding=\"6\" style=\"border-collapse:collapse\">");
    let signature = account.signature.trim();
    if !signature.is_empty() {
        text.push_str(&format!("\n\n-- \n{signature}"));
        html.push_str(&format!("<p class=\"lihua_signature\" style=\"color:#777\">{}</p>", lines(signature)));
    }
    let mut pictures = vec![];
    if let Some(message) = original {
        // With what it quotes itself, for whoever joins the conversation here.
        let mut document = Document::of(message);
        if draft.kind == DraftKind::Forward {
            for picture in message.attachments.iter().filter(|file| file.inline) {
                if let (Some(id), Some(path)) = (&picture.content_id, &picture.path) {
                    let data = read(path.as_ref())?;
                    pictures.push(MimePart::new(picture.mime.as_str(), data).inline().cid(id.as_str()));
                }
            }
        } else {
            // Its author has them.
            document = document.without_pictures();
        }
        let whole = document.whole_text();
        let at = Timestamp::from_millisecond(message.date).unwrap_or_default().to_zoned_datetime(zone.clone());
        let date = at.strftime("%a, %b %-d, %Y at %H:%M").to_string();
        let (intro, quote_text) = match draft.kind {
            DraftKind::Forward => (forward_intro(message, &date), whole),
            _ => {
                let quoted: Vec<_> = whole.lines().map(|l| format!("> {l}").trim_end().to_owned()).collect();
                (format!("On {date}, {} wrote:", message.from), quoted.join("\n"))
            }
        };
        text.push_str(&format!("\n\n{intro}\n{quote_text}"));
        let quote_html = document.html() + &document.history_html();
        // The class is what makes other clients fold it away.
        html.push_str(&match draft.kind {
            DraftKind::Forward => format!("<br><div class=\"gmail_quote\">{}<br><br>{quote_html}</div>", lines(&intro)),
            _ => format!(
                "<br><div class=\"gmail_quote\"><div class=\"gmail_attr\">{}</div><blockquote type=\"cite\" \
                 style=\"margin:0 0 0 .8ex;border-left:1px solid #ccc;padding-left:1ex\">{quote_html}</blockquote></div>",
                lines(&intro)
            ),
        });
    }

    let mut html = MimePart::new("text/html", html);
    if !pictures.is_empty() {
        html = MimePart::new("multipart/related", [vec![html], pictures].concat());
    }
    let mut body = MimePart::new("multipart/alternative", vec![MimePart::new("text/plain", text), html]);
    if !draft.files.is_empty() {
        let mut parts = vec![body];
        for (file, path) in draft.files.iter().zip(files) {
            parts.push(MimePart::new(mime_of(&file.name), read(path)?).attachment(file.name.as_str()));
        }
        body = MimePart::new("multipart/mixed", parts);
    }

    let domain = draft.from.split_once('@').map_or("localhost", |(_, domain)| domain);
    let mut message = MessageBuilder::new()
        // A resend of the same draft carries the same id, so servers and
        // clients can tell it is the same message.
        .message_id(format!("{}@{domain}", ids::derived("lihua", &[&draft.id])))
        .date(crate::now() / 1000)
        .from((account.name.as_str(), draft.from.as_str()))
        .to(addresses(&draft.to))
        .subject(draft.subject.as_str())
        .body(body);
    if !draft.cc.is_empty() {
        message = message.cc(addresses(&draft.cc));
    }
    if let Some(original) = original.filter(|_| draft.kind == DraftKind::Reply) {
        let mut references = original.references.clone();
        references.push(original.rfc_id.clone());
        message = message.in_reply_to(original.rfc_id.as_str()).references(references);
    }
    Ok(Outgoing {
        raw: message.write_to_vec()?,
        from: draft.from.clone(),
        recipients: draft.to.iter().chain(&draft.cc).chain(&draft.bcc).map(|p| p.address.clone()).collect(),
    })
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| Error::Refused(format!("cannot read the file {}: {e}", path.display())))
}

/// What Markdown says. A line break in it is a line break, as in a letter,
/// and HTML in it is text.
pub fn markdown(source: &str) -> Document {
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
    let events = Parser::new_ext(source, options).map(|event| match event {
        Event::SoftBreak => Event::HardBreak,
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        // Mail has no checkboxes.
        Event::TaskListMarker(done) => Event::Text(if done { "☑ " } else { "☐ " }.into()),
        event => event,
    });
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, events);
    Document::from_html(&html)
}

fn lines(text: &str) -> String {
    text.lines().map(body::escape).collect::<Vec<_>>().join("<br>")
}

fn addresses(people: &[Person]) -> Address<'_> {
    Address::new_list(people.iter().map(|p| Address::from((p.name.as_str(), p.address.as_str()))).collect())
}

fn forward_intro(message: &Message, date: &str) -> String {
    let to = message.to.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    format!(
        "---------- Forwarded message ---------\nFrom: {}\nDate: {date}\nSubject: {}\nTo: {to}",
        message.from, message.subject
    )
}

/// The type of a file, by its name. Everything else is just bytes.
pub fn mime_of(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default().to_lowercase().as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "svg" => "image/svg+xml",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "ics" => "text/calendar",
        "json" => "application/json",
        "zip" => "application/zip",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_goes_out_as_html_and_as_plain_text() {
        let letter = markdown(
            "Hi **Mei**,\\\nsee <b>this</b>：https://a.example/b，谢谢\n\n- [x] 3 \\* 4\n- [the plan](https://a.example)",
        );
        assert_eq!(
            letter.html(),
            "<p>Hi <strong>Mei</strong>,<br>see &lt;b&gt;this&lt;/b&gt;：<a href=\"https://a.example/b\">\
             https://a.example/b</a>，谢谢</p>\
             <ul><li>☑ 3 * 4</li><li><a href=\"https://a.example\">the plan</a></li></ul>"
        );
        assert_eq!(
            letter.text(),
            "Hi Mei,\nsee <b>this</b>：https://a.example/b，谢谢\n\n- ☑ 3 * 4\n- the plan <https://a.example>"
        );
    }
}
