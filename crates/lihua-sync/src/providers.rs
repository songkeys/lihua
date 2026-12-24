//! Mail services: what it takes to sign in to the one an address belongs to.

use std::{
    fs,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    time::Duration,
};

use lihua_core::{Endpoint, Security, Server};
use serde::Serialize;
use simple_dns::{CLASS, Name, Packet, PacketFlag, Question, TYPE, rdata::RData};
use tokio::{net::UdpSocket, task::spawn_local, time::timeout};

use crate::{block_on, imap, net::Result, smtp};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    pub name: String,
    /// `None` when it lets apps in only through a sign-in page of its own
    /// (OAuth), which Lihua cannot do yet.
    pub server: Option<Server>,
    /// Where a password for one app is made, or how, if the service wants
    /// that kind.
    pub password_page: Option<&'static str>,
    /// What else to set on its website: some keep old mail or the user's
    /// folders from apps. The app has the words for it.
    pub advice: Option<&'static str>,
}

struct Service {
    name: &'static str,
    /// The domains of its own addresses.
    domains: &'static [&'static str],
    /// Where mail to its customers' domains is delivered (their MX records).
    receives_at: &'static [&'static str],
    /// For IMAP and for SMTP.
    hosts: Option<[(&'static str, u16); 2]>,
    /// Whether it always does. Where it may or may not, sync looks first.
    keeps_sent: bool,
    password_page: Option<&'static str>,
    advice: Option<&'static str>,
}

/// As the services' own help pages had it in December 2026.
const SERVICES: &[Service] = &[
    Service {
        name: "Gmail",
        domains: &["gmail.com", "googlemail.com"],
        receives_at: &[],
        hosts: Some([("imap.gmail.com", 993), ("smtp.gmail.com", 465)]),
        keeps_sent: true,
        password_page: Some("https://myaccount.google.com/apppasswords"),
        advice: None,
    },
    Service {
        name: "Google Workspace",
        domains: &[],
        receives_at: &["google.com", "googlemail.com"],
        hosts: Some([("imap.gmail.com", 993), ("smtp.gmail.com", 465)]),
        keeps_sent: true,
        password_page: Some("https://myaccount.google.com/apppasswords"),
        advice: None,
    },
    Service {
        name: "Outlook.com",
        domains: &["outlook.com", "hotmail.com", "live.com", "msn.com"],
        receives_at: &["olc.protection.outlook.com"],
        hosts: None,
        keeps_sent: true,
        password_page: None,
        advice: None,
    },
    Service {
        name: "Microsoft 365",
        domains: &[],
        receives_at: &["mail.protection.outlook.com", "mx.microsoft"],
        hosts: None,
        keeps_sent: true,
        password_page: None,
        advice: None,
    },
    Service {
        name: "iCloud",
        domains: &["icloud.com", "me.com", "mac.com"],
        receives_at: &["mail.icloud.com"],
        hosts: Some([("imap.mail.me.com", 993), ("smtp.mail.me.com", 587)]),
        keeps_sent: false,
        password_page: Some("https://account.apple.com"),
        advice: None,
    },
    Service {
        name: "Fastmail",
        domains: &["fastmail.com", "fastmail.fm"],
        receives_at: &["messagingengine.com"],
        hosts: Some([("imap.fastmail.com", 993), ("smtp.fastmail.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://app.fastmail.com/settings/security"),
        advice: None,
    },
    Service {
        name: "Yahoo",
        domains: &[
            "yahoo.com",
            "ymail.com",
            "rocketmail.com",
            "myyahoo.com",
            "yahoo.ca",
            "yahoo.co.in",
            "yahoo.co.nz",
            "yahoo.co.uk",
            "yahoo.com.ar",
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
            "yahoo.se",
        ],
        receives_at: &[],
        hosts: Some([("imap.mail.yahoo.com", 993), ("smtp.mail.yahoo.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://login.yahoo.com/account/security"),
        advice: None,
    },
    Service {
        name: "AOL",
        domains: &["aol.com"],
        receives_at: &[],
        hosts: Some([("imap.aol.com", 993), ("smtp.aol.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://login.aol.com/account/security"),
        advice: None,
    },
    Service {
        name: "QQ Mail",
        domains: &["qq.com", "vip.qq.com", "foxmail.com"],
        receives_at: &[],
        hosts: Some([("imap.qq.com", 993), ("smtp.qq.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://wx.mail.qq.com/account"),
        advice: Some("tencent"),
    },
    Service {
        name: "Tencent Exmail",
        domains: &[],
        receives_at: &["mxbiz1.qq.com", "mxbiz2.qq.com"],
        hosts: Some([("imap.exmail.qq.com", 993), ("smtp.exmail.qq.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://exmail.qq.com/qy_mng_logic/help/authcodeSetting"),
        advice: Some("tencent"),
    },
    Service {
        name: "NetEase 163",
        domains: &["163.com"],
        receives_at: &[],
        hosts: Some([("imap.163.com", 993), ("smtp.163.com", 465)]),
        keeps_sent: false,
        password_page: Some(NETEASE),
        advice: Some("netease"),
    },
    Service {
        name: "NetEase 126",
        domains: &["126.com"],
        receives_at: &[],
        hosts: Some([("imap.126.com", 993), ("smtp.126.com", 465)]),
        keeps_sent: false,
        password_page: Some(NETEASE),
        advice: Some("netease"),
    },
    Service {
        name: "NetEase yeah.net",
        domains: &["yeah.net"],
        receives_at: &[],
        hosts: Some([("imap.yeah.net", 993), ("smtp.yeah.net", 465)]),
        keeps_sent: false,
        password_page: Some(NETEASE),
        advice: Some("netease"),
    },
    Service {
        name: "Aliyun Mail",
        domains: &["aliyun.com"],
        receives_at: &[],
        hosts: Some([("imap.aliyun.com", 993), ("smtp.aliyun.com", 465)]),
        keeps_sent: false,
        password_page: None,
        advice: None,
    },
    Service {
        name: "Alibaba Mail",
        domains: &[],
        receives_at: &["qiye.aliyun.com", "mxhichina.com"],
        hosts: Some([("imap.qiye.aliyun.com", 993), ("smtp.qiye.aliyun.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://help.aliyun.com/zh/document_detail/444269.html"),
        advice: None,
    },
    Service {
        name: "Zoho Mail",
        domains: &["zoho.com", "zohomail.com"],
        receives_at: &[],
        hosts: Some([("imap.zoho.com", 993), ("smtp.zoho.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://accounts.zoho.com/home#security/app_password"),
        advice: None,
    },
    Service {
        name: "Zoho Mail",
        domains: &[],
        receives_at: &["mx.zoho.com", "mx2.zoho.com", "mx3.zoho.com"],
        hosts: Some([("imappro.zoho.com", 993), ("smtppro.zoho.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://accounts.zoho.com/home#security/app_password"),
        advice: None,
    },
    Service {
        name: "GMX",
        domains: &["gmx.net", "gmx.de", "gmx.at", "gmx.ch"],
        receives_at: &[],
        hosts: Some([("imap.gmx.net", 993), ("mail.gmx.net", 465)]),
        keeps_sent: false,
        password_page: Some("https://hilfe.gmx.net/account/logindaten/app-passwort.html"),
        advice: None,
    },
    Service {
        name: "GMX",
        domains: &["gmx.com", "gmx.us", "gmx.co.uk", "gmx.fr", "gmx.es"],
        receives_at: &[],
        hosts: Some([("imap.gmx.com", 993), ("mail.gmx.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://support.gmx.com/security/2fa/application-specific-passwords.html"),
        advice: None,
    },
    Service {
        name: "Yandex Mail",
        domains: &["yandex.com", "yandex.ru", "ya.ru", "yandex.by", "yandex.kz"],
        receives_at: &["mx.yandex.net"],
        hosts: Some([("imap.yandex.com", 993), ("smtp.yandex.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://id.yandex.com/security/app-passwords"),
        advice: None,
    },
];

const NETEASE: &str = "https://help.mail.163.com/faqDetail.do?code=d7a5dc8471cd0c0e8b4b8f4f8e49998b374173cfe9171305fa1ce630d7f67ac2a5feb28b66796d3b";

impl Service {
    /// Whether mail delivered to this host is for one of its customers.
    fn receives(&self, host: &str) -> bool {
        let at = |known: &&str| host.strip_suffix(*known).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
        self.receives_at.iter().any(at)
    }

    fn provider(&self, email: &str) -> Provider {
        let server = self.hosts.map(|[imap, smtp]| Server {
            username: email.to_owned(),
            imap: endpoint(imap),
            smtp: endpoint(smtp),
            keeps_sent: self.keeps_sent,
        });
        Provider { name: self.name.to_owned(), server, password_page: self.password_page, advice: self.advice }
    }
}

/// The port says how it is encrypted.
fn endpoint((host, port): (&str, u16)) -> Endpoint {
    let security = if port == 587 { Security::StartTls } else { Security::Tls };
    Endpoint { host: host.to_owned(), port, security }
}

/// The service an address belongs to, when its domain tells.
pub fn for_email(email: &str) -> Option<Provider> {
    let domain = domain(email)?;
    SERVICES.iter().find(|service| service.domains.contains(&&*domain)).map(|service| service.provider(email))
}

/// The service or the server behind a domain [`for_email`] does not know.
/// Asks the network, and logs in nowhere.
pub fn guess(email: &str) -> Option<Provider> {
    let domain = domain(email)?;
    block_on(async {
        // Anyone on the way can forge what the domain's MX record says, and
        // the password will go where this points. So it only chooses among
        // the services that are known here.
        if let Some(host) = receives_for(&domain).await
            && let Some(service) = SERVICES.iter().find(|service| service.receives(&host))
        {
            return Some(service.provider(email));
        }
        // A server under the domain's own name proves itself by certificate.
        let names = |first: &str| [format!("{first}.{domain}"), format!("mail.{domain}"), domain.clone()];
        let imap = names("imap").map(|host| endpoint((&host, 993)));
        let smtp = [465, 587].map(|port| names("smtp").map(|host| endpoint((&host, port))));
        let (imap, smtp) = tokio::join!(first(imap, imap::answers), first(smtp.into_iter().flatten(), smtp::answers));
        let server = Server { username: email.to_owned(), imap: imap?, smtp: smtp?, keeps_sent: false };
        Some(Provider { name: domain, server: Some(server), password_page: None, advice: None })
    })
}

fn domain(email: &str) -> Option<String> {
    email.trim().rsplit_once('@').map(|(_, domain)| domain.to_lowercase())
}

/// The first of these that answers. They are all asked at once.
async fn first(
    endpoints: impl IntoIterator<Item = Endpoint>,
    answers: impl AsyncFn(&Endpoint) -> Result<()> + Copy + 'static,
) -> Option<Endpoint> {
    let ask = |at| {
        spawn_local(async move {
            timeout(Duration::from_secs(5), answers(&at)).await.is_ok_and(|a| a.is_ok()).then_some(at)
        })
    };
    for asked in endpoints.into_iter().map(ask).collect::<Vec<_>>() {
        if let Ok(Some(at)) = asked.await {
            return Some(at);
        }
    }
    None
}

/// The host that receives a domain's mail (its MX record), as the name server
/// of this machine has it.
async fn receives_for(domain: &str) -> Option<String> {
    let settings = fs::read_to_string("/etc/resolv.conf").ok()?;
    let server: IpAddr = settings.lines().find_map(|line| line.strip_prefix("nameserver")?.trim().parse().ok())?;
    let here: IpAddr = if server.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    let socket = UdpSocket::bind((here, 0)).await.ok()?;
    socket.connect((server, 53)).await.ok()?;

    let mut question = Packet::new_query(1);
    question.set_flags(PacketFlag::RECURSION_DESIRED);
    question.questions.push(Question::new(Name::new(domain).ok()?, TYPE::MX.into(), CLASS::IN.into(), false));
    let question = question.build_bytes_vec().ok()?;
    let mut answer = [0; 4096];
    for _ in 0..3 {
        socket.send(&question).await.ok()?;
        let Ok(Ok(length)) = timeout(Duration::from_secs(2), socket.recv(&mut answer)).await else { continue };
        let answer = Packet::parse(&answer[..length]).ok()?;
        let hosts = answer.answers.iter().filter_map(|record| match &record.rdata {
            RData::MX(host) => Some(host),
            _ => None,
        });
        return hosts.min_by_key(|host| host.preference).map(|host| host.exchange.to_string().to_lowercase());
    }
    None
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn knows_a_service_by_the_address() {
        let gmail = for_email("Mei.Lin@GMail.com").unwrap();
        let server = gmail.server.unwrap();
        assert_eq!((&*gmail.name, &*server.username, server.keeps_sent), ("Gmail", "Mei.Lin@GMail.com", true));
        let icloud = for_email("mei@icloud.com").unwrap().server.unwrap();
        assert_eq!((icloud.imap.security, icloud.smtp.security), (Security::Tls, Security::StartTls));
        assert_eq!(for_email("mei@hotmail.com").unwrap().server, None);
        assert_eq!((for_email("mei@pens.example"), for_email("mei"), guess("mei")), (None, None, None));

        let mut domains = HashSet::new();
        assert!(SERVICES.iter().flat_map(|s| s.domains).all(|domain| domains.insert(domain)), "one service each");
    }

    /// `cargo test -p lihua-sync -- --ignored`, after a change to the table.
    #[test]
    #[ignore = "connects to every service, without logging in"]
    fn the_table_is_right() {
        block_on(async {
            let servers = SERVICES.iter().filter_map(|service| service.provider("").server);
            let asked: Vec<_> = servers
                .map(|server| {
                    spawn_local(async move {
                        let (imap, smtp) = tokio::join!(imap::answers(&server.imap), smtp::answers(&server.smtp));
                        (server, imap, smtp)
                    })
                })
                .collect();
            let mut wrong = vec![];
            for answer in asked {
                let (server, imap, smtp) = answer.await.unwrap();
                wrong.extend(imap.err().map(|e| (server.imap.host, e)));
                wrong.extend(smtp.err().map(|e| (server.smtp.host, e)));
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
        });
        // These services receive their own mail as they do their customers'.
        for (domain, name) in
            [("google.com", "Google Workspace"), ("microsoft.com", "Microsoft 365"), ("fastmail.com", "Fastmail")]
        {
            assert_eq!(guess(&format!("x@{domain}")).map(|found| found.name).as_deref(), Some(name));
        }
    }
}
