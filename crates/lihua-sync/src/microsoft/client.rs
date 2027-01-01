//! Questions to Microsoft Graph, and the tokens that they go with.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    env,
    sync::{LazyLock, Mutex},
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use lihua_core::{Account, Endpoint, Security, now};
use reqwest::{
    Method, RequestBuilder, Response,
    header::{CONTENT_RANGE, RETRY_AFTER},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::time::{Instant, sleep, timeout};
use tracing::warn;

use crate::{
    Shared,
    net::{self, Error, Result, answer, failed},
};

/// Lihua's registration at Microsoft. No secret comes with it: what is on every
/// user's computer is none.
pub const LIHUA: &str = "e58becd5-a8c8-45e0-9247-d94557d5f1e4";
/// What Lihua asks the user for.
pub const SCOPES: &str = "openid profile offline_access User.Read Mail.ReadWrite Mail.Send";

/// Who it is that says no, for the user.
pub const NAME: &str = "Microsoft";
/// Who lets people in, and who has their mail.
pub const DOOR: &str = "login.microsoftonline.com";
pub const HOST: &str = "graph.microsoft.com";

/// Where the two answer. In tests one stands in for both.
static STAND_IN: LazyLock<Option<String>> = LazyLock::new(|| env::var("LIHUA_MICROSOFT").ok());
pub static AUTHORITY: LazyLock<String> = LazyLock::new(|| format!("{}/common/oauth2/v2.0", origin(DOOR)));
static GRAPH: LazyLock<String> = LazyLock::new(|| format!("{}/v1.0", origin(HOST)));

fn origin(host: &str) -> String {
    STAND_IN.clone().unwrap_or_else(|| format!("https://{host}"))
}

/// Has messages called the same wherever they are moved to.
pub const STEADY: &str = "IdType=\"ImmutableId\"";
/// How many questions go in one request.
pub const TOGETHER: usize = 20;
/// How long one answer may take.
const ANSWER: Duration = Duration::from_secs(120);
/// For how long a question is asked again that Microsoft puts off: it answers only
/// so many about one mailbox at a time.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// The tokens that questions go with, by those that they were had for, each with when
/// it ends. One is good for an hour, and for everybody who asks something meanwhile.
static TOKENS: Mutex<BTreeMap<String, (String, i64)>> = Mutex::new(BTreeMap::new());

/// What Microsoft gives to whoever may come in.
#[derive(Deserialize)]
pub struct Tokens {
    access_token: String,
    /// In seconds.
    expires_in: i64,
    /// What gets new ones: it is as good as a password.
    refresh_token: String,
    id_token: String,
}

/// Whose tokens they are.
#[derive(Deserialize)]
pub struct Claims {
    pub tid: String,
    pub oid: String,
    #[serde(default)]
    pub name: String,
}

impl Tokens {
    /// Asks for them with what the user has brought back from Microsoft's page, or
    /// with what came with the last ones.
    pub async fn ask(http: &reqwest::Client, with: &[(&str, &str)]) -> Result<Tokens> {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct No {
            error: String,
            error_description: String,
        }
        let form = [&[("client_id", LIHUA), ("scope", SCOPES)], with].concat();
        let asked = async {
            let response = http.post(format!("{}/token", *AUTHORITY)).form(&form).send().await?;
            Ok((response.status(), response.bytes().await?))
        };
        let (status, body) = answer(DOOR, asked).await?.map_err(|error| failed(&https(DOOR), &error))?;
        if status.is_success() {
            return read(DOOR, &body);
        }
        let No { error, error_description } = serde_json::from_slice(&body).unwrap_or_default();
        let said = in_short(&error_description).unwrap_or_else(|| format!("{status} {error}"));
        Err(match &*error {
            "invalid_grant" | "interaction_required" => Error::Expired(said),
            _ => Error::Refused(NAME.into(), said),
        })
    }

    /// They come straight from Microsoft, so nobody else has written this.
    pub fn claims(&self) -> Result<Claims> {
        let claims = self.id_token.split('.').nth(1).and_then(|part| URL_SAFE_NO_PAD.decode(part).ok());
        read(DOOR, &claims.unwrap_or_default())
    }

    /// Has them at hand for the next questions, and gives what to keep.
    pub fn note(self) -> String {
        let mut known = TOKENS.lock().unwrap();
        known.retain(|_, (_, until)| *until > now());
        // It must not end halfway through something.
        let until = now() + (self.expires_in - 300) * 1000;
        known.insert(self.refresh_token.clone(), (self.access_token, until));
        self.refresh_token
    }
}

/// What Microsoft says about a sign-in that did not work, without the numbers that
/// follow: only Microsoft can do something with those.
pub fn in_short(said: &str) -> Option<String> {
    let said = said.split(" Trace ID:").next()?.trim();
    (!said.is_empty()).then(|| said.to_owned())
}

fn https(host: &str) -> Endpoint {
    Endpoint { host: host.into(), port: 443, security: Security::Tls }
}

fn read<T: DeserializeOwned>(host: &str, body: &[u8]) -> Result<T> {
    serde_json::from_slice(body).map_err(|error| Error::Lost(host.into(), error.to_string()))
}

/// Microsoft did not do something, and said why.
#[derive(Debug)]
pub struct No {
    status: u16,
    code: String,
    said: String,
    /// When the same question may be answered.
    pub pause: Duration,
}

impl No {
    fn read(status: u16, after: Option<&str>, body: &Value) -> No {
        let [code, said] = ["code", "message"].map(|key| body["error"][key].as_str().unwrap_or_default().to_owned());
        let said = if said.is_empty() { format!("{status} {code}").trim().to_owned() } else { said };
        let pause = after.and_then(|seconds| seconds.parse().ok()).unwrap_or(5);
        No { status, code, said, pause: Duration::from_secs(pause) }
    }

    /// It has had too many questions, or is in trouble. The same code can also mean
    /// that no more letters may leave today.
    pub fn may_pass(&self) -> bool {
        matches!(self.status, 429 | 503 | 504) && self.code != "ErrorExceededMessageLimit"
    }

    /// Nobody can tell from it whether something was done.
    pub fn is_vague(&self) -> bool {
        matches!(self.status, 500 | 502 | 504)
    }

    /// What it was about is not there, or was deleted before.
    pub fn is_gone(&self) -> bool {
        self.status == 404 || self.code == "ErrorCannotDeleteObject"
    }

    /// It is about this one thing, and would be the same the next time.
    pub fn is_final(&self) -> bool {
        matches!(self.status, 400..500) && !matches!(self.status, 401 | 429)
    }
}

impl From<No> for Error {
    fn from(No { status, code, said, .. }: No) -> Error {
        match status {
            _ if status == 413 || code == "ErrorMessageSizeExceeded" => Error::TooLarge(NAME.into(), said),
            401 => Error::Expired(said),
            _ => Error::Refused(NAME.into(), said),
        }
    }
}

/// Why a question has no answer.
#[derive(Debug)]
pub enum Fault {
    No(No),
    Other(Error),
}

impl From<Error> for Fault {
    fn from(error: Error) -> Fault {
        Fault::Other(error)
    }
}

impl From<Fault> for Error {
    fn from(fault: Fault) -> Error {
        match fault {
            Fault::No(no) => no.into(),
            Fault::Other(error) => error,
        }
    }
}

/// One of many questions.
pub struct Ask {
    pub method: &'static str,
    pub path: String,
    pub body: Value,
}

impl Ask {
    pub fn get(path: String) -> Ask {
        Ask { method: "GET", path, body: Value::Null }
    }
}

/// A part of a list.
pub struct Page<T> {
    pub entries: Vec<T>,
    /// Where the next part is.
    pub next: Option<String>,
    /// After the last part of some lists, where to ask later what has changed.
    pub changes: Option<String>,
}

/// Asks what somebody may ask who has signed in at Microsoft.
pub struct Client<'a> {
    http: reqwest::Client,
    /// What gets new tokens.
    refresh: RefCell<String>,
    /// Where that is kept.
    home: Option<(&'a Shared, &'a Account)>,
    /// How many bytes have come.
    pub read: Cell<u64>,
}

impl<'a> Client<'a> {
    /// Gets a token first, so that whatever keeps it out shows now.
    pub async fn sign_in(refresh: String, home: Option<(&'a Shared, &'a Account)>) -> Result<Client<'a>> {
        let client = Client { http: http()?, refresh: RefCell::new(refresh), home, read: Cell::new(0) };
        client.token().await?;
        Ok(client)
    }

    /// What lets a question in.
    pub async fn token(&self) -> Result<String> {
        let refresh = self.refresh.borrow().clone();
        let known = TOKENS.lock().unwrap().get(&refresh).filter(|(_, until)| *until > now()).cloned();
        if let Some((token, _)) = known {
            return Ok(token);
        }
        let new = Tokens::ask(&self.http, &[("grant_type", "refresh_token"), ("refresh_token", &refresh)]).await?;
        let (token, next) = (new.access_token.clone(), new.note());
        if let Some((shared, account)) = self.home.filter(|_| next != refresh) {
            // The one before is good for a while yet.
            if let Err(error) = shared.keep_password(account, &next).await {
                warn!(account = account.id, "what signs in at Microsoft from now on is not kept: {error}");
            }
        }
        self.refresh.replace(next);
        Ok(token)
    }

    /// A question about what is at this path in Graph.
    pub fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.prefer(method, path, STEADY)
    }

    pub fn prefer(&self, method: Method, path: &str, how: &str) -> RequestBuilder {
        self.http.request(method, format!("{}{path}", *GRAPH)).header("Prefer", how)
    }

    /// Asks once, and with another token if this one was over before its time.
    pub async fn once(&self, request: &RequestBuilder, patience: Duration) -> Result<Response, Fault> {
        let request = || request.try_clone().expect("all of it is here");
        match self.ask_as_is(request().bearer_auth(self.token().await?), patience).await {
            Err(Fault::No(No { status: 401, .. })) => {}
            answered => return answered,
        }
        TOKENS.lock().unwrap().remove(&*self.refresh.borrow());
        self.ask_as_is(request().bearer_auth(self.token().await?), patience).await
    }

    async fn ask_as_is(&self, request: RequestBuilder, patience: Duration) -> Result<Response, Fault> {
        let sent = timeout(patience, request.send()).await;
        let sent = sent.map_err(|_| Error::Lost(HOST.into(), "it stopped answering".into()))?;
        let response = sent.map_err(|error| failed(&https(HOST), &error))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let after = response.headers().get(RETRY_AFTER).and_then(|after| after.to_str().ok()).map(str::to_owned);
        let said = serde_json::from_slice(&self.body(response).await?).unwrap_or_default();
        Err(Fault::No(No::read(status.as_u16(), after.as_deref(), &said)))
    }

    /// Puts a part of a file where Microsoft wants it. The address says who may.
    pub async fn upload(&self, to: &str, range: String, part: &[u8]) -> Result<(), Fault> {
        let request = self.http.put(to).header(CONTENT_RANGE, range).body(part.to_vec());
        self.ask_as_is(request, ANSWER).await.map(drop)
    }

    /// Asks until there is an answer, for as long as that is worth it.
    async fn send(&self, request: RequestBuilder) -> Result<Response, Fault> {
        let since = Instant::now();
        loop {
            match self.once(&request, ANSWER).await {
                Err(Fault::No(no)) if no.may_pass() && since.elapsed() + no.pause < PATIENCE => sleep(no.pause).await,
                answered => return answered,
            }
        }
    }

    async fn body(&self, response: Response) -> Result<Vec<u8>> {
        let body = answer(HOST, response.bytes()).await?.map_err(|error| failed(&https(HOST), &error))?;
        self.read.update(|read| read + body.len() as u64);
        Ok(body.into())
    }

    /// Asks something that is answered in JSON.
    pub async fn ask<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, Fault> {
        let body = self.body(self.send(request).await?).await?;
        // Sometimes there is nothing more to say.
        Ok(read(HOST, if body.is_empty() { b"null" } else { &body })?)
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Fault> {
        self.ask(self.request(Method::GET, path)).await
    }

    pub async fn post<T: DeserializeOwned>(&self, path: &str, body: &Value) -> Result<T, Fault> {
        self.ask(self.request(Method::POST, path).json(body)).await
    }

    /// A message the way it goes over the wire, or so much of it.
    pub async fn raw(&self, name: &str, most: Option<u32>) -> Result<Vec<u8>, Fault> {
        let mut response = self.send(self.request(Method::GET, &format!("/me/messages/{name}/$value"))).await?;
        let (mut raw, most) = (vec![], most.map_or(usize::MAX, |most| most as usize));
        while raw.len() < most {
            let part = answer(HOST, response.chunk()).await?.map_err(|error| failed(&https(HOST), &error))?;
            let Some(part) = part else { break };
            raw.extend_from_slice(&part);
        }
        self.read.update(|read| read + raw.len() as u64);
        raw.truncate(most);
        Ok(raw)
    }

    /// A part of a list, of this size at most.
    pub async fn page<T: DeserializeOwned>(&self, path: &str, size: usize) -> Result<Page<T>, Fault> {
        self.part(path, &format!("{STEADY}, odata.maxpagesize={size}")).await
    }

    /// A part of a list, the way that is preferred.
    pub async fn part<T: DeserializeOwned>(&self, path: &str, how: &str) -> Result<Page<T>, Fault> {
        #[derive(Deserialize)]
        struct Said<T> {
            value: Vec<T>,
            #[serde(rename = "@odata.nextLink")]
            next: Option<String>,
            #[serde(rename = "@odata.deltaLink")]
            changes: Option<String>,
        }
        let Said { value, next, changes } = self.ask(self.prefer(Method::GET, path, how)).await?;
        let [next, changes] = [next, changes].map(|link| link.as_deref().map(onwards).transpose());
        Ok(Page { entries: value, next: next?, changes: changes? })
    }

    /// Asks many things in few requests, and gives what there is to say to each.
    pub async fn all(&self, asks: &[Ask]) -> Result<Vec<Result<Value, No>>, Fault> {
        let mut answers: Vec<_> = asks.iter().map(|_| Err(No::read(0, None, &Value::Null))).collect();
        let (since, mut left) = (Instant::now(), (0..asks.len()).collect::<Vec<_>>());
        while !left.is_empty() {
            for some in left.chunks(TOGETHER) {
                let ask = |at: &usize| {
                    let Ask { method, path, body } = &asks[*at];
                    let mut ask =
                        json!({ "id": at.to_string(), "method": method, "url": path, "headers": { "Prefer": STEADY } });
                    if !body.is_null() {
                        ask["headers"]["Content-Type"] = json!("application/json");
                        ask["body"] = body.clone();
                    }
                    ask
                };
                let asked = json!({ "requests": some.iter().map(ask).collect::<Vec<_>>() });
                let mut said: Value = self.post("/$batch", &asked).await?;
                // They come in any order.
                for one in said["responses"].as_array_mut().into_iter().flatten() {
                    let at = one["id"].as_str().and_then(|id| id.parse::<usize>().ok());
                    let Some(place) = at.and_then(|at| answers.get_mut(at)) else { continue };
                    *place = match one["status"].as_u64().unwrap_or_default() as u16 {
                        200..300 => Ok(one["body"].take()),
                        status => Err(No::read(status, one["headers"]["Retry-After"].as_str(), &one["body"])),
                    };
                }
            }
            left.retain(|at| answers[*at].as_ref().is_err_and(No::may_pass));
            let pauses = left.iter().filter_map(|at| answers[*at].as_ref().err()).map(|no| no.pause);
            let Some(pause) = pauses.max().filter(|pause| since.elapsed() + *pause < PATIENCE) else { break };
            sleep(pause).await;
        }
        Ok(answers)
    }
}

pub fn http() -> Result<reqwest::Client> {
    let http = net::http()?.user_agent(concat!("Lihua/", env!("CARGO_PKG_VERSION")));
    http.build().map_err(|error| failed(&https(HOST), &error))
}

/// Where a link leads to in Graph. With its token a question goes nowhere else.
fn onwards(link: &str) -> Result<String> {
    let path = link.strip_prefix(&**GRAPH);
    path.map(str::to_owned).ok_or_else(|| Error::Lost(HOST.into(), format!("it leads somewhere else: {link}")))
}
