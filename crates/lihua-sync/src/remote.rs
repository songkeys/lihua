//! A Lihua server, as a device asks it. [`crate::protocol`] has the words.

use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    time::Duration,
};

use lihua_core::{
    Endpoint, Problem, ProblemKind, Security,
    store::{Link, Page, Rows},
};
use miniz_oxide::deflate::compress_to_vec_zlib;
use reqwest::{
    Client, Method, RequestBuilder, Response, StatusCode, Url,
    header::{CONTENT_ENCODING, CONTENT_TYPE},
    redirect::Policy,
};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    Machine,
    net::{self, Error, Result},
    protocol::{Got, Refusal},
};

/// How long the server may take over an answer. When nothing is new it says so
/// after 25 seconds.
const ANSWER: Duration = Duration::from_secs(45);
/// The same for a long answer, or when it has to ask a mail server first.
const ERRAND: Duration = Duration::from_secs(3 * 60);
/// The same for a file.
const FILE: Duration = Duration::from_secs(30 * 60);
/// How much of a file goes up at once, in bytes. Traefik gives a request a
/// minute to get there, and nginx takes no larger one.
const PART: usize = 1 << 20;

pub struct Remote {
    http: Client,
    /// Its address, with a slash at the end.
    url: Url,
    /// The same, to say where something went wrong.
    at: Endpoint,
    token: String,
}

impl Remote {
    pub fn new(Link { server, token, .. }: &Link) -> Result<Remote> {
        let url = address(server)?;
        let at = Endpoint {
            host: host(&url),
            port: url.port_or_known_default().unwrap_or(443),
            security: if url.scheme() == "https" { Security::Tls } else { Security::Plain },
        };
        let http = net::http()?.redirect(Policy::none()).user_agent(concat!("Lihua/", env!("CARGO_PKG_VERSION")));
        let http = http.build().map_err(|error| net::failed(&at, &error))?;
        Ok(Remote { http, url, at, token: token.clone() })
    }

    pub fn host(&self) -> &str {
        &self.at.host
    }

    /// Its address, for a [`Link`].
    pub fn address(&self) -> String {
        self.url.to_string()
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.read(self.ask(self.request(Method::GET, self.to(path))).await?).await
    }

    pub async fn post<T: DeserializeOwned>(&self, path: &str, body: &impl Serialize) -> Result<T> {
        self.read(self.ask(self.request(Method::POST, self.to(path)).json(body)).await?).await
    }

    /// The same for what takes the server a while.
    pub async fn errand<T: DeserializeOwned>(&self, path: &str, body: &impl Serialize) -> Result<T> {
        self.read(self.ask(self.request(Method::POST, self.to(path)).json(body).timeout(ERRAND)).await?).await
    }

    /// Has it keep something in the place of what was there.
    pub async fn put(&self, path: &str, body: &impl Serialize) -> Result<()> {
        self.good(self.ask(self.request(Method::PUT, self.to(path)).json(body)).await?).await.map(drop)
    }

    /// Has something done that has no answer.
    pub async fn tell(&self, method: Method, path: &str) -> Result<()> {
        self.good(self.ask(self.request(method, self.to(path))).await?).await.map(drop)
    }

    /// Has everything deleted that it has of somebody, once what is on its way for them is there.
    pub async fn move_out(&self) -> Result<()> {
        let request = self.request(Method::DELETE, self.to("v1/person")).timeout(ERRAND);
        self.good(self.ask(request).await?).await.map(drop)
    }

    /// What is new since `after`, or the beginning of all there is. The server
    /// waits up to so many seconds for something. `None` when it cannot say
    /// what is new since then.
    pub async fn changes(&self, after: Option<&str>, wait: u64) -> Result<Option<Page>> {
        let mut url = self.to("v1/changes");
        url.query_pairs_mut().append_pair("wait", &wait.to_string()).extend_pairs(after.map(|after| ("after", after)));
        let answer = self.ask(self.request(Method::GET, url)).await?;
        if after.is_some() && answer.status() == StatusCode::GONE {
            return Ok(None);
        }
        self.read(answer).await.map(Some)
    }

    /// Fetches a file.
    pub async fn fetch(&self, id: &str, into: &mut File) -> Result<()> {
        let request = self.request(Method::GET, self.file(id)).timeout(FILE);
        let mut answer = self.good(self.ask(request).await?).await?;
        while let Some(part) = answer.chunk().await.map_err(|error| net::failed(&self.at, &error))? {
            into.write_all(&part).map_err(lihua_core::Error::from)?;
        }
        Ok(())
    }

    /// Hands over a file that goes out with a letter. When only some of it got
    /// there the last time, it goes on from there.
    pub async fn give(&self, id: &str, path: &Path) -> Result<()> {
        let content = fs::read(path).map_err(lihua_core::Error::from)?;
        let (name, size) = (path.file_name().unwrap_or_default().to_string_lossy(), content.len().to_string());
        let mut from = 0;
        loop {
            let rest = content.get(from..).ok_or_else(|| Error::NotLihua(self.at.host.clone()))?;
            let part = &rest[..rest.len().min(PART)];
            let mut url = self.file(id);
            url.query_pairs_mut().extend_pairs([("name", &*name), ("from", &from.to_string()), ("size", &size)]);
            let give = async || {
                let request = self.request(Method::PUT, url.clone()).timeout(ERRAND).body(part.to_vec());
                self.read::<Got>(self.ask(request).await?).await
            };
            from = insist(give).await?.bytes as usize;
            if from == content.len() {
                return Ok(());
            }
        }
    }

    /// Hands over a part of a store that moves there. Packed it is a fraction of
    /// that, and most connections are slower on the way up.
    pub async fn give_rows(&self, rows: &Rows) -> Result<()> {
        let packed = compress_to_vec_zlib(&serde_json::to_vec(rows).map_err(lihua_core::Error::from)?, 6);
        let give = async || {
            let request = self.request(Method::POST, self.to("v1/rows")).timeout(ERRAND).body(packed.clone());
            let request = request.header(CONTENT_TYPE, "application/json").header(CONTENT_ENCODING, "deflate");
            self.good(self.ask(request).await?).await.map(drop)
        };
        insist(give).await
    }

    fn to(&self, path: &str) -> Url {
        self.url.join(path).expect("a path")
    }

    fn file(&self, id: &str) -> Url {
        let mut url = self.to("v1/files");
        url.path_segments_mut().expect("an address with a path").push(id);
        url
    }

    fn request(&self, method: Method, url: Url) -> RequestBuilder {
        let request = self.http.request(method, url).timeout(ANSWER);
        if self.token.is_empty() { request } else { request.bearer_auth(&self.token) }
    }

    async fn ask(&self, request: RequestBuilder) -> Result<Response> {
        let error = match request.send().await {
            Ok(answer) => return Ok(answer),
            Err(error) => net::failed(&self.at, &error),
        };
        if let Error::Unreachable(host, port) = &error {
            // Perhaps there is not even such a host.
            net::look_up(host, *port, &Machine::Own).await?;
        }
        Err(error)
    }

    /// The answer, if it is what was asked for.
    async fn good(&self, answer: Response) -> Result<Response> {
        let (status, host) = (answer.status(), self.at.host.clone());
        if status.is_success() {
            return Ok(answer);
        }
        if status.is_server_error() {
            // It may be the proxy in front of it that says so.
            return Err(Error::Lost(host, format!("it answered {status}")));
        }
        Err(match answer.json::<Refusal>().await.map(Problem::from) {
            Ok(problem) => Error::Told(Problem { host: problem.host.or(Some(host)), ..problem }),
            // Many a proxy takes less than the server behind it.
            Err(_) if status == StatusCode::PAYLOAD_TOO_LARGE => {
                let text = format!("this is larger than {host} takes");
                Error::Told(Problem { kind: ProblemKind::Other, host: Some(host), said: None, text })
            }
            Err(_) => Error::NotLihua(host),
        })
    }

    async fn read<T: DeserializeOwned>(&self, answer: Response) -> Result<T> {
        let answer = self.good(answer).await?.bytes().await.map_err(|error| net::failed(&self.at, &error))?;
        serde_json::from_slice(&answer).map_err(|_| Error::NotLihua(self.at.host.clone()))
    }
}

/// Asks again when the connection broke and nobody knows whether the server
/// heard. Only for what does no harm twice.
pub async fn insist<T>(ask: impl AsyncFn() -> Result<T>) -> Result<T> {
    match ask().await {
        Err(Error::Lost(..)) => ask().await,
        answer => answer,
    }
}

/// The address of a server, the way somebody types it.
fn address(typed: &str) -> Result<Url> {
    let typed = typed.trim();
    let unknown = || Error::Unknown(typed.to_owned());
    let whole = if typed.contains("://") { typed.to_owned() } else { format!("https://{typed}") };
    let mut url = Url::parse(&whole).ok().filter(Url::has_host).ok_or_else(unknown)?;
    let is_here = net::is_here(&host(&url));
    if is_here && !typed.contains("://") {
        url.set_scheme("http").map_err(|()| unknown())?;
    }
    match url.scheme() {
        "https" => {}
        "http" if is_here => {}
        "http" => return Err(Error::Insecure(host(&url), net::ONLY_HERE.into())),
        _ => return Err(unknown()),
    }
    url.set_query(None);
    url.set_fragment(None);
    if !url.path().ends_with('/') {
        url.set_path(&format!("{}/", url.path()));
    }
    Ok(url)
}

/// Its host, with an IPv6 address the way the system wants it.
fn host(url: &Url) -> String {
    url.host_str().unwrap_or_default().trim_matches(['[', ']']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_read_as_it_is_typed() {
        for (typed, meant) in [
            ("mail.lihua.example", "https://mail.lihua.example/"),
            (" https://lihua.example/mail?from=chat ", "https://lihua.example/mail/"),
            ("lihua.example:8443", "https://lihua.example:8443/"),
            ("127.0.0.1:8420", "http://127.0.0.1:8420/"),
            ("http://[::1]:8420", "http://[::1]:8420/"),
        ] {
            assert_eq!(address(typed).unwrap().as_str(), meant);
        }
        assert!(matches!(address("http://mail.lihua.example"), Err(Error::Insecure(..))));
        for typed in ["", "ftp://lihua.example", "my server"] {
            assert!(matches!(address(typed), Err(Error::Unknown(_))), "{typed}");
        }
    }
}
