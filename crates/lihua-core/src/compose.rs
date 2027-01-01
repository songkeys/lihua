//! Turns a draft into the message that goes out: its Markdown as HTML and as
//! plain text, with what it answers quoted under it.

use std::path::Path;

use comrak::{Arena, Options, nodes::NodeValue};
use dom_query::Document as Dom;
use jiff::Timestamp;
use mail_builder::{
    MessageBuilder,
    headers::{address::Address, content_type::ContentType},
    mime::MimePart,
};

use crate::{
    Account, Draft, DraftKind, Error, Guest, Meeting, Message, Method, Person, Result, Signature, Store,
    body::{self, Cleaned, DOCTYPE, Document},
    ids, meeting, page,
};

pub struct Outgoing {
    pub raw: Vec<u8>,
    /// Its Message-ID.
    pub rfc_id: String,
    pub from: String,
    /// Everyone it goes to, the hidden ones too.
    pub recipients: Vec<String>,
    /// The hidden ones. The letter does not say who they are.
    pub hidden: Vec<String>,
}

/// What it `answers` is named by its Message-IDs where that is not the
/// `original`. The `store` has the files that it takes along. A `copy` is for its
/// author's other mail programs, and says whom it goes to without the others'
/// knowledge.
pub fn compose(
    store: &Store,
    draft: &Draft,
    account: &Account,
    signature: Option<&Signature>,
    original: Option<&Message>,
    mut answers: Vec<String>,
    copy: bool,
) -> Result<Outgoing> {
    let is_file = |id: &str| draft.files.iter().any(|file| file.id == id);
    let mut body = markdown(&draft.body).drawn(|id| is_file(id).then(|| format!("cid:{id}")));
    let (mut text, mut html) = (body.text(), styled(&body.html()));
    // What answers an invitation is a form.
    let answer = draft.answer.zip(original.and_then(|message| message.meeting.as_ref()));
    let signature = signature.filter(|_| answer.is_none() && !is_signed(&draft.body));
    if let Some(signature) = signature {
        // Its lines belong together, unlike the paragraphs of a letter.
        text.push_str(&format!("\n\n-- \n{}", signature.document().text().replace("\n\n", "\n")));
        let ending = signed(signature);
        html.push_str(&format!("<div class=\"lihua_signature\" style=\"margin-top:1em\">{ending}</div>"));
    }
    // What the text shows stands there. Everything else goes along beside it.
    let mut shown = body.pictures();
    let its = signature.map_or(&[][..], |signature| &signature.files);
    shown.extend(its.iter().map(|file| file.id.clone()));
    let (mut pictures, mut attached) = (vec![], vec![]);
    for file in draft.files.iter().chain(its) {
        let part = MimePart::new(mime_of(&file.name), read(&store.file(&file.id)?)?);
        if shown.contains(&file.id) {
            let inline = ContentType::new("inline").attribute("filename", file.name.as_str());
            pictures.push(part.header("Content-Disposition", inline).cid(file.id.as_str()));
        } else {
            attached.push(part.attachment(file.name.as_str()));
        }
    }
    let mut styles = None;
    if let Some(message) = original.filter(|_| answer.is_none()) {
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
        let at = Timestamp::from_millisecond(message.date).unwrap_or_default().to_zoned_datetime(store.zone()?);
        let date = at.strftime("%a, %b %-d, %Y at %H:%M").to_string();
        let (intro, quote_text) = match draft.kind {
            DraftKind::Forward => (forward_intro(message, &date), whole),
            _ => {
                let quoted: Vec<_> = whole.lines().map(|l| format!("> {l}").trim_end().to_owned()).collect();
                (format!("On {date}, {} wrote:", message.from), quoted.join("\n"))
            }
        };
        text.push_str(&format!("\n\n{intro}\n{quote_text}"));
        // What was drawn goes on as it was drawn.
        let drawn = message.html.as_deref().filter(|_| draft.kind == DraftKind::Forward && document.designed);
        let quote_html = match drawn.and_then(body::passed_on) {
            Some((its_styles, page)) => {
                styles = Some(its_styles);
                page
            }
            None => document.html() + &document.history_html(),
        };
        if !html.is_empty() {
            html.push_str("<br>");
        }
        // The class is what makes other clients fold it away.
        html.push_str(&match draft.kind {
            DraftKind::Forward => format!("<div class=\"gmail_quote\">{}<br><br>{quote_html}</div>", lines(&intro)),
            _ => format!(
                "<div class=\"gmail_quote\"><div class=\"gmail_attr\">{}</div><blockquote type=\"cite\" \
                 style=\"margin:0 0 0 .8ex;border-left:1px solid #ccc;padding-left:1ex\">{quote_html}</blockquote></div>",
                lines(&intro)
            ),
        });
    }

    if let Some(styles) = styles {
        html = format!("{DOCTYPE}<html><head><meta charset=\"utf-8\">{styles}</head><body>{html}</body></html>");
    }
    let mut html = MimePart::new("text/html", html);
    if !pictures.is_empty() {
        pictures.insert(0, html);
        html = MimePart::new("multipart/related", pictures);
    }
    let mut ways = vec![MimePart::new("text/plain", text), html];
    if let Some((answer, meeting)) = answer {
        // The best of them comes last, and for the organizer's calendar that is this one.
        let me = Guest { person: Person::new(&account.name, &draft.from), answer: Some(answer), optional: false };
        let says = Meeting { method: Method::Reply, guests: vec![me], repeats: None, ..meeting.clone() };
        let kind = ContentType::new("text/calendar").attribute("method", "REPLY").attribute("charset", "utf-8");
        ways.push(MimePart::new(kind, meeting::write(&says, crate::now())));
    }
    let mut body = MimePart::new("multipart/alternative", ways);
    if !attached.is_empty() {
        attached.insert(0, body);
        body = MimePart::new("multipart/mixed", attached);
    }

    let domain = draft.from.split_once('@').map_or("localhost", |(_, domain)| domain);
    // A resend of the same draft carries the same id, so servers and clients can
    // tell it is the same message. A copy is none that anybody gets, and each
    // version of it is another one: Gmail may keep one message for each id.
    let id = if copy { ids::derived("draft", &[&draft.version]) } else { ids::derived("lihua", &[&draft.id]) };
    let rfc_id = format!("{id}@{domain}");
    let mut message = MessageBuilder::new()
        .message_id(rfc_id.as_str())
        .date(crate::now() / 1000)
        .from(address(&account.name, &draft.from))
        .subject(draft.subject.as_str())
        .body(body);
    // A field without an address is none.
    if !draft.to.is_empty() {
        message = message.to(addresses(&draft.to));
    }
    if !draft.cc.is_empty() {
        message = message.cc(addresses(&draft.cc));
    }
    if copy && !draft.bcc.is_empty() {
        message = message.bcc(addresses(&draft.bcc));
    }
    if let Some(original) = original.filter(|_| draft.kind == DraftKind::Reply) {
        answers.clone_from(&original.references);
        answers.push(original.rfc_id.clone());
    }
    if let Some(last) = answers.last().cloned() {
        message = message.in_reply_to(last).references(answers);
    }
    Ok(Outgoing {
        raw: message.write_to_vec()?,
        rfc_id,
        from: draft.from.clone(),
        recipients: draft.to.iter().chain(&draft.cc).chain(&draft.bcc).map(|p| p.address.clone()).collect(),
        hidden: draft.bcc.iter().map(|p| p.address.clone()).collect(),
    })
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| Error::Refused(format!("cannot read the file {}: {e}", path.display())))
}

/// What somebody wrote, as mail programs show it that know no style sheets.
fn styled(html: &str) -> String {
    html.replace("<table>", "<table border=\"1\" cellpadding=\"6\" style=\"border-collapse:collapse\">")
        .replace("<img ", "<img style=\"max-width:100%;height:auto\" ")
}

/// A signature as it stands under a letter. Its pictures go by their ids.
pub fn signed(signature: &Signature) -> String {
    if signature.html
        && let Some(page) = page::read(&signature.body)
    {
        let Cleaned { body, inside, .. } = body::cleaned(&page, true, |id| Some(format!("cid:{id}")));
        return format!("<div{body}>{inside}</div>");
    }
    small_print(&signature.body)
}

/// A signature in Markdown as HTML: line under line, in gray. Whoever wants it
/// otherwise goes on from there.
pub fn small_print(source: &str) -> String {
    format!("<div style=\"color:#777\">\n{}</div>", styled(&written(source)).replace("<p>", "<p style=\"margin:0\">"))
}

/// Whether a letter has a signature among its words, as one that was begun in
/// another mail program may have.
fn is_signed(body: &str) -> bool {
    body.lines().any(|line| line.trim_end().replace('\\', "") == "--")
}

/// What Markdown says. Like any letter it is read without its empty lines.
pub fn markdown(source: &str) -> Document {
    Document::from_html(&written(source))
}

/// Markdown as HTML. A line break in it is a line break, as in a letter,
/// and HTML in it is text. Only a table may be HTML: that is how the editor
/// writes one that Markdown cannot say, such as one without a head.
///
/// A picture that is not on the web is one of the draft's files, by its id and
/// as wide as it is to be seen: `![harbour.png](fil_…?width=320)`.
pub fn written(source: &str) -> String {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.subscript = true;
    options.extension.table = true;
    options.extension.tasklist = true;
    // Chinese has no space after `**注意：**`, where Markdown wants one.
    options.extension.cjk_friendly_emphasis = true;
    options.render.hardbreaks = true;
    options.render.escape = true;
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, source, &options);
    for node in root.descendants() {
        let mut data = node.data_mut();
        match &mut data.value {
            // Two of them strike words out. One stands in 1~3天, or ends a friendly line~
            NodeValue::Subscript => data.value = NodeValue::EscapedTag("~"),
            // Unlike those in other mail, it is there for what is in it.
            NodeValue::HtmlBlock(html) if html.literal.starts_with("<table") => {
                data.value = NodeValue::Raw(html.literal.replacen("<table", "<table border=\"1\"", 1));
            }
            // Mail has no checkboxes.
            NodeValue::TaskItem(task) => {
                let mark = if task.symbol.is_some() { "☑ " } else { "☐ " };
                if let Some(words) = node.first_child() {
                    words.prepend(arena.alloc(NodeValue::Text(mark.into()).into()));
                }
            }
            _ => {}
        }
    }
    let mut html = String::new();
    comrak::format_html(root, &options, &mut html).expect("a string takes everything");
    if html.contains("<img ") { placed(&html) } else { html }
}

/// HTML whose pictures are files of the draft: each by its Content-ID.
fn placed(html: &str) -> String {
    let page = Dom::fragment(html);
    for picture in page.select("img").nodes() {
        let source = picture.attr("src").unwrap_or_default();
        if !source.starts_with("http") {
            let (id, width) = source.split_once("?width=").unwrap_or((&source, ""));
            picture.set_attr("src", &format!("cid:{id}"));
            picture.set_attr("width", width);
        }
    }
    page.html_root().inner_html().to_string()
}

fn lines(text: &str) -> String {
    text.lines().map(body::escape).collect::<Vec<_>>().join("<br>")
}

fn addresses(people: &[Person]) -> Address<'_> {
    Address::new_list(people.iter().map(|p| address(&p.name, &p.address)).collect())
}

/// Whoever has no name is not called by an empty one.
fn address<'a>(name: &'a str, address: &'a str) -> Address<'a> {
    Address::new_address((!name.is_empty()).then_some(name), address)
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
        "heif" => "image/heif",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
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
        let indented = markdown("　　你好。\n　　张三　李四\n\n　　再见");
        assert_eq!(indented.html(), "<p>　　你好。<br>　　张三　李四</p><p>　　再见</p>");
        assert_eq!(indented.text(), "　　你好。\n　　张三　李四\n\n　　再见");
        let chinese = markdown("**注意：**请看*《合同》*，1~3天或5~7天回复~~我~~他。");
        assert_eq!(
            chinese.html(),
            "<p><strong>注意：</strong>请看<em>《合同》</em>，1~3天或5~7天回复<s>我</s>他。</p>"
        );
    }

    #[test]
    fn a_picture_is_a_file_that_goes_along_or_a_name() {
        let shows = |source: &str| markdown(source).html();
        assert_eq!(
            shows("See\n\n![a \"big\" *map*](fil_1?width=320.5)\n\n- ![](fil_2)"),
            "<p>See</p><p><img src=\"cid:fil_1\" alt=\"a &quot;big&quot; map\" width=\"320.5\"></p>\
             <ul><li><img src=\"cid:fil_2\" alt=\"\"></li></ul>"
        );
        assert_eq!(
            shows("[![the plan](att_1)](https://a.example)"),
            "<p><a href=\"https://a.example\"><img src=\"cid:att_1\" alt=\"the plan\"></a></p>"
        );
        // The editor writes a table with one in it as HTML.
        assert_eq!(
            shows("<table><tr><td><img alt=\"a map\" src=\"fil_3?width=90\"></td></tr></table>"),
            "<p><img src=\"cid:fil_3\" alt=\"a map\" width=\"90\"></p>"
        );
        // One on the web would tell whoever put it there that somebody looks at it.
        assert_eq!(shows("At ![a map](https://a.example/map.png)"), "<p>At <font color=\"gray\">a map</font></p>");
    }

    #[test]
    fn a_signature_keeps_its_empty_lines() {
        assert_eq!(
            small_print("**Li Hua**\n\n\u{a0}\n\nNorthlane\n\n![logo.png](fil_1?width=40)"),
            "<div style=\"color:#777\">\n<p style=\"margin:0\"><strong>Li Hua</strong></p>\n\
             <p style=\"margin:0\">&nbsp;</p>\n<p style=\"margin:0\">Northlane</p>\n\
             <p style=\"margin:0\"><img style=\"max-width:100%;height:auto\" src=\"cid:fil_1\" alt=\"logo.png\" \
             width=\"40\"></p>\n</div>"
        );
    }

    #[test]
    fn a_table_without_a_head_goes_out_as_one() {
        let table = |rows: &[&[&str]]| {
            let cell = |text: &&str| format!("<td colspan=\"1\" rowspan=\"1\"><p>{text}</p></td>");
            let row = |cells: &&[&str]| format!("<tr>{}</tr>", cells.iter().map(cell).collect::<String>());
            format!(
                "<table style=\"min-width: 50px;\"><tbody>{}</tbody></table>",
                rows.iter().map(row).collect::<String>()
            )
        };
        let written = format!("See:\n\n{}\n\n<b>Mei</b>", table(&[&["Desk", "300"], &["Lamp", "40"]]));
        assert_eq!(
            markdown(&written).html(),
            "<p>See:</p><table><tr><td>Desk</td><td>300</td></tr><tr><td>Lamp</td><td>40</td></tr></table>\
             <p>&lt;b&gt;Mei&lt;/b&gt;</p>"
        );
        // However much is in it, and however little.
        let long = "a word ".repeat(20);
        for rows in [
            &[&["Desk", &*long][..], &["Lamp", "40"]][..],
            &[&["Name", "Phone", "Size"]],
            &[&["Prices"], &["Desk", "300"]],
            &[&["Name", "Size"], &["", ""], &["", ""]],
        ] {
            let html = markdown(&table(rows)).html();
            assert_eq!(html.matches("<tr>").count(), rows.len(), "{html}");
            assert_eq!(html.matches("<td>").count(), rows.iter().map(|row| row.len()).sum::<usize>(), "{html}");
        }
    }
}
