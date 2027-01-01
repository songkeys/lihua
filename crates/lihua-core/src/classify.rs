//! Tells people from machines, and of what machines send, what concerns the
//! reader from what goes to everyone. The header says how a letter was sent,
//! and the subject and the sender's address what it is about. A wrong guess is
//! cheap to set right: the user moves a sender once and it stays moved.

use mail_parser::Message;

use crate::{Kind, Person};

/// Addresses nobody reads at, however they are put together.
const NOT_A_PERSON: [&str; 4] = ["noreply", "donotreply", "notification", "automated"];

/// Who sends back what cannot be delivered.
const POST_OFFICE: [&str; 2] = ["mailerdaemon", "postmaster"];

/// What the services that send mail for others put into every letter.
const SENT_FOR_OTHERS: [&str; 6] =
    ["X-SES-Outgoing", "X-SG-EID", "X-Mailgun-Sid", "X-MSFBL", "X-PM-Message-Id", "X-MC-User"];

/// Words in addresses that machines use for mail about the reader's own affairs.
const CONCERNING_YOU: [&str; 18] = [
    "account",
    "alert",
    "billing",
    "booking",
    "confirm",
    "confirmation",
    "delivery",
    "invoice",
    "notice",
    "notification",
    "notify",
    "order",
    "payment",
    "receipt",
    "reservation",
    "security",
    "shipping",
    "statement",
];

/// Words in addresses for mail to everyone.
const TO_EVERYONE: [&str; 7] = ["campaign", "digest", "marketing", "news", "newsletter", "offer", "promo"];

/// Names of the part of a company's domain that only its machines write from.
const FOR_MACHINES: [&str; 4] = ["email", "mailer", "message", "update"];

/// Where people have addresses, from which they may send in the name of another.
const MAIL_SERVICES: &[&str] = &[
    "126.com",
    "139.com",
    "163.com",
    "189.cn",
    "aol.com",
    "comcast.net",
    "daum.net",
    "fastmail.com",
    "fastmail.fm",
    "foxmail.com",
    "free.fr",
    "gmail.com",
    "gmx.at",
    "gmx.ch",
    "gmx.com",
    "gmx.de",
    "gmx.net",
    "googlemail.com",
    "hanmail.net",
    "hey.com",
    "hotmail.co.uk",
    "hotmail.com",
    "hotmail.de",
    "hotmail.es",
    "hotmail.fr",
    "hotmail.it",
    "icloud.com",
    "laposte.net",
    "libero.it",
    "live.cn",
    "live.co.uk",
    "live.com",
    "live.fr",
    "live.nl",
    "mac.com",
    "mail.com",
    "mail.ru",
    "me.com",
    "msn.com",
    "naver.com",
    "orange.fr",
    "outlook.com",
    "pm.me",
    "proton.me",
    "protonmail.com",
    "qq.com",
    "rediffmail.com",
    "rocketmail.com",
    "sina.cn",
    "sina.com",
    "sohu.com",
    "t-online.de",
    "tuta.com",
    "tutanota.com",
    "uol.com.br",
    "wanadoo.fr",
    "web.de",
    "wo.cn",
    "yahoo.ca",
    "yahoo.co.in",
    "yahoo.co.jp",
    "yahoo.co.uk",
    "yahoo.com",
    "yahoo.com.au",
    "yahoo.com.br",
    "yahoo.com.hk",
    "yahoo.com.mx",
    "yahoo.com.sg",
    "yahoo.com.tw",
    "yahoo.de",
    "yahoo.es",
    "yahoo.fr",
    "yahoo.it",
    "yandex.com",
    "yandex.ru",
    "yeah.net",
    "ymail.com",
];

/// Words in the subject of a letter that says what happened to something of
/// the reader's, or what they have to do. Each stands for all that begin with
/// it, but for one with a space at its end.
const HAPPENED: [&str; 56] = [
    "account",
    "alert",
    "approv",
    "bill ",
    "booking",
    "cancel",
    "confirm",
    "deliver",
    "earned",
    "invoice",
    "joined",
    "login",
    "mention",
    "notice",
    "order",
    "password",
    "payment",
    "purchase",
    "receipt",
    "received",
    "refund",
    "reservation",
    "shared",
    "ship",
    "sign in",
    "statement",
    "submitted",
    "subscription",
    "summary",
    "transaction",
    "transfer",
    "trial",
    "updated",
    "usage",
    "verif",
    "通知",
    "账单",
    "帳單",
    "账户",
    "订单",
    "訂單",
    "收据",
    "收據",
    "发票",
    "發票",
    "付款",
    "转账",
    "轉賬",
    "退款",
    "验证",
    "驗證",
    "包裹",
    "快递",
    "快遞",
    "发货",
    "發貨",
];

/// Words in the subject of a letter that has something to sell or to tell.
const SELLS: [&str; 23] = [
    "% off",
    "christmas",
    "deal",
    "discount",
    "enjoy",
    "exclusive",
    "free ",
    "gift",
    "guide",
    "holiday",
    "introducing",
    "last chance",
    "offer",
    "sale",
    "save ",
    "webinar",
    "weekly",
    "优惠",
    "優惠",
    "限时",
    "限時",
    "上线",
    "🎁",
];

const CODE_WORDS: [&str; 16] = [
    "verification code",
    "security code",
    "login code",
    "sign-in code",
    "confirmation code",
    "one-time",
    "one time pass",
    "passcode",
    "your code",
    "code is",
    "code:",
    "验证码",
    "驗證碼",
    "校验码",
    "动态码",
    "確認コード",
];

/// What else has a code, which nobody signs in with.
const OTHER_CODES: [&str; 7] = ["area", "coupon", "discount", "post", "postal", "promo", "zip"];

/// What a letter is, and the one-time code it brings.
pub(crate) struct Sorted {
    pub kind: Kind,
    pub code: Option<String>,
    /// Whether nothing in the letter says that a machine sent it, and only the
    /// addresses look like that.
    pub guessed: bool,
}

pub(crate) fn sort(message: &Message, from: &Person, subject: &str, text: &str) -> Sorted {
    let headers = message.headers();
    let header = |name: &'static str| {
        headers.get(name).map(|h| String::from_utf8_lossy(h.raw_value()).trim().to_lowercase()).unwrap_or_default()
    };
    let (local, domain) = from.address.split_once('@').unwrap_or((&from.address, ""));
    let bare: String = local.chars().filter(|c| c.is_alphanumeric()).collect();

    let report = message.content_type().filter(|kind| kind.subtype().is_some_and(|s| s.eq_ignore_ascii_case("report")));
    let report = report.and_then(|kind| kind.attribute("report-type"));
    if POST_OFFICE.contains(&&*bare) || report.is_some_and(|about| about.eq_ignore_ascii_case("delivery-status")) {
        return Sorted { kind: Kind::Returned, code: None, guessed: false };
    }

    let nobody = NOT_A_PERSON.iter().any(|name| bare.contains(name));
    let automatic = !matches!(&*header("Auto-Submitted"), "" | "no");
    let unsubscribe = headers.contains("List-Unsubscribe");
    let bulk = unsubscribe || headers.contains("List-Id") || matches!(&*header("Precedence"), "bulk" | "list" | "junk");
    // A list people post to carries people's mail.
    let discussion = !nobody && header("List-Post").contains("mailto:");
    let for_others = SENT_FOR_OTHERS.iter().any(|name| headers.contains(*name));
    let by_program = for_others || is_for_a_program(&header("Return-Path"), &from.address);

    let branch = branch(domain);
    let yours = is_called(local, &CONCERNING_YOU) || is_called(branch, &CONCERNING_YOU);
    let everyone = is_called(local, &TO_EVERYONE) || is_called(branch, &TO_EVERYONE);
    // Whoever answers is somebody, whatever the address is called.
    let starts_a_thread = message.in_reply_to().is_none();
    let office = starts_a_thread && (yours || everyone || is_called(branch, &FOR_MACHINES));
    let machine = nobody || automatic || !discussion && (bulk || by_program || office);
    let guessed = machine && !(nobody || automatic || bulk);

    let to_everyone = i32::from(unsubscribe) + 3 * i32::from(everyone) + 2 * i32::from(speaks_of(subject, &SELLS));
    let to_you = 2 * i32::from(yours) + 2 * i32::from(speaks_of(subject, &HAPPENED));
    let kind = match machine {
        false => Kind::Person,
        true if to_everyone > to_you => Kind::Newsletter,
        true => Kind::Notice,
    };
    // Shops have codes too, and people mention them.
    if starts_a_thread && (kind == Kind::Notice || mentions_code(&subject.to_lowercase())) {
        let code = find_code(subject, text);
        return Sorted { kind: if code.is_some() { Kind::Code } else { kind }, code, guessed };
    }
    Sorted { kind, code: None, guessed }
}

/// Whether it is a program that hears of a letter that cannot be delivered:
/// people want to know that themselves. `envelope` is the address it was sent
/// from on its way, which forwarding may have wrapped or replaced.
fn is_for_a_program(envelope: &str, sender: &str) -> bool {
    let envelope = envelope.trim_matches(['<', '>']);
    // Microsoft writes the forwarding mailbox before it, or `bounces` and leaves the sender out.
    let wrapped = envelope.strip_prefix("srs0=").or_else(|| Some(envelope.split_once("+srs=")?.1));
    let unwrapped = wrapped.and_then(|rest| {
        let (domain, local) = rest.splitn(3, '=').nth(2)?.split_once('=')?;
        Some(format!("{}@{domain}", local.rsplit_once('@')?.0))
    });
    let envelope = unwrapped.as_deref().unwrap_or(envelope);
    let forwarded = ["srs1=", "cfbounces+"].iter().any(|start| envelope.starts_with(start))
        || ["+caf_=", "+srs="].iter().any(|sign| envelope.contains(sign));
    if forwarded || envelope.ends_with(sender) {
        return false;
    }
    // Either it says so, or it is a number for this one letter.
    let (local, domain) = envelope.split_once('@').unwrap_or((envelope, ""));
    let digits = local.chars().filter(char::is_ascii_digit).count();
    ["bounce", "return", "noreply", "no-reply", "undeliver", "postmaster"].iter().any(|sign| local.contains(sign))
        || local.contains('=') && !local.starts_with("prvs=")
        || local.len() >= 20 && digits >= 6 && !MAIL_SERVICES.contains(&domain)
}

/// The domain of the company, or whoever else has one, that an address is at,
/// unless anybody can have an address there.
pub(crate) fn company(address: &str) -> Option<&str> {
    let (_, host) = address.rsplit_once('@')?;
    psl::domain_str(host).filter(|domain| !MAIL_SERVICES.contains(domain))
}

/// What stands before a company's own domain: `news` of `news.shop.example`,
/// and nothing of `news.com.au`. At a university people have such addresses.
fn branch(domain: &str) -> &str {
    let of_a_university = domain.split('.').any(|label| matches!(label, "edu" | "ac"));
    let own = psl::domain_str(domain).unwrap_or(domain);
    let before = domain.strip_suffix(own).filter(|_| !of_a_university).unwrap_or_default();
    before.split('.').next().unwrap_or_default()
}

/// Whether a part of an address has one of these words in it, by itself or for
/// many: `orders-de`, but not `bordera`.
fn is_called(part: &str, names: &[&str]) -> bool {
    let mut words = part.split(|c: char| !c.is_alphabetic()).map(|word| (word, word.strip_suffix('s')));
    words.any(|(word, one)| names.iter().any(|name| *name == word || Some(*name) == one))
}

/// Whether a line has a word that begins with one of `names`. Chinese has no
/// spaces, so there it may be anywhere.
fn speaks_of(line: &str, names: &[&str]) -> bool {
    let line = line.to_lowercase();
    let words = line.split(|c: char| c.is_ascii() && !c.is_alphabetic() && c != '%').filter(|word| !word.is_empty());
    let line = words.fold(" ".to_owned(), |line, word| line + word + " ");
    names.iter().any(|name| match name.is_ascii() {
        true => line.match_indices(name).any(|(at, _)| line[..at].ends_with(' ')),
        false => line.contains(name),
    })
}

/// Whether a line speaks of a code to sign in with.
fn mentions_code(line: &str) -> bool {
    let other = |before: &str| OTHER_CODES.iter().any(|name| before.trim_end().ends_with(name));
    CODE_WORDS.iter().any(|word| line.match_indices(word).any(|(at, _)| !other(&line[..at])))
        || line.split(|c: char| !c.is_ascii_alphabetic()).any(|word| word == "otp")
}

/// The one-time code a message brings, if that is what it is for. It stands
/// near the top then.
fn find_code(subject: &str, text: &str) -> Option<String> {
    let said = |line: &str| line.split_whitespace().filter(|word| !word.contains("://")).collect::<Vec<_>>().join(" ");
    let lines = std::iter::once(subject).chain(text.lines()).map(said).filter(|line| !line.is_empty());
    let lines: Vec<String> = lines.take(12).collect();
    lines.iter().enumerate().find_map(|(i, line)| {
        let lower = line.to_lowercase();
        let named = mentions_code(&lower);
        // On the line that speaks of it, or alone on one of the next few.
        let beside = || line.split(' ').find_map(|word| as_code(word, false));
        let below = || lines[i + 1..].iter().take(4).find_map(|next| as_code(next, true));
        named.then(beside).flatten().or_else(|| (named || lower.contains("verif")).then(below).flatten())
    })
}

/// `alone` text may be split in groups, as in "482 913" or "KTR-29W".
fn as_code(text: &str, alone: bool) -> Option<String> {
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    // Chinese runs into the digits around it: "验证码为482913，".
    let text = match text.find(|c: char| c.is_ascii_digit()) {
        Some(start) if !alone && !text.is_ascii() => {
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
        assert_eq!(sort("From: ada@essays.example\nList-Unsubscribe: <https://e.example/u>\n\nhi").0, Kind::Newsletter);
    }

    #[test]
    fn who_hears_of_a_failure_tells_a_person_from_a_program() {
        let kind = |headers: &str| sort(&format!("From: mei@letters.example\n{headers}\n\nhi")).0;
        for headers in [
            // Several providers put these on every letter their people write.
            "Return-Path: <mei@letters.example>\nFeedback-ID: webmail:letters.example:1",
            "Return-Path: <SRS0=a1b2=TT=letters.example=mei@forwards.example>",
            "Return-Path: <hua+SRS=a1b2c=TT=letters.example=mei@forwards.example>",
            "Return-Path: <bounces+SRS=a1b2c=TT@forwards.example>",
            "Return-Path: <pal+caf_=me=home.example@forwards.example>",
            // She sends through a mail service in the name of her own domain.
            "Return-Path: <meimeiwritesletters19881023@gmail.com>",
        ] {
            assert_eq!(kind(headers), Kind::Person, "{headers}");
        }
        for headers in [
            "Return-Path: <bounces+123-me=home.example@sender.example>",
            "Return-Path: <SRS0=a1b2=TT=sender.example=bounces+123@forwards.example>",
            "Return-Path: <hua+SRS=a1b2c=TT=sender.example=bounces+123@forwards.example>",
            "Return-Path: <0100018f3c2b7a4e-4d1c@sender.example>",
            "Auto-Submitted: auto-replied",
        ] {
            assert_eq!(kind(headers), Kind::Notice, "{headers}");
        }
    }

    #[test]
    fn what_concerns_you_and_what_goes_to_everyone() {
        let kind = |from: &str, subject: &str| {
            sort(&format!("From: {from}\nSubject: {subject}\nList-Unsubscribe: <https://s.example/u>\n\nhi")).0
        };
        assert_eq!(kind("hello@shop.example", "Your receipt from Shop"), Kind::Notice);
        assert_eq!(kind("hello@shop.example", "您的订单已发货"), Kind::Notice);
        assert_eq!(kind("hello@shop.example", "您的电子发票"), Kind::Notice);
        assert_eq!(kind("hello@shop.example", "Last chance: 30% off"), Kind::Newsletter);
        assert_eq!(kind("hello@news.shop.example", "Your order of the day"), Kind::Newsletter);
    }

    #[test]
    fn an_address_is_read_word_by_word() {
        let kind = |address: &str| sort(&format!("From: {address}\n\nPaid")).0;
        for address in ["receipts@shop.example", "auto-confirm@shop.example", "do_not_reply@shop.example"] {
            assert_eq!(kind(address), Kind::Notice, "{address}");
        }
        for address in
            ["bordera@shop.example", "accountant.lin@shop.example", "jane.doe@news.com.au", "ion@info.college.example"]
        {
            assert_eq!(kind(address), Kind::Person, "{address}");
        }
        // The shop's owner answers from the shop's address.
        assert_eq!(sort("From: orders@pens.example\nIn-Reply-To: <1@home.example>\n\nYes, in blue").0, Kind::Person);
    }

    #[test]
    fn what_cannot_be_delivered_comes_back() {
        assert_eq!(sort("From: MAILER-DAEMON@mx.example\nSubject: Undelivered\n\nUnknown user").0, Kind::Returned);
        let report = |about: &str| {
            sort(&format!(
                "From: exchange@corp.example\nContent-Type: multipart/report; report-type={about}; boundary=x\n\n--x\n\nno\n--x--\n"
            ))
        };
        assert_eq!(report("delivery-status").0, Kind::Returned);
        assert_eq!(report("disposition-notification").0, Kind::Person);
    }

    #[test]
    fn one_time_codes() {
        let code = |text: &str| sort(&format!("From: noreply@a.example\nSubject: Sign in\n\n{text}")).1;
        assert_eq!(code("Your verification code is 482913.").as_deref(), Some("482913"));
        assert_eq!(code("Enter this verification code:\n\n482 913\n\nIt expires in 2026.").as_deref(), Some("482913"));
        assert_eq!(code("Your login code\n\nKTR-WQN").as_deref(), Some("KTR-WQN"));
        assert_eq!(code("【某某】您的验证码为482913，十分钟内有效。").as_deref(), Some("482913"));
        assert_eq!(code("Verify your email\n\n482913\n\nThanks").as_deref(), Some("482913"));
        assert_eq!(code("Order 482913 has shipped."), None);
        assert_eq!(code("Never tell anyone your code: https://a.example/help?id=50470298"), None);
        assert_eq!(code("您的OTP是482913，请勿告诉他人").as_deref(), Some("482913"));
        for other in
            ["Zip code: 94107", "Postcode: 48291", "Happy Hotpot, booking 48291377", "Footprint of trip 4829: small"]
        {
            assert_eq!(code(other), None, "{other}");
        }
        assert_eq!(
            sort("From: mei@letters.example\nSubject: door\n\nthe code is 4829 by the way"),
            (Kind::Person, None)
        );
        // A shop's code is not one to sign in with.
        assert_eq!(
            sort("From: hello@news.shop.example\nSubject: 30% off\n\nYour code: SAVE30"),
            (Kind::Newsletter, None)
        );
    }
}
