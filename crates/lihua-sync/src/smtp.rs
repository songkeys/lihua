//! One SMTP connection, for one message.

use std::{cell::Cell, iter, time::Duration};

use lettre::{
    Address,
    transport::smtp::{
        authentication::{Credentials, Mechanism},
        client::{AsyncSmtpConnection, TlsParameters},
        commands::{Data, Mail, Rcpt},
        extension::ClientId,
    },
};
use lihua_core::{Endpoint, Security, Server, compose::Outgoing};
use tokio::time::timeout;

use crate::{
    Machine,
    net::{CONNECT, Error, Result, answer, connect, greeting, takes_no_password, tls},
};

pub struct Smtp {
    connection: AsyncSmtpConnection,
    host: String,
}

/// Why a message is not known to have gone out.
pub enum Failure {
    /// There is no connection to send it over. It may go by itself once there
    /// is one.
    Waits(Error),
    /// It did not, and the user has to see to it.
    NotSent(Error),
    /// The server had all of it when the connection broke, and may have
    /// delivered it.
    Unsure(Error),
}

/// For whatever happens before the message itself is on its way.
impl From<Error> for Failure {
    fn from(error: Error) -> Failure {
        match error {
            Error::Unknown(_) | Error::Unreachable(..) | Error::Lost(..) => Failure::Waits(error),
            error => Failure::NotSent(error),
        }
    }
}

/// Connects as far as the server's first answers.
async fn greet(at: &Endpoint, machine: &Machine) -> Result<AsyncSmtpConnection> {
    let hello = ClientId::default();
    let parameters =
        || TlsParameters::new(at.host.clone()).map_err(|e| Error::Insecure(at.host.clone(), e.to_string()));
    let implicit = if at.security == Security::Tls { Some(parameters()?) } else { None };
    // lettre does not say whether a host is unknown, or not there. It goes to
    // the address that answered, and looks up no other.
    let lost = |e: std::io::Error| Error::Lost(at.host.clone(), e.to_string());
    let address = connect(at, machine).await?.peer_addr().map_err(lost)?;
    let connecting = AsyncSmtpConnection::connect_tokio1(address, Some(CONNECT), &hello, implicit, None);
    let mut connection = greeting(at, connecting).await?.map_err(|e| failed(at, &e))?;
    if at.security == Security::StartTls {
        answer(&at.host, connection.starttls(parameters()?, &hello)).await?.map_err(|e| failed(at, &e))?;
    }
    Ok(connection)
}

fn failed(at: &Endpoint, error: &lettre::transport::smtp::Error) -> Error {
    if let Some(error) = tls(at, error) {
        return error;
    }
    let said = said(error);
    if error.status().is_some() { Error::Refused(at.host.clone(), said) } else { Error::Lost(at.host.clone(), said) }
}

/// What the server said, or what else went wrong, without lettre's preamble.
fn said(error: &lettre::transport::smtp::Error) -> String {
    let why = std::error::Error::source(error).map_or_else(|| error.to_string(), ToString::to_string);
    match error.status() {
        Some(code) => format!("{code} {why}"),
        None => why,
    }
}

/// What a server means by its no. Many give a second code that is more exact
/// than the first (RFC 3463), as in `550 5.7.1 relaying denied`.
fn refusal(host: &str, to: Option<&str>, said: String) -> Error {
    let mut words = said.split([' ', '-']);
    let code = words.next().unwrap_or_default();
    let exact = words.next().filter(|word| word.starts_with("5.") && word.split('.').count() == 3);
    match (code, exact, to) {
        // Said about a person, a plain 552 means that their mailbox is full.
        (_, Some("5.3.4" | "5.2.3"), _) | ("552", None, None) => Error::TooLarge(host.to_owned(), said),
        ("550" | "551" | "553" | "556", exact, Some(to)) if exact.is_none_or(|exact| exact.starts_with("5.1.")) => {
            Error::NoSuchAddress { address: to.to_owned(), said }
        }
        _ => Error::Refused(host.to_owned(), said),
    }
}

/// Whether an SMTP server answers here, without logging in.
pub async fn answers(at: &Endpoint) -> Result<()> {
    let mut connection = greet(at, &Machine::Own).await?;
    let _ = timeout(CONNECT, connection.quit()).await;
    Ok(())
}

impl Smtp {
    pub async fn connect(server: &Server, password: &str, machine: &Machine) -> Result<Smtp> {
        let at = &server.smtp;
        let mut connection = greet(at, machine).await?;
        let credentials = Credentials::new(server.username.clone(), password.to_owned());
        let login = connection.auth(&[Mechanism::Plain, Mechanism::Login], &credentials);
        answer(&at.host, login).await?.map_err(|e| match e.status().map(u16::from) {
            // 530 and 538 ask for TLS first, which is no fault of the password.
            Some(534 | 535 | 550 | 553) => Error::Password { host: at.host.clone(), said: said(&e) },
            _ if e.is_client() => takes_no_password(at),
            _ => failed(at, &e),
        })?;
        Ok(Smtp { connection, host: at.host.clone() })
    }

    pub async fn send(&mut self, mail: &Outgoing) -> Result<(), Failure> {
        self.address(mail).await?;
        // Once the last of it is on its way, only the server's answer tells
        // whether it took the message.
        let handed_over = Cell::new(false);
        let end = iter::from_fn(|| {
            handed_over.set(true);
            None
        });
        let parts = mail.raw.chunks(64 * 1024).chain(end);
        // Ten minutes is what RFC 5321 gives a server to accept a message.
        let patience = Duration::from_secs(600 + mail.raw.len() as u64 / 20_000);
        let lost = |why: String| {
            let error = Error::Lost(self.host.clone(), why);
            if handed_over.get() { Failure::Unsure(error) } else { Failure::NotSent(error) }
        };
        match timeout(patience, self.connection.message_iter(parts)).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) if e.status().is_some() => Err(Failure::NotSent(refusal(&self.host, None, said(&e)))),
            Ok(Err(e)) => Err(lost(said(&e))),
            Err(_) => Err(lost("it stopped answering".into())),
        }
    }

    /// Says who the message is from and for, until the server asks for it.
    async fn address(&mut self, mail: &Outgoing) -> Result<()> {
        let address = |text: &str| {
            let refused = |e| lihua_core::Error::Refused(format!("{text} is no address: {e}"));
            text.parse::<Address>().map_err(refused)
        };
        let from = address(&mail.from)?;
        let recipients = mail.recipients.iter().map(|to| address(to)).collect::<Result<Vec<_>, _>>()?;
        self.command(Mail::new(Some(from), vec![]), None).await?;
        for to in recipients {
            let address = to.to_string();
            self.command(Rcpt::new(to, vec![]), Some(&address)).await?;
        }
        self.command(Data, None).await
    }

    /// `to` is whom the command is about, if it is.
    async fn command(&mut self, command: impl std::fmt::Display, to: Option<&str>) -> Result<()> {
        match answer(&self.host, self.connection.command(command)).await? {
            Ok(_) => Ok(()),
            Err(e) if e.status().is_some() => Err(refusal(&self.host, to, said(&e))),
            Err(e) => Err(Error::Lost(self.host.clone(), said(&e))),
        }
    }

    pub async fn quit(mut self) {
        let _ = timeout(CONNECT, self.connection.quit()).await;
    }
}

#[cfg(test)]
mod tests {
    use lihua_core::{Problem, ProblemKind};

    use super::*;

    #[test]
    fn a_no_is_understood() {
        let kind = |to, said: &str| Problem::from(&refusal("post.example", to, said.into())).kind;
        let amy = Some("amy@pens.example");
        for said in ["550 5.1.1 User unknown", "550 User not found", "553 5.1.3 Not a valid address"] {
            assert_eq!(kind(amy, said), ProblemKind::NoSuchAddress, "{said}");
        }
        for said in ["552 5.3.4 Message too big", "552 Message size exceeds fixed maximum", "550 5.2.3 Too long"] {
            assert_eq!(kind(None, said), ProblemKind::TooLarge, "{said}");
        }
        for said in ["550 5.7.1 Relaying denied", "552 5.2.2 Mailbox full", "552 Mailbox full", "451 Try again later"] {
            assert_eq!(kind(amy, said), ProblemKind::Refused, "{said}");
        }
        assert_eq!(kind(None, "550 Looks like spam"), ProblemKind::Refused);
    }
}
