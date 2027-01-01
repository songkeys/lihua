//! Letters as they go onto paper, or into a file that looks like it: one under
//! the other, each below who wrote it and when, and always in the light.

use std::fmt::Write as _;

use cssparser::{ParseError, Parser, Token};
use dom_query::Document as Dom;
use serde::Deserialize;

use crate::{
    Attachment, Message,
    body::{Cleaned, DOCTYPE, Document, alone, cleaned, count_nobody, escape, in_the_light, tamed},
    page,
};

/// What is printed together, in the words that the app has for it.
#[derive(Deserialize)]
pub struct Paper {
    /// The language of these words.
    pub lang: String,
    pub title: String,
    pub letters: Vec<Letter>,
}

#[derive(Deserialize)]
pub struct Letter {
    /// Its id.
    pub message: String,
    pub name: String,
    pub address: String,
    pub date: String,
    /// What it is about, if the title does not say that.
    pub about: Option<String>,
    /// To whom it went, and when and where it asks them to come.
    pub facts: Vec<String>,
    /// What came with it.
    pub files: Option<String>,
    pub shows: Shows,
    /// Whether it is set as what people write, and not as what machines do.
    pub typed: bool,
    /// Whether pictures may come from its sender's server.
    pub pictures: bool,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Shows {
    /// It is as its sender drew it.
    Page,
    Words,
    /// Its words, and those that it quotes.
    All,
    /// What is written in the calendar about the meeting that it asks to.
    Notes,
}

/// Chromium prints the address of a page and when that was, but not at an edge where a page has something of its own.
const STYLE: &str = "\
@page{margin:42pt;@top-center{content:''}@bottom-center{content:''}}\
html{color-scheme:light;-webkit-print-color-adjust:exact;print-color-adjust:exact}\
body{margin:0;color:#1c2733;font:14px/1.5 -apple-system,system-ui,'Segoe UI','Noto Sans',sans-serif;overflow-wrap:anywhere}\
h1,.typed{font-family:'Sitka Text',ui-serif,'Songti SC','Noto Serif','Liberation Serif','Noto Serif CJK SC',serif}\
h1{margin:0 0 20px;font-size:25px;line-height:1.25}\
h2{margin:0 0 8px;font-size:17px;line-height:1.3}\
article+article{margin-top:28px}\
article+article header{border-top:1px solid #c5ced8;padding-top:20px}\
header,footer{color:#5a6875;font-size:12.5px}\
header{margin-bottom:14px}\
header,h2{break-inside:avoid}\
:is(header,h2)::after{content:'';display:block;height:60px;margin-bottom:-60px}\
header b{color:#1c2733;font-size:14px}\
header time{float:right;margin-left:24px}\
footer{margin-top:16px}\
.typed{font-size:16px}\
.words>*,.words li>*{margin:0 0 .8em}\
.words :is(ul,ol){padding-inline-start:1.5em}\
.words :is(aside,font){color:#5a6875;font-size:13px}\
.words blockquote{border-inline-start:2px solid #c5ced8;padding-inline-start:14px;color:#5a6875}\
.words pre{white-space:pre-wrap;font-size:12.5px}\
.words table{border-collapse:collapse}\
.words :is(td,th){border:1px solid #c5ced8;padding:5px 9px;text-align:start;font-size:13px}\
.words hr{border:0;border-top:1px solid #c5ced8}\
.words img{max-width:100%;height:auto}\
.words a{color:inherit}";

/// The styles of a page that stands among others. Nothing of what is around it reaches it. What Outlook writes is for
/// paper with a name of its own, and would begin on a new sheet.
const PAGE: &str = "\
*{page:auto!important}\
:host{all:initial;display:block;font-family:-apple-system,system-ui,sans-serif;color-scheme:light;\
-webkit-print-color-adjust:exact;print-color-adjust:exact}\
:where(lihua-html,lihua-body){display:block}\
:where(pre){white-space:pre-wrap;overflow-wrap:break-word}";
/// As in [`crate::body::original`].
const LAID_OUT: &str = ":where(lihua-body>table,lihua-body>div){margin-inline:auto}";
const WRITTEN: &str = "lihua-body{font-size:15px;line-height:1.55;overflow-wrap:anywhere}\
:where(table){line-height:normal;overflow-wrap:normal}:where(blockquote){margin-inline:0}img{max-width:100%;height:auto}";

/// The page that is printed, which runs no scripts. `picture` gives the `data:`
/// URL of one that a message carries, by its content id.
pub fn printed(
    paper: &Paper,
    messages: &[Message],
    picture: impl Fn(&[Attachment], &str) -> Option<String> + Copy + Send + Sync + 'static,
) -> String {
    let mut letters = String::new();
    for (letter, message) in paper.letters.iter().zip(messages) {
        let Letter { name, address, date, about, facts, files, shows, typed, pictures, .. } = letter;
        let attachments = message.attachments.clone();
        let inline = move |id: &str| picture(&attachments, id);
        let _ =
            write!(letters, "<article><header><time>{}</time><div><b><bdi>{}</bdi></b>", escape(date), escape(name));
        if name != address {
            let _ = write!(letters, " {}", escape(address));
        }
        letters += "</div>";
        letters.extend(facts.iter().map(|fact| format!("<div>{}</div>", escape(fact))));
        letters += "</header>";
        if let Some(about) = about {
            let _ = write!(letters, "<h2 class=\"typed\"><bdi>{}</bdi></h2>", escape(about));
        }
        let words = |document: Document| document.drawn(&inline);
        let body = match shows {
            Shows::Page => apart(message, *pictures, inline),
            Shows::Notes => {
                message.meeting.as_ref().map(|it| Document::from_text(&it.notes).html()).unwrap_or_default()
            }
            Shows::Words => words(Document::of(message).without_title(&message.subject)).html(),
            Shows::All => {
                let document = words(Document::of(message).without_title(&message.subject));
                document.html() + "<hr>" + &document.history_html()
            }
        };
        let class = if *typed { "words typed" } else { "words" };
        match shows {
            Shows::Page => letters += &body,
            _ => letters.extend(["<div class=\"", class, "\" dir=\"auto\">", &body, "</div>"]),
        }
        letters.extend(files.iter().map(|files| format!("<footer>{}</footer>", escape(files))));
        letters += "</article>";
    }
    let files = if paper.letters.iter().any(|letter| letter.pictures) { " https:" } else { "" };
    let title = escape(&paper.title);
    format!(
        "{DOCTYPE}<html lang=\"{}\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" \
         content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:{files}; upgrade-insecure-requests\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{title}</title><style>{STYLE}</style></head><body><h1><bdi>{title}</bdi></h1>{letters}</body></html>",
        escape(&paper.lang)
    )
}

/// The sender's own page, in a tree of its own among the others: no styles get
/// in there or out.
fn apart(message: &Message, pictures: bool, inline: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> String {
    let document = Document::of(message);
    let html = message.html.as_deref().unwrap_or_default();
    let page = page::read(html).unwrap_or_else(|| Dom::from(document.html()));
    count_nobody(&page);
    for sheet in page.select("style").nodes() {
        sheet.set_text(within(&in_the_light(&tamed(&alone(&sheet.text()).0, pictures))));
        if let Some(media) = sheet.attr("media") {
            sheet.set_attr("media", &in_the_light(&media));
        }
    }
    // Only the body of a page knows these, and any style counts for more.
    let painted = page.select("body");
    let painted = [("bgcolor", "background-color"), ("text", "color")].iter().filter_map(|(name, style)| {
        let color = painted.attr(name)?;
        let plain = color.chars().all(|c| c == '#' || c.is_ascii_alphanumeric());
        plain.then(|| format!(":where(lihua-body){{{style}:{color}}}"))
    });
    let painted: String = painted.collect();
    let Cleaned { root, body, inside } = cleaned(&page, pictures, inline);
    let set = if document.laid_out { LAID_OUT } else { WRITTEN };
    format!(
        "<div><template shadowrootmode=\"open\"><style>{PAGE}{painted}{set}</style>\
         <lihua-html{root}><lihua-body{body}>{inside}</lihua-body></lihua-html></template></div>"
    )
}

/// A style sheet for a page that stands among others, where what it says of
/// all of the page or of its body is for the elements that stand for those.
fn within(css: &str) -> String {
    /// The rules that have rules in them.
    const AROUND: [&str; 4] = ["media", "supports", "layer", "container"];
    let mut rules = Parser::new(css);
    let (mut out, mut from) = (String::new(), rules.position());
    let (mut around, mut before) = (false, None);
    loop {
        let at = rules.position();
        let token = match rules.next_including_whitespace() {
            Ok(token) => token.clone(),
            Err(_) => break,
        };
        let stands = match (&token, &before) {
            (Token::Ident(name), Some(Token::Colon)) if name.eq_ignore_ascii_case("root") => Some("host"),
            (_, Some(Token::Delim('.'))) => None,
            (Token::Ident(name), _) if name.eq_ignore_ascii_case("html") => Some("lihua-html"),
            (Token::Ident(name), _) if name.eq_ignore_ascii_case("body") => Some("lihua-body"),
            _ => None,
        };
        if let Some(name) = stands {
            out.extend([rules.slice(from..at), name]);
            from = rules.position();
        }
        match &token {
            Token::AtKeyword(name) => around = AROUND.iter().any(|one| name.eq_ignore_ascii_case(one)),
            Token::Semicolon => around = false,
            // Such as `:is(html, body)`.
            Token::Function(_) | Token::CurlyBracketBlock => {
                let (start, is_block) = (rules.position(), token == Token::CurlyBracketBlock);
                let _ = rules.parse_nested_block(|block| {
                    while block.next().is_ok() {}
                    Ok::<_, ParseError<()>>(())
                });
                if around || !is_block {
                    out.extend([rules.slice(from..start), &within(rules.slice(start..rules.position()))]);
                    from = rules.position();
                }
                around &= !is_block;
            }
            _ => {}
        }
        before = Some(token);
    }
    out + rules.slice_from(from)
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    /// One letter, as it is printed with what `how` says of that.
    fn one(html: &str, how: serde_json::Value) -> String {
        let person = json!({ "name": "Ada <Lovelace>", "address": "ada@margin.example" });
        let picture = json!({
            "id": "fil_1", "messageId": "msg_1", "name": "sun.png", "mime": "image/png", "size": 1, "inline": true,
            "contentId": "sun", "path": "/sun.png",
        });
        let mut message: Message = from_value(json!({
            "id": "msg_1", "threadId": "thr_1", "accountId": "acc_1", "from": person, "to": [], "cc": [], "bcc": [],
            "replyTo": [], "subject": "Tea & cake", "date": 0, "kind": "person", "code": null, "snippet": "",
            "text": "Come at four.", "unread": false, "outgoing": false, "held": "whole", "attachments": [picture],
            "unsubscribe": null, "meeting": null,
        }))
        .unwrap();
        message.html = Some(html.into());
        let mut letter = json!({
            "message": "msg_1", "name": "Ada <Lovelace>", "address": "ada@margin.example", "date": "Friday",
            "about": null, "facts": ["To: Li Hua <lihua@letters.example>"], "files": null, "shows": "words",
            "typed": true, "pictures": false,
        });
        letter.as_object_mut().unwrap().extend(how.as_object().unwrap().clone());
        let paper = from_value(json!({ "lang": "en", "title": "Tea & cake", "letters": [letter] })).unwrap();
        printed(&paper, &[message], |files, id| (files[0].content_id.as_deref()? == id).then(|| "data:sun".into()))
    }

    #[test]
    fn a_page_among_others_keeps_its_styles_to_itself() {
        for (alone, among) in [
            ("html,body{margin:0}", "lihua-html,lihua-body{margin:0}"),
            ("BODY.dark>table .body,#html{}", "lihua-body.dark>table .body,#html{}"),
            (":is(html, body):not(.body){}body{}", ":is(lihua-html, lihua-body):not(.body){}lihua-body{}"),
            (":root{--ink:red}p{color:var(--ink)}", ":host{--ink:red}p{color:var(--ink)}"),
            ("@media (width<9px){body{top:0}p{}}body{}", "@media (width<9px){lihua-body{top:0}p{}}lihua-body{}"),
            ("/* body */p::after{content:'body{'}", "/* body */p::after{content:'body{'}"),
            ("@font-face{font-family:body}body", "@font-face{font-family:body}lihua-body"),
        ] {
            assert_eq!(within(alone), among);
        }
        let page = "<html><style>body{margin:9px}</style><body bgcolor=#fffaf0 class=sheet><p>Tea</p></body></html>";
        let printed = one(page, json!({ "shows": "page" }));
        for part in [
            "<template shadowrootmode=\"open\">",
            ":where(lihua-body){background-color:#fffaf0}",
            "lihua-body{margin:9px}",
            "<lihua-body class=\"sheet\"",
        ] {
            assert!(printed.contains(part), "{part} is not in {printed}");
        }
    }

    #[test]
    fn what_is_printed_loads_no_more_than_what_is_seen() {
        let page = "<style>p{background:url(https://ada.example/dots.png)}</style>\
                    <p><img src=\"https://ada.example/seen.png\" alt=\"A cup\"><img src=\"cid:sun\"></p>";
        for (pictures, shows) in [(false, "page"), (true, "page"), (true, "words")] {
            let printed = one(page, json!({ "shows": shows, "pictures": pictures }));
            assert_eq!(printed.contains("ada.example/"), pictures && shows == "page", "{printed}");
            assert_eq!(printed.contains("img-src data: https:"), pictures);
            assert!(printed.contains("<img src=\"data:sun\""), "{printed}");
        }
    }

    #[test]
    fn what_was_quoted_is_printed_if_it_was_unfolded() {
        let letter = "<p>Come at four.</p><div class=gmail_quote>On Friday Li Hua wrote:\
                      <blockquote class=gmail_quote>When shall I come?</blockquote></div>";
        for (shows, quoted) in [("words", false), ("all", true)] {
            let printed = one(letter, json!({ "shows": shows }));
            assert!(printed.contains("<p>Come at four.</p>"), "{printed}");
            assert_eq!(printed.contains("When shall I come?"), quoted);
            assert!(printed.contains("<h1><bdi>Tea &amp; cake</bdi></h1>"));
            assert!(printed.contains("<bdi>Ada &lt;Lovelace&gt;</bdi></b> ada@margin.example"), "{printed}");
            assert!(printed.contains("To: Li Hua &lt;lihua@letters.example&gt;"));
        }
    }
}
