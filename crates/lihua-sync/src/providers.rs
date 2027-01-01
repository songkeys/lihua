//! Mail services: what it takes to sign in to the one an address belongs to.

use std::time::Duration;

use lihua_core::{Endpoint, Hosts, Security};
use serde::Serialize;
use simple_dns::{TYPE, rdata::RData};
use tokio::{task::spawn_local, time::timeout};

use crate::{block_on, dns, imap, microsoft::APPROVAL, net::Result, smtp};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    pub name: String,
    /// `None` where the user signs in on a page of the service instead of giving
    /// Lihua a password. So far that is Microsoft alone.
    pub hosts: Option<Hosts>,
    /// Where a password for one app is made, if the service wants that kind.
    pub password_page: Option<&'static str>,
    /// Which words the app has for how that is done: they are those of the
    /// service's own pages. `None` where the usual ones do.
    pub words: Option<&'static str>,
    /// Whether the address is from a company or school, whose administrator has a
    /// say in which apps get to the mail.
    pub company: bool,
    /// Where that administrator lets Lihua in, or reads how to.
    pub approval: Option<&'static str>,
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
    words: Option<&'static str>,
}

/// As the services' own help pages had it in December 2026 and January 2027.
const SERVICES: &[Service] = &[
    Service {
        name: "Gmail",
        domains: &["gmail.com", "googlemail.com"],
        receives_at: &[],
        hosts: Some([("imap.gmail.com", 993), ("smtp.gmail.com", 465)]),
        keeps_sent: true,
        password_page: Some("https://myaccount.google.com/apppasswords"),
        words: Some("google"),
    },
    Service {
        name: "Google Workspace",
        domains: &[],
        receives_at: &["google.com", "googlemail.com"],
        hosts: Some([("imap.gmail.com", 993), ("smtp.gmail.com", 465)]),
        keeps_sent: true,
        password_page: Some("https://myaccount.google.com/apppasswords"),
        words: Some("google"),
    },
    Service {
        name: "Outlook.com",
        domains: &["outlook.com", "hotmail.com", "live.com", "msn.com"],
        receives_at: &["olc.protection.outlook.com"],
        hosts: None,
        keeps_sent: true,
        password_page: None,
        words: None,
    },
    Service {
        name: "Microsoft 365",
        domains: &[],
        receives_at: &["mail.protection.outlook.com", "mx.microsoft"],
        hosts: None,
        keeps_sent: true,
        password_page: None,
        words: None,
    },
    Service {
        name: "iCloud",
        domains: &["icloud.com", "me.com", "mac.com"],
        receives_at: &["mail.icloud.com"],
        hosts: Some([("imap.mail.me.com", 993), ("smtp.mail.me.com", 587)]),
        keeps_sent: false,
        password_page: Some("https://account.apple.com"),
        words: Some("apple"),
    },
    Service {
        name: "Fastmail",
        domains: &["fastmail.com", "fastmail.fm"],
        receives_at: &["messagingengine.com"],
        hosts: Some([("imap.fastmail.com", 993), ("smtp.fastmail.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://app.fastmail.com/settings/security"),
        words: None,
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
        words: None,
    },
    Service {
        name: "AOL",
        domains: &["aol.com"],
        receives_at: &[],
        hosts: Some([("imap.aol.com", 993), ("smtp.aol.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://login.aol.com/account/security"),
        words: None,
    },
    Service {
        name: "QQ Mail",
        domains: &["qq.com", "vip.qq.com", "foxmail.com"],
        receives_at: &[],
        hosts: Some([("imap.qq.com", 993), ("smtp.qq.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://wx.mail.qq.com/account"),
        words: Some("qq"),
    },
    Service {
        name: "Tencent Exmail",
        domains: &[],
        receives_at: &["mxbiz1.qq.com", "mxbiz2.qq.com"],
        hosts: Some([("imap.exmail.qq.com", 993), ("smtp.exmail.qq.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://exmail.qq.com/login"),
        words: Some("exmail"),
    },
    Service {
        name: "NetEase 163",
        domains: &["163.com"],
        receives_at: &[],
        hosts: Some([("imap.163.com", 993), ("smtp.163.com", 465)]),
        keeps_sent: false,
        password_page: Some(NETEASE),
        words: Some("netease"),
    },
    Service {
        name: "NetEase 126",
        domains: &["126.com"],
        receives_at: &[],
        hosts: Some([("imap.126.com", 993), ("smtp.126.com", 465)]),
        keeps_sent: false,
        password_page: Some(NETEASE),
        words: Some("netease"),
    },
    Service {
        name: "NetEase yeah.net",
        domains: &["yeah.net"],
        receives_at: &[],
        hosts: Some([("imap.yeah.net", 993), ("smtp.yeah.net", 465)]),
        keeps_sent: false,
        password_page: Some(NETEASE),
        words: Some("netease"),
    },
    Service {
        name: "NetEase Enterprise Mail",
        domains: &[],
        receives_at: &["hzmx01.mxmail.netease.com", "hzmx02.mxmail.netease.com"],
        hosts: Some([("imaphz.qiye.163.com", 993), ("smtphz.qiye.163.com", 465)]),
        keeps_sent: false,
        password_page: Some(QIYE),
        words: Some("qiye"),
    },
    Service {
        name: "NetEase Enterprise Mail",
        domains: &[],
        receives_at: &["qiye163mx01.mxmail.netease.com", "qiye163mx02.mxmail.netease.com"],
        hosts: Some([("imap.qiye.163.com", 993), ("smtp.qiye.163.com", 465)]),
        keeps_sent: false,
        password_page: Some(QIYE),
        words: Some("qiye"),
    },
    Service {
        name: "Feishu Mail",
        domains: &[],
        receives_at: &["feishu.cn"],
        hosts: Some([("imap.feishu.cn", 993), ("smtp.feishu.cn", 465)]),
        keeps_sent: false,
        password_page: Some("https://www.feishu.cn/hc/zh-CN/articles/902478147400"),
        words: Some("feishu"),
    },
    Service {
        name: "Lark Mail",
        domains: &[],
        receives_at: &["larksuite.com"],
        hosts: Some([("imap.larksuite.com", 993), ("smtp.larksuite.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://www.larksuite.com/hc/en-US/articles/378111206512"),
        words: Some("lark"),
    },
    Service {
        name: "Aliyun Mail",
        domains: &["aliyun.com"],
        receives_at: &[],
        hosts: Some([("imap.aliyun.com", 993), ("smtp.aliyun.com", 465)]),
        keeps_sent: false,
        password_page: None,
        words: None,
    },
    Service {
        name: "Alibaba Mail",
        domains: &[],
        receives_at: &["qiye.aliyun.com", "mxhichina.com"],
        hosts: Some([("imap.qiye.aliyun.com", 993), ("smtp.qiye.aliyun.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://qiye.aliyun.com/"),
        words: Some("alibaba"),
    },
    Service {
        name: "Zoho Mail",
        domains: &["zoho.com", "zohomail.com"],
        receives_at: &[],
        hosts: Some([("imap.zoho.com", 993), ("smtp.zoho.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://accounts.zoho.com/home#security/app_password"),
        words: None,
    },
    Service {
        name: "Zoho Mail",
        domains: &[],
        receives_at: &["mx.zoho.com", "mx2.zoho.com", "mx3.zoho.com"],
        hosts: Some([("imappro.zoho.com", 993), ("smtppro.zoho.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://accounts.zoho.com/home#security/app_password"),
        words: None,
    },
    Service {
        name: "GMX",
        domains: &["gmx.net", "gmx.de", "gmx.at", "gmx.ch"],
        receives_at: &[],
        hosts: Some([("imap.gmx.net", 993), ("mail.gmx.net", 465)]),
        keeps_sent: false,
        password_page: Some("https://hilfe.gmx.net/account/logindaten/app-passwort.html"),
        words: None,
    },
    Service {
        name: "GMX",
        domains: &["gmx.com", "gmx.us", "gmx.co.uk", "gmx.fr", "gmx.es"],
        receives_at: &[],
        hosts: Some([("imap.gmx.com", 993), ("mail.gmx.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://support.gmx.com/security/2fa/application-specific-passwords.html"),
        words: None,
    },
    Service {
        name: "Yandex Mail",
        domains: &["yandex.com", "yandex.ru", "ya.ru", "yandex.by", "yandex.kz"],
        receives_at: &["mx.yandex.net"],
        hosts: Some([("imap.yandex.com", 993), ("smtp.yandex.com", 465)]),
        keeps_sent: false,
        password_page: Some("https://id.yandex.com/security/app-passwords"),
        words: None,
    },
];

/// "Turn POP & IMAP on or off for users"
const IMAP_AT_GOOGLE: &str = "https://support.google.com/a/answer/105694";
const NETEASE: &str = "https://email.163.com/";
/// It makes one at once for whoever has signed in.
const QIYE: &str = "https://mail.qiye.163.com/static/commonweb/authcode.html?p=qiye-authcode";

impl Service {
    /// Whether mail delivered to this host is for one of its customers.
    fn receives(&self, host: &str) -> bool {
        let at = |known: &&str| host.strip_suffix(*known).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
        self.receives_at.iter().any(at)
    }

    fn provider(&self, email: &str) -> Provider {
        let hosts = self.hosts.map(|[imap, smtp]| Hosts {
            username: email.to_owned(),
            imap: endpoint(imap),
            smtp: endpoint(smtp),
            keeps_sent: self.keeps_sent,
        });
        let Service { name, password_page, words, .. } = *self;
        // Whoever has an address of the service's own is nobody's employee.
        let company = self.domains.is_empty();
        let approval = match name {
            "Microsoft 365" => Some(&**APPROVAL),
            "Google Workspace" => Some(IMAP_AT_GOOGLE),
            _ => None,
        };
        Provider { name: name.to_owned(), hosts, password_page, words, company, approval }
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

/// The service or the server behind a domain [`for_email`] does not know, if
/// there is one. Asks the network, and logs in nowhere.
pub fn guess(email: &str) -> Result<Option<Provider>> {
    let Some(domain) = domain(email) else { return Ok(None) };
    block_on(async {
        // Anyone on the way can forge what the domain's MX record says, and
        // the password will go where this points. So it only chooses among
        // the services that are known here.
        let answer = receives_for(&domain).await;
        if let Ok(Some(host)) = &answer
            && let Some(service) = SERVICES.iter().find(|service| service.receives(host))
        {
            return Ok(Some(service.provider(email)));
        }
        // A server under the domain's own name proves itself by certificate.
        let names = |first: &str| [format!("{first}.{domain}"), format!("mail.{domain}"), domain.clone()];
        let imap = names("imap").map(|host| endpoint((&host, 993)));
        let smtp = [465, 587].map(|port| names("smtp").map(|host| endpoint((&host, port))));
        let (imap, smtp) = tokio::join!(first(imap, imap::answers), first(smtp.into_iter().flatten(), smtp::answers));
        let (Some(imap), Some(smtp)) = (imap, smtp) else {
            // Where not even the name server answers, nothing can be said of the domain.
            return answer.map(|_| None);
        };
        let hosts = Hosts { username: email.to_owned(), imap, smtp, keeps_sent: false };
        let (password_page, words, company, approval) = (None, None, false, None);
        Ok(Some(Provider { name: domain, hosts: Some(hosts), password_page, words, company, approval }))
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

/// The host that receives a domain's mail (its MX record), if one does.
async fn receives_for(domain: &str) -> Result<Option<String>> {
    let hosts = dns::records(domain, TYPE::MX).await?.into_iter().filter_map(|record| match record {
        RData::MX(host) => Some(host),
        _ => None,
    });
    Ok(hosts.min_by_key(|host| host.preference).map(|host| host.exchange.to_string().to_lowercase()))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn knows_a_service_by_the_address() {
        let gmail = for_email("Mei.Lin@GMail.com").unwrap();
        let hosts = gmail.hosts.unwrap();
        assert_eq!((&*gmail.name, &*hosts.username, hosts.keeps_sent), ("Gmail", "Mei.Lin@GMail.com", true));
        let icloud = for_email("mei@icloud.com").unwrap().hosts.unwrap();
        assert_eq!((icloud.imap.security, icloud.smtp.security), (Security::Tls, Security::StartTls));
        assert_eq!(for_email("mei@hotmail.com").unwrap().hosts, None);
        assert_eq!((for_email("mei@pens.example"), for_email("mei"), guess("mei").unwrap()), (None, None, None));

        let mut domains = HashSet::new();
        assert!(SERVICES.iter().flat_map(|s| s.domains).all(|domain| domains.insert(domain)), "one service each");
    }

    #[test]
    fn knows_a_service_by_where_it_receives() {
        let at = |host: &str| {
            let service = SERVICES.iter().find(|service| service.receives(host));
            service.map(|service| service.provider("mei@pens.example"))
        };
        // A company may have its say, and nobody has one for those who came to Outlook.com by themselves.
        let company = at("pens-example.mail.protection.outlook.com").unwrap();
        assert_eq!((&*company.name, company.hosts, company.approval.is_some()), ("Microsoft 365", None, true));
        assert!(at("aspmx.l.google.com").unwrap().approval.is_some());
        for own in ["mei@hotmail.com", "mei@gmail.com"].map(|email| for_email(email).unwrap()) {
            assert_eq!((own.company, own.approval), (false, None));
        }
        // The Microsoft in China is another one, which does not know Lihua.
        assert_eq!(at("pens-example.mail.protection.partner.outlook.cn"), None);
    }

    /// `cargo test -p lihua-sync -- --ignored`, after a change to the table.
    #[test]
    #[ignore = "connects to every service, without logging in"]
    fn the_table_is_right() {
        block_on(async {
            let all = SERVICES.iter().filter_map(|service| service.provider("").hosts);
            let asked: Vec<_> = all
                .map(|hosts| {
                    spawn_local(async move {
                        let (imap, smtp) = tokio::join!(imap::answers(&hosts.imap), smtp::answers(&hosts.smtp));
                        (hosts, imap, smtp)
                    })
                })
                .collect();
            let mut wrong = vec![];
            for answer in asked {
                let (hosts, imap, smtp) = answer.await.unwrap();
                wrong.extend(imap.err().map(|e| (hosts.imap.host, e)));
                wrong.extend(smtp.err().map(|e| (hosts.smtp.host, e)));
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
        });
        // These services receive their own mail as they do their customers'.
        for (domain, name) in [
            ("google.com", "Google Workspace"),
            ("microsoft.com", "Microsoft 365"),
            ("fastmail.com", "Fastmail"),
            ("office.163.com", "NetEase Enterprise Mail"),
            ("qiye.163.com", "NetEase Enterprise Mail"),
            ("feishu.cn", "Feishu Mail"),
            ("larksuite.com", "Lark Mail"),
        ] {
            assert_eq!(guess(&format!("x@{domain}")).unwrap().map(|found| found.name).as_deref(), Some(name));
        }
    }
}
