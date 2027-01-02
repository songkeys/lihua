//! What a domain says of itself besides its addresses, which is all that Rust's own library asks for.

use simple_dns::{TYPE, rdata::RData};

use crate::net::{Error, Result};

#[cfg(target_vendor = "apple")]
#[path = "dns/apple.rs"]
mod system;

#[cfg(windows)]
#[path = "dns/windows.rs"]
mod system;

#[cfg(not(any(target_vendor = "apple", windows)))]
#[path = "dns/server.rs"]
mod system;

/// The records of one kind that a domain has.
pub async fn records(domain: &str, kind: TYPE) -> Result<Vec<RData<'static>>> {
    system::ask(domain, kind).await.ok_or(Error::Offline)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::block_on;

    #[test]
    #[ignore = "asks about a few well-known domains"]
    fn hears_what_domains_say() {
        block_on(async {
            let hosts = records("gmail.com", TYPE::MX).await.unwrap();
            assert!(
                hosts.iter().any(|it| matches!(it, RData::MX(mx) if mx.exchange.to_string().ends_with("google.com")))
            );
            // The first of these is another name for what has the logo.
            for domain in ["default._bimi.powerdmarc.com", "default._bimi.cnn.com"] {
                let words = records(domain, TYPE::TXT).await.unwrap();
                let words = words.into_iter().filter_map(|it| match it {
                    RData::TXT(text) => String::try_from(text).ok(),
                    _ => None,
                });
                assert!(words.into_iter().any(|text| text.starts_with("v=BIMI1")), "{domain}");
            }
            let asked = Instant::now();
            assert_eq!(records("nobody.has.this.example", TYPE::TXT).await.unwrap(), vec![]);
            assert_eq!(records("example.com", TYPE::SRV).await.unwrap(), vec![]);
            assert!(asked.elapsed() < Duration::from_secs(3), "nothing is an answer too");
        });
    }
}
