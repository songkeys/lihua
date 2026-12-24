//! Connections to servers, and what to tell the user when one fails.

use std::{
    error::Error as StdError,
    fmt::Debug,
    future::Future,
    io,
    net::{IpAddr, SocketAddr},
    sync::{Arc, LazyLock},
    time::Duration,
};

use lihua_core::{Endpoint, Problem, ProblemKind, Security};
use rustls::{
    CertificateError, ClientConfig, OtherError,
    crypto::{CryptoProvider, ring},
    pki_types::ServerName,
};
use rustls_platform_verifier::BuilderVerifierExt;
use socket2::{SockRef, TcpKeepalive};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpStream, lookup_host},
    time::timeout,
};
use tokio_rustls::TlsConnector;

use crate::Machine;

/// How long an address may take to answer at all.
pub const CONNECT: Duration = Duration::from_secs(10);
/// How long a server may take to say hello.
const HELLO: Duration = Duration::from_secs(30);
/// How long a server may take over one answer.
const ANSWER: Duration = Duration::from_secs(120);
/// Why others may not.
pub const ONLY_HERE: &str = "only a server on this machine may do without encryption";

/// Why a server could not be used, in words the user can act on.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot find {0}: check its name, and whether this machine is online")]
    Unknown(String),
    #[error("{0} does not answer on port {1}")]
    Unreachable(String, u16),
    /// This is a server, and that is on its own network.
    #[error("{0} is not on the open internet, and this server connects to nothing else")]
    Private(String),
    #[error("the certificate of {0} cannot be trusted: {1}")]
    Certificate(String, String),
    #[error("no secure connection to {0}: {1}")]
    Insecure(String, String),
    #[error(
        "{host} refused the user name or password. Many services want an app password, made in the account's settings, instead of the account's own. The server said: {said}"
    )]
    Password { host: String, said: String },
    #[error("{0} lets apps in only through a sign-in page of its own, which Lihua cannot do yet")]
    NoPasswords(String),
    #[error("there is no password for this account; enter it again")]
    NoPassword,
    #[error("the keychain did not work: {0}")]
    Keychain(String),
    /// The server is there and said no.
    #[error("{0} said no: {1}")]
    Refused(String, String),
    /// It does not show a mailbox that is needed, and does not make it either.
    #[error("{0} shows no mailbox {1}: {2}")]
    Hidden(String, &'static str, String),
    #[error("the connection to {0} broke: {1}")]
    Lost(String, String),
    #[error("{0} does not answer the way a Lihua server does; check the address")]
    NotLihua(String),
    /// A Lihua server did not do it, and said why.
    #[error("{}", .0.text)]
    Told(Problem),
    #[error(transparent)]
    Store(#[from] lihua_core::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl From<&Error> for Problem {
    fn from(error: &Error) -> Problem {
        let (kind, host, said) = match error {
            Error::Unknown(host) => (ProblemKind::Unknown, Some(host), None),
            Error::Unreachable(host, _) => (ProblemKind::Unreachable, Some(host), None),
            Error::Private(host) => (ProblemKind::Private, Some(host), None),
            Error::Certificate(host, _) => (ProblemKind::Certificate, Some(host), None),
            Error::Insecure(host, _) => (ProblemKind::Insecure, Some(host), None),
            Error::Password { host, said } => (ProblemKind::Password, Some(host), Some(said)),
            Error::NoPasswords(host) => (ProblemKind::NoPasswords, Some(host), None),
            Error::NoPassword => (ProblemKind::NoPassword, None, None),
            Error::Keychain(said) => (ProblemKind::Keychain, None, Some(said)),
            Error::Refused(host, said) => (ProblemKind::Refused, Some(host), Some(said)),
            Error::Hidden(host, ..) => (ProblemKind::Hidden, Some(host), None),
            Error::Lost(host, _) => (ProblemKind::Lost, Some(host), None),
            Error::NotLihua(host) => (ProblemKind::NotLihua, Some(host), None),
            Error::Told(problem) => return problem.clone(),
            Error::Store(_) => (ProblemKind::Other, None, None),
        };
        Problem { kind, host: host.cloned(), said: said.cloned(), text: error.to_string() }
    }
}

impl From<Error> for lihua_core::Error {
    fn from(error: Error) -> Self {
        match error {
            Error::Store(error) => error,
            error => lihua_core::Error::Refused(error.to_string()),
        }
    }
}

/// A connection, with TLS around it or without.
pub trait Transport: AsyncRead + AsyncWrite + Unpin + Send + Debug {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + Debug> Transport for T {}
pub type Stream = Box<dyn Transport>;

/// Whether a host is this machine itself.
pub fn is_here(host: &str) -> bool {
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub async fn connect(at: &Endpoint, machine: &Machine) -> Result<TcpStream> {
    if at.security == Security::Plain && !is_here(&at.host) {
        return Err(Error::Insecure(at.host.clone(), ONLY_HERE.into()));
    }
    for address in look_up(&at.host, at.port, machine).await? {
        if let Ok(Ok(stream)) = timeout(CONNECT, TcpStream::connect(address)).await {
            // Without it a connection that waits for mail does not notice
            // that the network has changed under it.
            let probe = TcpKeepalive::new().with_time(Duration::from_secs(60)).with_interval(Duration::from_secs(15));
            let _ = SockRef::from(&stream).set_tcp_keepalive(&probe);
            let _ = stream.set_nodelay(true);
            return Ok(stream);
        }
    }
    Err(Error::Unreachable(at.host.clone(), at.port))
}

/// The addresses of a host that this machine may connect to.
pub async fn look_up(host: &str, port: u16, machine: &Machine) -> Result<Vec<SocketAddr>> {
    let found = timeout(CONNECT, lookup_host((host, port))).await;
    let Ok(Ok(found)) = found else { return Err(Error::Unknown(host.to_owned())) };
    let mut found: Vec<_> = found.collect();
    found.retain(|address| machine.may_reach(address.ip()));
    if found.is_empty() { Err(Error::Private(host.to_owned())) } else { Ok(found) }
}

/// What encrypts every connection.
#[expect(deprecated, reason = "it lacks post-quantum key exchange; the one that has it needs a C library built")]
pub fn crypto() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

/// How. A certificate counts when the system trusts it.
fn encryption() -> Result<Arc<ClientConfig>, rustls::Error> {
    static CONFIG: LazyLock<Result<Arc<ClientConfig>, rustls::Error>> = LazyLock::new(|| {
        let config = ClientConfig::builder_with_provider(crypto())
            .with_safe_default_protocol_versions()?
            .with_platform_verifier()?
            .with_no_client_auth();
        Ok(Arc::new(config))
    });
    CONFIG.clone()
}

/// A client for HTTP, to be told where it may go.
pub fn http() -> Result<reqwest::ClientBuilder> {
    let config = encryption().map_err(|e| Error::Insecure("this machine".into(), e.to_string()))?;
    Ok(reqwest::Client::builder().tls_backend_preconfigured((*config).clone()).connect_timeout(CONNECT))
}

pub async fn secure(stream: impl Transport + 'static, at: &Endpoint) -> Result<Stream> {
    let insecure = |why: String| Error::Insecure(at.host.clone(), why);
    let config = encryption().map_err(|e| insecure(e.to_string()))?;
    let name = ServerName::try_from(at.host.clone()).map_err(|e| insecure(e.to_string()))?;
    match greeting(at, TlsConnector::from(config).connect(name, stream)).await? {
        Ok(stream) => Ok(Box::new(stream)),
        Err(error) => Err(tls(at, &error).unwrap_or_else(|| Error::Lost(at.host.clone(), error.to_string()))),
    }
}

/// Why a request over HTTP did not get an answer.
pub fn failed(at: &Endpoint, error: &reqwest::Error) -> Error {
    if let Some(error) = tls(at, error) {
        return error;
    }
    if error.is_connect() {
        return Error::Unreachable(at.host.clone(), at.port);
    }
    if error.is_timeout() {
        return Error::Lost(at.host.clone(), "it stopped answering".into());
    }
    let mut why: &dyn StdError = error;
    while let Some(cause) = why.source() {
        why = cause;
    }
    Error::Lost(at.host.clone(), why.to_string())
}

/// The TLS failure in an error, however deep a library has wrapped it.
pub fn tls(at: &Endpoint, error: &(dyn StdError + 'static)) -> Option<Error> {
    let mut error = error;
    loop {
        match error.downcast_ref::<rustls::Error>() {
            Some(rustls::Error::InvalidCertificate(why)) => {
                let why = match why {
                    CertificateError::NotValidForName => "it is for another name".to_owned(),
                    // The system's own words.
                    CertificateError::Other(OtherError(said)) => said.to_string(),
                    why => why.to_string(),
                };
                return Some(Error::Certificate(at.host.clone(), why));
            }
            Some(rustls::Error::InvalidMessage(_)) if at.security == Security::Tls => {
                return Some(Error::Insecure(at.host.clone(), format!("port {} does not begin with TLS", at.port)));
            }
            Some(why) => return Some(Error::Insecure(at.host.clone(), why.to_string())),
            None => {}
        }
        let inside = error.downcast_ref::<io::Error>().and_then(io::Error::get_ref);
        error = match inside {
            Some(inside) => inside,
            None => error.source()?,
        };
    }
}

/// What is wrong when a server says beforehand that it takes no password.
pub fn takes_no_password(at: &Endpoint) -> Error {
    match at.security {
        Security::Plain => Error::Insecure(at.host.clone(), "it takes no password without encryption".into()),
        _ => Error::NoPasswords(at.host.clone()),
    }
}

/// Waits for a server to say hello. One that waits for TLS to begin never
/// does.
pub async fn greeting<T>(at: &Endpoint, work: impl Future<Output = T>) -> Result<T> {
    timeout(HELLO, work).await.map_err(|_| Error::Unreachable(at.host.clone(), at.port))
}

/// Waits for `work` as long as a server may take.
pub async fn answer<T>(host: &str, work: impl Future<Output = T>) -> Result<T> {
    timeout(ANSWER, work).await.map_err(|_| Error::Lost(host.to_owned(), "it stopped answering".into()))
}
