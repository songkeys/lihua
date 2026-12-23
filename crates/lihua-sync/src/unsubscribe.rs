//! Leaves a mailing list the way it offers.

use std::time::Duration;

use lihua_core::{Endpoint, Level, Message, Security, Store, Unsubscribe, store::Actor};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig},
};

use crate::net::{self, Error, Result, crypto};

/// What came of asking to be taken off a list.
#[derive(Clone, Debug, PartialEq)]
pub enum Unsubscribed {
    Done,
    /// It takes the page at this address, for the user to open.
    Page(String),
    /// It takes a mail to this `mailto:` address.
    Mail(String),
}

/// Takes the user off the list a message came through, the way the message
/// says, and writes that down.
pub fn unsubscribe(store: &mut Store, actor: &Actor, message: &Message, reason: Option<&str>) -> Result<Unsubscribed> {
    store.check(actor, Level::Triage, Some(&message.account_id))?;
    let way = message.unsubscribe.as_ref().ok_or_else(no_way)?;
    // The sample asks nobody anything.
    let real = store.account(&message.account_id)?.server.is_some();
    let answer = if real { ask(way)? } else { Unsubscribed::Done };
    store.unsubscribed(actor, message, reason)?;
    Ok(answer)
}

fn no_way() -> Error {
    lihua_core::Error::Refused("this message does not say how to unsubscribe".into()).into()
}

/// Asks the sender to stop, with the one request that takes (RFC 8058), or
/// says what the user has to do instead.
fn ask(way: &Unsubscribe) -> Result<Unsubscribed> {
    let by_hand = || {
        let page = way.url.clone().map(Unsubscribed::Page);
        page.or_else(|| way.mailto.clone().map(Unsubscribed::Mail)).ok_or_else(no_way)
    };
    let Some(url) = way.url.as_deref().filter(|_| way.one_click) else { return by_hand() };
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(crypto())
        .build();
    // The address came in a stranger's mail. The request says what the RFC
    // asks for and no more, and goes where the address says and no further.
    let agent: Agent = Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .user_agent("Lihua")
        .tls_config(tls)
        .build()
        .into();
    match agent.post(url).send_form([("List-Unsubscribe", "One-Click")]) {
        Ok(response) if response.status().is_success() => Ok(Unsubscribed::Done),
        Ok(_) => by_hand(),
        Err(e) => {
            let host = url.split('/').nth(2).unwrap_or(url).to_owned();
            let (at, e) = (Endpoint { host, port: 443, security: Security::Tls }, e.into_io());
            Err(net::tls(&at, &e).unwrap_or_else(|| Error::Lost(at.host, e.to_string())))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_the_user_when_one_click_is_not_offered() {
        let way = |url: Option<&str>, mailto: Option<&str>| Unsubscribe {
            url: url.map(str::to_owned),
            mailto: mailto.map(str::to_owned),
            one_click: false,
        };
        let (page, mail) = ("https://news.example/out", "mailto:out@news.example");
        assert_eq!(ask(&way(Some(page), Some(mail))).unwrap(), Unsubscribed::Page(page.into()));
        assert_eq!(ask(&way(None, Some(mail))).unwrap(), Unsubscribed::Mail(mail.into()));
        assert!(ask(&way(None, None)).is_err());
    }
}
