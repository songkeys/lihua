//! Leaves a mailing list the way it offers.

use lihua_core::{Endpoint, Level, Message, Security, Store, Unsubscribe, store::Actor};
use reqwest::{Url, header::CONTENT_TYPE, redirect::Policy};

use crate::{
    Machine, block_on,
    follow::with_server,
    net::{self, Error, Result},
    protocol,
};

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
/// says, and writes that down once it is done. Of a copy, the server does this.
pub fn unsubscribe(
    store: &mut Store,
    machine: &Machine,
    actor: &Actor,
    message: &Message,
    reason: Option<&str>,
) -> Result<Unsubscribed> {
    let there = with_server(store, async |follower| {
        let (message, agent) = (message.id.clone(), actor.agent().map(str::to_owned));
        let wanted = protocol::Unsubscribe { message, agent, reason: reason.map(str::to_owned) };
        let protocol::Unsubscribed { by_hand, at } = follower.remote.errand("v1/unsubscribe", &wanted).await?;
        follower.reach(at).await;
        Ok(match by_hand {
            None => Unsubscribed::Done,
            Some(address) if address.starts_with("mailto:") => Unsubscribed::Mail(address),
            Some(page) => Unsubscribed::Page(page),
        })
    });
    if let Some(answer) = there? {
        return Ok(answer);
    }
    store.check(actor, Level::Triage, Some(&message.account_id))?;
    let way = message.unsubscribe.as_ref().ok_or_else(no_way)?;
    // The sample asks nobody anything.
    let real = store.account(&message.account_id)?.server.is_some();
    let answer = if real { block_on(ask(way, machine))? } else { Unsubscribed::Done };
    if answer == Unsubscribed::Done {
        store.unsubscribed(actor, message, reason)?;
    }
    Ok(answer)
}

fn no_way() -> Error {
    lihua_core::Error::Refused("this message does not say how to unsubscribe".into()).into()
}

/// Asks the sender to stop, with the one request that takes (RFC 8058), or
/// says what the user has to do instead.
async fn ask(way: &Unsubscribe, machine: &Machine) -> Result<Unsubscribed> {
    let by_hand = || {
        let page = way.url.clone().map(Unsubscribed::Page);
        page.or_else(|| way.mailto.clone().map(Unsubscribed::Mail)).ok_or_else(no_way)
    };
    let url = way.url.as_deref().filter(|_| way.one_click).and_then(|url| Url::parse(url).ok());
    // No list is at a bare address, which could be one of the machines beside this one.
    let Some((url, host)) = url.and_then(|url| url.domain().map(str::to_owned).map(|host| (url, host))) else {
        return by_hand();
    };
    let at = Endpoint { port: url.port_or_known_default().unwrap_or(443), host, security: Security::Tls };
    // The address came in a stranger's mail. The request says what the RFC
    // asks for and no more, and goes where the address says and no further.
    let mut client = net::outside()?.redirect(Policy::none()).user_agent("Lihua");
    if let Machine::Serving { .. } = machine {
        client = client.no_proxy().resolve_to_addrs(&at.host, &net::look_up(&at.host, at.port, machine).await?);
    }
    let client = client.build().map_err(|error| net::failed(&at, &error))?;
    let form = "application/x-www-form-urlencoded";
    let request = client.post(url).header(CONTENT_TYPE, form).body("List-Unsubscribe=One-Click");
    match request.send().await {
        Ok(answer) if answer.status().is_success() => Ok(Unsubscribed::Done),
        Ok(_) => by_hand(),
        Err(error) => Err(net::failed(&at, &error)),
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
        let ask = |way: Unsubscribe| block_on(ask(&way, &Machine::Own));
        assert_eq!(ask(way(Some(page), Some(mail))).unwrap(), Unsubscribed::Page(page.into()));
        assert_eq!(ask(way(None, Some(mail))).unwrap(), Unsubscribed::Mail(mail.into()));
        assert!(ask(way(None, None)).is_err());
        let router = "https://192.168.1.1/restart";
        let beside = Unsubscribe { one_click: true, ..way(Some(router), None) };
        assert_eq!(ask(beside).unwrap(), Unsubscribed::Page(router.into()));
    }
}
