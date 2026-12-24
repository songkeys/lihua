//! Tells people from machines. Mail says a good deal about itself in its
//! headers; the sender's address fills in the rest. A wrong guess is cheap to
//! set right: the user moves a sender once and it stays moved.

use mail_parser::Message;

use crate::{Kind, Person};

/// Addresses nobody reads at.
const NOT_A_PERSON: [&str; 8] =
    ["noreply", "no-reply", "donotreply", "do-not-reply", "notification", "mailer-daemon", "postmaster", "automated"];

/// Addresses machines use for mail about the reader's own affairs.
const ABOUT_YOU: [&str; 14] = [
    "alert",
    "billing",
    "invoice",
    "receipt",
    "order",
    "shipping",
    "delivery",
    "security",
    "account",
    "payment",
    "booking",
    "reservation",
    "calendar",
    "build",
];

/// Addresses for mail to everyone.
const TO_EVERYONE: [&str; 6] = ["news", "digest", "marketing", "weekly", "updates", "hello"];

const CODE_WORDS: [&str; 14] = [
    "verification code",
    "security code",
    "login code",
    "sign-in code",
    "confirmation code",
    "one-time",
    "passcode",
    "your code",
    "code is",
    "code:",
    "验证码",
    "校验码",
    "动态码",
    "確認コード",
];

pub(crate) fn sort(message: &Message, from: &Person, subject: &str, text: &str) -> (Kind, Option<String>) {
    let headers = message.headers();
    let header = |name: &'static str| {
        headers.get(name).map(|h| String::from_utf8_lossy(h.raw_value()).trim().to_lowercase()).unwrap_or_default()
    };
    let local = from.address.split('@').next().unwrap_or_default();
    let is = |words: &[&str]| words.iter().any(|word| local.contains(word));

    let nobody = is(&NOT_A_PERSON);
    let precedence = header("Precedence");
    let automatic = !matches!(&*header("Auto-Submitted"), "" | "no");
    let unsubscribe = headers.contains("List-Unsubscribe");
    // A list people post to carries people's mail.
    let discussion = !nobody && !matches!(&*header("List-Post"), "" | "no");
    let bulk = !discussion
        && (unsubscribe
            || headers.contains("List-Id")
            || headers.contains("Feedback-ID")
            || matches!(&*precedence, "bulk" | "list" | "junk"));

    let starts_a_thread = message.in_reply_to().is_none();
    let code = if starts_a_thread { find_code(subject, text) } else { None };
    let machine = nobody || automatic || bulk;
    if code.is_some() && (machine || mentions_code(&subject.to_lowercase())) {
        return (Kind::Code, code);
    }
    let kind = if !machine && !is(&ABOUT_YOU) {
        Kind::Person
    } else if unsubscribe && !automatic && !is(&ABOUT_YOU) && (!nobody || is(&TO_EVERYONE)) {
        Kind::Newsletter
    } else {
        Kind::Notice
    };
    (kind, None)
}

fn mentions_code(text: &str) -> bool {
    CODE_WORDS.iter().any(|word| text.contains(word))
}

/// The one-time code a message brings, if that is what it is for.
fn find_code(subject: &str, text: &str) -> Option<String> {
    let lines: Vec<&str> =
        std::iter::once(subject).chain(text.lines().map(str::trim).filter(|l| !l.is_empty())).take(40).collect();
    for (i, line) in lines.iter().enumerate() {
        if !mentions_code(&line.to_lowercase()) {
            continue;
        }
        // On the line that speaks of it, or alone on one of the next few.
        if let Some(code) = line.split_whitespace().find_map(|word| as_code(word, false)) {
            return Some(code);
        }
        if let Some(code) = lines[i + 1..].iter().take(4).find_map(|next| as_code(next, true)) {
            return Some(code);
        }
    }
    None
}

/// `alone` text may be split in groups, as in "482 913" or "KTR-29W".
fn as_code(text: &str, alone: bool) -> Option<String> {
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    // Chinese runs into the digits around it: "验证码为482913，".
    let text = match text.find(|c: char| c.is_ascii_digit()) {
        Some(start) if !text.is_ascii() => {
            let digits = &text[start..];
            &digits[..digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len())]
        }
        _ => text,
    };
    let code: String = if alone { text.chars().filter(|c| !matches!(c, ' ' | '-')).collect() } else { text.to_owned() };
    let digits = code.chars().filter(char::is_ascii_digit).count();
    let is_year = code.len() == 4 && (code.starts_with("19") || code.starts_with("20"));
    let fits = if digits == code.len() {
        (4..=8).contains(&digits) && !is_year
    } else {
        (5..=8).contains(&code.len())
            && (digits > 0 || alone && text.contains('-'))
            && code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    };
    fits.then(|| if alone && text.contains('-') { text.to_owned() } else { code })
}

#[cfg(test)]
mod tests {
    use crate::{Held, Kind, mime};

    fn sort(raw: &str) -> (Kind, Option<String>) {
        let mail = mime::read(raw.replace('\n', "\r\n").as_bytes(), 0, Held::Whole).unwrap();
        (mail.kind, mail.code)
    }

    #[test]
    fn people_and_machines() {
        assert_eq!(sort("From: mei@letters.example\n\nhi").0, Kind::Person);
        assert_eq!(
            sort("From: mei@list.example\nList-Id: <pals.list.example>\nList-Post: <mailto:pals@list.example>\n\nhi").0,
            Kind::Person
        );
        assert_eq!(
            sort("From: notifications@forge.example\nList-Unsubscribe: <https://f.example/u>\n\nhi").0,
            Kind::Notice
        );
        assert_eq!(sort("From: receipts@shop.example\n\nPaid").0, Kind::Notice);
        assert_eq!(sort("From: ada@essays.example\nList-Unsubscribe: <https://e.example/u>\n\nhi").0, Kind::Newsletter);
    }

    #[test]
    fn one_time_codes() {
        let code = |text: &str| sort(&format!("From: noreply@a.example\nSubject: Sign in\n\n{text}")).1;
        assert_eq!(code("Your verification code is 482913.").as_deref(), Some("482913"));
        assert_eq!(code("Enter this verification code:\n\n482 913\n\nIt expires in 2026.").as_deref(), Some("482913"));
        assert_eq!(code("Your login code\n\nKTR-WQN").as_deref(), Some("KTR-WQN"));
        assert_eq!(code("【某某】您的验证码为482913，十分钟内有效。").as_deref(), Some("482913"));
        assert_eq!(code("Order 482913 has shipped."), None);
        assert_eq!(
            sort("From: mei@letters.example\nSubject: door\n\nthe code is 4829 by the way"),
            (Kind::Person, None)
        );
    }
}
