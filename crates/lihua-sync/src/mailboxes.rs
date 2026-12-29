//! What each of the server's mailboxes is for.

use async_imap::imap_proto::NameAttribute;
use base64::{
    Engine as _, alphabet::IMAP_MUTF7, engine::general_purpose::GeneralPurpose, engine::general_purpose::NO_PAD,
};
use lihua_core::{Role, store::ListEntry};

use crate::service::Listed;

/// What some servers put all of the user's own folders under: QQ Mail 其他文件夹,
/// and Proton's bridge this one. Nobody can open either.
const SHELVES: [&str; 2] = ["&UXZO1mWHTvZZOQ-", "Folders"];

/// How names go over the wire where they are not ASCII (RFC 3501, 5.1.3).
const UTF7: GeneralPurpose = GeneralPurpose::new(&IMAP_MUTF7, NO_PAD);

/// What servers call their mailboxes when they do not say what they are for
/// (RFC 6154). Other scripts are in modified UTF-7, as they go over the wire.
const NAMES: [(Role, &[&str]); 5] = [
    (
        Role::Archive,
        &[
            "Archive",
            "Archives",
            "Archived",
            "Archiv",
            "&X1JoYw-",         // 归档
            "&W1hoYw-",         // 存档
            "&BBAEQARFBDgEMg-", // Архив
            "&MKIw,DCrMKQw1g-", // アーカイブ
        ],
    ),
    (
        Role::Sent,
        &[
            "Sent",
            "Sent Messages",
            "Sent Items",
            "Sent Mail",
            "Gesendet",
            "Gesendete Objekte",
            "&XfJT0ZAB-",                         // 已发送
            "&XfJT0ZABkK5O9g-",                   // 已发送邮件
            "&BB4EQgQ,BEAEMAQyBDsENQQ9BD0ESwQ1-", // Отправленные
            "&kAFP4W4IMH8-",                      // 送信済み
        ],
    ),
    (
        Role::Drafts,
        &[
            "Drafts",
            "Draft",
            "Entw&APw-rfe",               // Entwürfe
            "&g0l6P3ux-",                 // 草稿箱
            "&g0l6Pw-",                   // 草稿
            "&BCcENQRABD0EPgQyBDgEOgQ4-", // Черновики
            "&Tgtm+DBN-",                 // 下書き
        ],
    ),
    (
        Role::Spam,
        &[
            "Junk",
            "Spam",
            "Junk Email",
            "Junk E-mail",
            "Bulk Mail",
            "Bulk",
            "Spamverdacht",
            "&V4NXPpCuTvY-",    // 垃圾邮件
            "&V4NXPnux-",       // 垃圾箱
            "&BCEEPwQwBDw-",    // Спам
            "&j,dg0TDhMPww6w-", // 迷惑メール
        ],
    ),
    (
        Role::Trash,
        &[
            "Trash",
            "Deleted Messages",
            "Deleted Items",
            "Bin",
            "Papierkorb",
            "Gel&APY-scht",               // Gelöscht
            "&XfJSIJZk-",                 // 已删除
            "&XfJSIJZkkK5O9g-",           // 已删除邮件
            "&BCMENAQwBDsENQQ9BD0ESwQ1-", // Удаленные
            "&MLQw33ux-",                 // ゴミ箱
        ],
    ),
];

/// Every mailbox that can be opened with what it is for. Each role is given
/// once: to the mailbox the server names, or to the first with a known name.
/// What is left are the user's own folders, but for views of other mailboxes.
pub fn entries(listed: &[Listed], gmail: bool) -> Vec<ListEntry> {
    let mut found: Vec<(&Listed, Role)> = vec![];
    for mailbox in listed.iter().filter(|m| can_be_opened(m)) {
        let role = declared(mailbox, gmail).filter(|role| found.iter().all(|(_, taken)| taken != role));
        found.push((mailbox, role.unwrap_or(Role::Other)));
    }
    for (role, names) in NAMES {
        if found.iter().any(|(_, taken)| *taken == role) {
            continue;
        }
        let known = names.iter().find_map(|name| {
            let called = |mailbox| own_name(mailbox, listed).eq_ignore_ascii_case(name);
            found.iter().position(|(mailbox, taken)| *taken == Role::Other && called(mailbox))
        });
        if let Some(i) = known {
            found[i].1 = role;
        }
    }
    let entry = |(mailbox, role): (&Listed, Role)| {
        let folder = (role == Role::Other && !is_view(mailbox)).then(|| folder_name(mailbox, listed));
        ListEntry { name: mailbox.name.clone(), role, folder }
    };
    let mut entries: Vec<_> = found.into_iter().map(entry).collect();
    if entries.iter().all(|entry| entry.role != Role::Inbox) {
        // It is always there, listed or not.
        entries.push(ListEntry { name: "INBOX".to_owned(), role: Role::Inbox, folder: None });
    }
    entries
}

/// Whether a mailbox shows what is in others: all mail, starred mail, or what
/// Gmail takes to be important.
fn is_view(mailbox: &Listed) -> bool {
    mailbox.attributes.iter().any(|attribute| match attribute {
        NameAttribute::All | NameAttribute::Flagged => true,
        NameAttribute::Extension(name) => name.eq_ignore_ascii_case("\\Important"),
        _ => false,
    })
}

/// What the user calls a folder: with those that it is in, but without what the
/// server puts all of them under.
fn folder_name(mailbox: &Listed, listed: &[Listed]) -> String {
    let (_, name) = parted(mailbox, listed);
    let parts = match mailbox.delimiter.as_deref() {
        Some(delimiter) if !delimiter.is_empty() => name.split(delimiter).map(readable).collect(),
        _ => vec![readable(name)],
    };
    parts.join("/")
}

/// The name of a folder in two: what of it is only the server's, and the rest.
fn parted<'a>(mailbox: &'a Listed, listed: &[Listed]) -> (&'a str, &'a str) {
    let is_shelf = |parent| is_inbox(parent) || shelf(listed) == Some(parent);
    let name = split(mailbox).filter(|(parent, _)| is_shelf(parent)).map_or(&*mailbox.name, |(_, name)| name);
    mailbox.name.split_at(mailbox.name.len() - name.len())
}

fn shelf(listed: &[Listed]) -> Option<&'static str> {
    SHELVES.into_iter().find(|shelf| listed.iter().any(|m| m.name == *shelf && !can_be_opened(m)))
}

/// Where to make a folder that the user calls this, by its name on the wire, and
/// where else if the server refuses that. `None` if it would read the name in
/// another way.
pub fn places(folder: &str, listed: &[Listed]) -> Option<(String, Option<String>)> {
    let name = coded(folder, listed.iter().find_map(|m| m.delimiter.as_deref()))?;
    if let Some(shelf) = shelf(listed) {
        return Some((format!("{shelf}/{name}"), Some(name)));
    }
    let is_under = |m: &Listed| is_inbox(&m.name) || split(m).is_some_and(|(parent, _)| is_inbox(parent));
    let under = listed.iter().all(is_under).then(|| under_inbox(&name, listed));
    Some((name, under))
}

/// What a folder is to be called on the wire for the user to call it `folder`.
pub fn renamed(name: &str, folder: &str, listed: &[Listed]) -> Option<String> {
    let mailbox = listed.iter().find(|m| m.name == name)?;
    Some(format!("{}{}", parted(mailbox, listed).0, coded(folder, mailbox.delimiter.as_deref())?))
}

/// What the user calls a folder, as it goes over the wire: the opposite of what
/// [`folder_name`] does. `None` if what parts the names there is in one of them.
fn coded(folder: &str, delimiter: Option<&str>) -> Option<String> {
    let part = |part: &str| {
        let chars: Vec<char> = part.chars().collect();
        let is_plain = |c: &char| matches!(c, ' '..='~');
        let runs = chars.chunk_by(|a, b| is_plain(a) == is_plain(b)).map(|run| {
            let run: String = run.iter().collect();
            if run.starts_with(|c| is_plain(&c)) {
                return run.replace('\\', r"\\").replace('"', "\\\"").replace('&', "&-");
            }
            let bytes: Vec<u8> = run.encode_utf16().flat_map(u16::to_be_bytes).collect();
            format!("&{}-", UTF7.encode(bytes))
        });
        runs.collect::<String>()
    };
    match delimiter {
        None | Some("") => Some(part(folder)),
        Some(delimiter) if delimiter != "/" && folder.contains(delimiter) => None,
        Some(delimiter) => Some(folder.split('/').map(part).collect::<Vec<_>>().join(delimiter)),
    }
}

/// Reads a name as it goes over the wire.
fn readable(name: &str) -> String {
    let name = name.replace("\\\"", "\"").replace(r"\\", r"\");
    let mut parts = name.split('&');
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (code, rest) = part.split_once('-').unwrap_or((part, ""));
        let bytes = UTF7.decode(code).unwrap_or_default();
        let units = bytes.as_chunks().0.iter().map(|unit| u16::from_be_bytes(*unit));
        text.extend(char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
        if code.is_empty() {
            text.push('&');
        }
        text.push_str(rest);
    }
    text
}

fn can_be_opened(mailbox: &Listed) -> bool {
    !mailbox.attributes.iter().any(|attribute| match attribute {
        NameAttribute::NoSelect => true,
        NameAttribute::Extension(name) => name.eq_ignore_ascii_case("\\NonExistent"),
        _ => false,
    })
}

fn is_inbox(name: &str) -> bool {
    name.eq_ignore_ascii_case("INBOX")
}

fn declared(mailbox: &Listed, gmail: bool) -> Option<Role> {
    if is_inbox(&mailbox.name) {
        return Some(Role::Inbox);
    }
    mailbox.attributes.iter().find_map(|attribute| match attribute {
        NameAttribute::Archive => Some(Role::Archive),
        // Archived is what Gmail calls mail that is nowhere but in All Mail.
        // Elsewhere \All is a view of everything, not a place to put mail.
        NameAttribute::All if gmail => Some(Role::Archive),
        NameAttribute::Sent => Some(Role::Sent),
        NameAttribute::Drafts => Some(Role::Drafts),
        NameAttribute::Junk => Some(Role::Spam),
        NameAttribute::Trash => Some(Role::Trash),
        _ => None,
    })
}

/// A mailbox that is in another one: that one's name, and its own.
fn split(mailbox: &Listed) -> Option<(&str, &str)> {
    mailbox.name.split_once(mailbox.delimiter.as_deref().filter(|delimiter| !delimiter.is_empty())?)
}

/// The name without what some servers put all mailboxes under: INBOX, or one
/// that is only there for that. On QQ Mail those of the user are in 其他文件夹.
fn own_name<'a>(mailbox: &'a Listed, listed: &[Listed]) -> &'a str {
    let is_shelf = |name: &str| is_inbox(name) || listed.iter().any(|m| m.name == name && !can_be_opened(m));
    split(mailbox).filter(|(parent, _)| is_shelf(parent)).map_or(&mailbox.name, |(_, name)| name)
}

/// What to call a mailbox the server has none for, and its attribute.
pub fn new(role: Role) -> (&'static str, &'static str) {
    match role {
        Role::Sent => ("Sent", "\\Sent"),
        Role::Drafts => ("Drafts", "\\Drafts"),
        Role::Spam => ("Junk", "\\Junk"),
        Role::Trash => ("Trash", "\\Trash"),
        _ => ("Archive", "\\Archive"),
    }
}

/// The name for the same mailbox under INBOX, where some servers want them all.
pub fn under_inbox(name: &str, listed: &[Listed]) -> String {
    let inbox = listed.iter().find(|m| is_inbox(&m.name));
    let delimiter = inbox.and_then(|m| m.delimiter.as_deref()).unwrap_or(".");
    format!("INBOX{delimiter}{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(mailboxes: &[(&str, &[NameAttribute<'static>])]) -> Vec<Listed> {
        let delimiter = if mailboxes.iter().any(|(name, _)| name.contains('.')) { "." } else { "/" };
        let listed = |(name, attributes): &(&str, &[NameAttribute<'static>])| Listed {
            name: (*name).to_owned(),
            delimiter: Some(delimiter.to_owned()),
            attributes: attributes.to_vec(),
            status: None,
        };
        mailboxes.iter().map(listed).collect()
    }

    fn of(role: Role, entries: &[ListEntry]) -> Vec<&str> {
        entries.iter().filter(|entry| entry.role == role).map(|entry| &*entry.name).collect()
    }

    fn folders(entries: &[ListEntry]) -> Vec<&str> {
        entries.iter().filter_map(|entry| entry.folder.as_deref()).collect()
    }

    #[test]
    fn gmail_archives_into_all_mail() {
        let found = listed(&[
            ("INBOX", &[]),
            ("[Gmail]", &[NameAttribute::NoSelect]),
            ("[Gmail]/&YkBnCZCuTvY-", &[NameAttribute::All]),
            ("[Gmail]/&XfJT0ZABkK5O9g-", &[NameAttribute::Sent]),
            ("[Gmail]/&XfJmH2gH-", &[NameAttribute::Flagged]),
            ("[Gmail]/Important", &[NameAttribute::Extension("\\Important".into())]),
            ("Archive", &[]),
            ("Clients", &[NameAttribute::NoSelect]),
            ("Clients/M&APw-ller &- Co", &[]),
        ]);
        let entries = entries(&found, true);
        assert_eq!(of(Role::Archive, &entries), ["[Gmail]/&YkBnCZCuTvY-"]);
        assert_eq!(of(Role::Sent, &entries), ["[Gmail]/&XfJT0ZABkK5O9g-"]);
        assert_eq!(folders(&entries), ["Archive", "Clients/Müller & Co"], "the user's own labels, and no [Gmail]");
    }

    #[test]
    fn knows_mailboxes_by_name() {
        // As QQ and 163 list theirs.
        let qq = [("Sent Messages", &[] as &[_]), ("Deleted Messages", &[]), ("Junk", &[]), ("INBOX", &[])];
        let qq = entries(&listed(&qq), false);
        assert_eq!(of(Role::Sent, &qq), ["Sent Messages"]);
        assert_eq!((of(Role::Trash, &qq), of(Role::Spam, &qq)), (vec!["Deleted Messages"], vec!["Junk"]));
        // Folders of the user's own are in one that is only there for that.
        let own = [
            ("INBOX", &[] as &[_]),
            ("&UXZO1mWHTvZZOQ-", &[NameAttribute::NoSelect]),
            ("&UXZO1mWHTvZZOQ-/Archive", &[]),
            ("&UXZO1mWHTvZZOQ-/Pens/Sent", &[]),
            ("&UXZO1mWHTvZZOQ-/&U9F5aA-", &[]),
        ];
        let own = entries(&listed(&own), false);
        assert_eq!(of(Role::Archive, &own), ["&UXZO1mWHTvZZOQ-/Archive"]);
        assert_eq!(of(Role::Sent, &own), Vec::<&str>::new());
        assert_eq!(folders(&own), ["Pens/Sent", "发票"]);
        let netease = entries(&listed(&[("INBOX", &[]), ("&XfJT0ZAB-", &[]), ("&V4NXPpCuTvY-", &[])]), false);
        assert_eq!((of(Role::Sent, &netease), of(Role::Spam, &netease)), (vec!["&XfJT0ZAB-"], vec!["&V4NXPpCuTvY-"]));
    }

    #[test]
    fn mailboxes_may_all_be_under_inbox() {
        let nested = listed(&[("INBOX", &[]), ("INBOX.Sent", &[]), ("INBOX.Trash", &[]), ("INBOX.Pens.Ink", &[])]);
        let found = entries(&nested, false);
        assert_eq!((of(Role::Sent, &found), folders(&found)), (vec!["INBOX.Sent"], vec!["Pens/Ink"]));
        assert_eq!(under_inbox("Archive", &nested), "INBOX.Archive");
        assert_eq!(under_inbox("Archive", &nested[1..]), "INBOX.Archive");
        assert_eq!(under_inbox("Archive", &listed(&[("INBOX", &[])])), "INBOX/Archive");
    }

    #[test]
    fn a_new_folder_goes_where_the_server_wants_it() {
        const OPEN: &[NameAttribute<'static>] = &[];
        const CLOSED: &[NameAttribute<'static>] = &[NameAttribute::NoSelect];
        let inbox = ("INBOX", OPEN);
        let place = |folder: &str, mailboxes: &[_]| -> Vec<String> {
            let places = places(folder, &listed(mailboxes));
            places.map_or(vec![], |(name, other)| [name].into_iter().chain(other).collect())
        };

        // Wherever the user says, as long as the server has no shelf for them.
        let usual = [inbox, ("Sent", OPEN), ("Clients", CLOSED), ("Clients/Pens", OPEN)];
        assert_eq!(folders(&entries(&listed(&usual), false)), ["Clients/Pens"]);
        assert_eq!(place("Pens/发票 & \"Ink\"", &usual), [r#"Pens/&U9F5aA- &- \"Ink\""#]);
        assert_eq!(place("发票", &[inbox, ("&UXZO1mWHTvZZOQ-", CLOSED)]), ["&UXZO1mWHTvZZOQ-/&U9F5aA-", "&U9F5aA-"]);
        assert_eq!(place("Ink", &[inbox, ("Folders", CLOSED), ("Labels", CLOSED)]), ["Folders/Ink", "Ink"]);
        let nested = [inbox, ("INBOX.Sent", OPEN)];
        assert_eq!(place("Ink/Red", &nested), ["Ink.Red", "INBOX.Ink.Red"]);
        assert_eq!(place("lihua.example", &nested), Vec::<String>::new());

        // Whatever it is called, it stays there.
        let qq = listed(&[inbox, ("&UXZO1mWHTvZZOQ-", CLOSED), ("&UXZO1mWHTvZZOQ-/Pens/Ink", OPEN)]);
        let to = renamed("&UXZO1mWHTvZZOQ-/Pens/Ink", "Pens/墨水", &qq);
        assert_eq!(to.as_deref(), Some("&UXZO1mWHTvZZOQ-/Pens/&WKhsNA-"));
        assert_eq!(readable(&coded("墨水 &\\ 😀", Some("/")).unwrap()), "墨水 &\\ 😀");
    }
}
