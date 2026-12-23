//! What each of the server's mailboxes is for.

use async_imap::imap_proto::NameAttribute;
use lihua_core::Role;

use crate::imap::Listed;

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
pub fn roles(listed: &[Listed], gmail: bool) -> Vec<(String, Role)> {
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
    let mut roles: Vec<_> = found.into_iter().map(|(mailbox, role)| (mailbox.name.clone(), role)).collect();
    if roles.iter().all(|(_, role)| *role != Role::Inbox) {
        // It is always there, listed or not.
        roles.push(("INBOX".to_owned(), Role::Inbox));
    }
    roles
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
        let listed = |(name, attributes): &(&str, &[NameAttribute<'static>])| Listed {
            name: (*name).to_owned(),
            delimiter: Some(if name.contains('.') { "." } else { "/" }.to_owned()),
            attributes: attributes.to_vec(),
        };
        mailboxes.iter().map(listed).collect()
    }

    fn of(role: Role, roles: &[(String, Role)]) -> Vec<&str> {
        roles.iter().filter(|(_, r)| *r == role).map(|(name, _)| &**name).collect()
    }

    #[test]
    fn gmail_archives_into_all_mail() {
        let found = listed(&[
            ("INBOX", &[]),
            ("[Gmail]", &[NameAttribute::NoSelect]),
            ("[Gmail]/&YkBnCZCuTvY-", &[NameAttribute::All]),
            ("[Gmail]/&XfJT0ZABkK5O9g-", &[NameAttribute::Sent]),
            ("Archive", &[]),
        ]);
        let roles = roles(&found, true);
        assert_eq!(of(Role::Archive, &roles), ["[Gmail]/&YkBnCZCuTvY-"]);
        assert_eq!(of(Role::Sent, &roles), ["[Gmail]/&XfJT0ZABkK5O9g-"]);
        assert_eq!(of(Role::Other, &roles), ["Archive"], "the user's own label, and no [Gmail]");
    }

    #[test]
    fn knows_mailboxes_by_name() {
        // As QQ and 163 list theirs.
        let qq =
            roles(&listed(&[("Sent Messages", &[]), ("Deleted Messages", &[]), ("Junk", &[]), ("INBOX", &[])]), false);
        assert_eq!(of(Role::Sent, &qq), ["Sent Messages"]);
        assert_eq!((of(Role::Trash, &qq), of(Role::Spam, &qq)), (vec!["Deleted Messages"], vec!["Junk"]));
        // Folders of the user's own are in one that is only there for that.
        let own = [
            ("INBOX", &[] as &[_]),
            ("&UXZO1mWHTvZZOQ-", &[NameAttribute::NoSelect]),
            ("&UXZO1mWHTvZZOQ-/Archive", &[]),
            ("&UXZO1mWHTvZZOQ-/Pens/Sent", &[]),
        ];
        let own = roles(&listed(&own), false);
        assert_eq!(of(Role::Archive, &own), ["&UXZO1mWHTvZZOQ-/Archive"]);
        assert_eq!(of(Role::Sent, &own), Vec::<&str>::new());
        let netease = roles(&listed(&[("INBOX", &[]), ("&XfJT0ZAB-", &[]), ("&V4NXPpCuTvY-", &[])]), false);
        assert_eq!((of(Role::Sent, &netease), of(Role::Spam, &netease)), (vec!["&XfJT0ZAB-"], vec!["&V4NXPpCuTvY-"]));
    }

    #[test]
    fn mailboxes_may_all_be_under_inbox() {
        let nested = listed(&[("INBOX", &[]), ("INBOX.Sent", &[]), ("INBOX.Trash", &[])]);
        assert_eq!(of(Role::Sent, &roles(&nested, false)), ["INBOX.Sent"]);
        assert_eq!(under_inbox("Archive", &nested[1..]), "INBOX.Archive");
        assert_eq!(under_inbox("Archive", &nested[..1]), "INBOX/Archive", "with the delimiter it is listed with");
    }
}
