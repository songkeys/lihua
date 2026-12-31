//! Signing in at Microsoft: the user does it on Microsoft's own page in their
//! browser, and Lihua gets a token that lets it in from then on.

use std::{
    collections::HashMap,
    net::{Ipv4Addr, Ipv6Addr, TcpListener},
    sync::LazyLock,
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use lihua_core::{Microsoft, Problem, Server};
use percent_encoding::percent_decode_str;
use reqwest::Url;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    select,
    sync::{Notify, mpsc::unbounded_channel},
    task::spawn_local,
    time::timeout,
};

use super::client::{AUTHORITY, Claims, Client, DOOR, Fault, LIHUA, NAME, SCOPES, Tokens, http, in_short};
use crate::{
    HEAD, block_on,
    net::{Error, Result},
    sign_in::SignIn,
};

/// The one that stands for all personal accounts.
const PEOPLE: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";
/// Where an administrator lets everybody of their company or school use Lihua. Not all
/// of them have to be asked. Microsoft sends them on to a page of Lihua's.
pub static APPROVAL: LazyLock<String> = LazyLock::new(|| {
    format!(
        "https://{DOOR}/organizations/v2.0/adminconsent?client_id={LIHUA}\
         &scope=https://graph.microsoft.com/.default&redirect_uri=https://lihua.app/approved"
    )
});
/// What the browser shows to whoever is done there.
const DONE: &str = include_str!("done.html");
/// The most that a browser says to come here.
const REQUEST: usize = 32 << 10;

/// Has Microsoft let somebody in with their token. Gives a new one, and says who
/// Microsoft takes them for and what the address of their mailbox is.
pub async fn check(new: SignIn) -> Result<SignIn> {
    let with = [("grant_type", "refresh_token"), ("refresh_token", &*new.password)];
    let theirs = whose(Tokens::ask(&http()?, &with).await?).await?;
    Ok(SignIn { id: new.id, name: new.name, ..theirs })
}

async fn whose(tokens: Tokens) -> Result<SignIn> {
    let Claims { tid: tenant, oid: user, name } = tokens.claims()?;
    let password = tokens.note();
    let email = address(&Client::sign_in(password.clone(), None).await?, &tenant).await?;
    let server = Server::Microsoft { microsoft: Microsoft { tenant, user } };
    Ok(SignIn { id: None, email, name, password, server })
}

async fn address(client: &Client<'_>, tenant: &str) -> Result<String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Me {
        mail: Option<String>,
        user_principal_name: String,
    }
    let Me { mail, user_principal_name } = client.get("/me?$select=mail,userPrincipalName").await?;
    let theirs = mail.unwrap_or(user_principal_name);
    let inbox: Value = match client.get("/me/mailFolders/inbox?$select=id").await {
        Err(Fault::No(no)) if no.is_final() => return Err(Error::NoMailbox(theirs)),
        inbox => inbox?,
    };
    if tenant != PEOPLE {
        return Ok(theirs);
    }
    // People sign in with whatever address they have. If it is from elsewhere, there
    // is a mailbox all the same, whose own address nobody has chosen and which gets
    // no mail.
    let own = inbox["@odata.context"].as_str().and_then(|context| context.split('\'').nth(1)).unwrap_or(&theirs);
    let own = percent_decode_str(own).decode_utf8_lossy();
    let number = own.strip_prefix("outlook_").and_then(|own| own.strip_suffix("@outlook.com"));
    match number {
        Some(number) if number.len() == 16 && number.bytes().all(|b| b.is_ascii_hexdigit()) => {
            Err(Error::NoMailbox(theirs))
        }
        _ => Ok(own.into_owned()),
    }
}

/// The page on which somebody signs in there. It sends them back to Lihua.
pub struct MicrosoftPage {
    pub address: String,
    /// Where they come back to.
    back: String,
    /// What hears of it, if that is on this computer.
    listeners: Vec<TcpListener>,
    /// It comes back with them. Nobody else knows it, and could send them here.
    state: String,
    /// It shows Microsoft that whoever asks for the token has sent them there.
    verifier: String,
    left: Notify,
}

impl MicrosoftPage {
    /// The page for whoever has this address, as far as they say. They come back to a port
    /// of this computer, or by a link into the app: a phone hears nothing while they are in
    /// their browser.
    pub fn of(email: &str, link: Option<String>) -> lihua_core::Result<MicrosoftPage> {
        let mut listeners = vec![];
        let back = match link {
            Some(link) => link,
            None => {
                listeners.push(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?);
                let port = listeners[0].local_addr()?.port();
                // A browser may look for this computer at its other address first.
                listeners.extend(TcpListener::bind((Ipv6Addr::LOCALHOST, port)));
                format!("http://localhost:{port}")
            }
        };
        let [state, verifier] = [(); 2].map(|()| {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes).expect("every system has random numbers");
            URL_SAFE_NO_PAD.encode(bytes)
        });
        let mut page = Url::parse(&format!("{}/authorize", *AUTHORITY)).expect("it is written right here");
        page.query_pairs_mut().extend_pairs([
            ("client_id", LIHUA),
            ("scope", SCOPES),
            ("response_type", "code"),
            ("response_mode", "query"),
            ("redirect_uri", &back),
            ("state", &state),
            ("code_challenge", &URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier))),
            ("code_challenge_method", "S256"),
            if email.is_empty() { ("prompt", "select_account") } else { ("login_hint", email) },
        ]);
        Ok(MicrosoftPage { address: page.into(), back, listeners, state, verifier, left: Notify::new() })
    }

    /// Waits until they are back, and gives what signs them in from now on. `None` if
    /// they have thought better of it there, or after [`MicrosoftPage::leave`].
    pub fn wait(&self) -> Result<Option<SignIn>, Problem> {
        let signed_in = block_on(async {
            select! {
                () = self.left.notified() => Ok(None),
                signed_in = async { self.let_in(self.come_back().await?).await } => signed_in,
            }
        });
        signed_in.map_err(|error| Problem::from(&error))
    }

    /// The same for whoever is back by the link, which says how it went.
    pub fn came(&self, link: &str) -> Result<Option<SignIn>, Problem> {
        let said = Url::parse(link).ok().and_then(|link| said(&link, &self.state));
        said.map_or(Ok(None), |said| block_on(self.let_in(said))).map_err(|error| Problem::from(&error))
    }

    /// Nobody waits for them any longer.
    pub fn leave(&self) {
        self.left.notify_one();
    }

    async fn come_back(&self) -> Result<HashMap<String, String>> {
        let (tell, mut told) = unbounded_channel();
        for listener in &self.listeners {
            let listener = listener.try_clone().and_then(|copy| {
                // Not before: on Windows a copy does not know of it, and nothing else would
                // happen here until the next one comes.
                copy.set_nonblocking(true)?;
                tokio::net::TcpListener::from_std(copy)
            });
            let (listener, tell, state) =
                (listener.map_err(lihua_core::Error::from)?, tell.clone(), self.state.clone());
            spawn_local(async move {
                while let Ok((browser, _)) = listener.accept().await {
                    let (tell, state) = (tell.clone(), state.clone());
                    // It opens some that it does not use.
                    spawn_local(async move {
                        let said = timeout(Duration::from_secs(10), receive(browser, &state)).await;
                        said.ok().flatten().map(|said| tell.send(said))
                    });
                }
            });
        }
        Ok(told.recv().await.unwrap_or_default())
    }

    async fn let_in(&self, mut said: HashMap<String, String>) -> Result<Option<SignIn>> {
        let Some(code) = said.remove("code") else {
            let error = said.remove("error").unwrap_or_default();
            if error == "access_denied" {
                return Ok(None);
            }
            let why = said.remove("error_description").and_then(|why| in_short(&why)).unwrap_or(error);
            return Err(Error::Refused(NAME.into(), why));
        };
        let with = [
            ("grant_type", "authorization_code"),
            ("code", &*code),
            ("redirect_uri", &self.back),
            ("code_verifier", &self.verifier),
        ];
        whose(Tokens::ask(&http()?, &with).await?).await.map(Some)
    }
}

/// What Microsoft says to this address, if it is about whoever was sent there.
fn said(address: &Url, state: &str) -> Option<HashMap<String, String>> {
    let said: HashMap<String, String> = address.query_pairs().into_owned().collect();
    said.get("state").is_some_and(|came| came == state).then_some(said)
}

/// Reads what the browser says that somebody comes back with, if it is about that,
/// and shows them that they are done there.
async fn receive(mut browser: TcpStream, state: &str) -> Option<HashMap<String, String>> {
    let mut request = vec![];
    while !request.windows(4).any(|end| end == b"\r\n\r\n") && request.len() < REQUEST {
        if browser.read_buf(&mut request).await.ok()? == 0 {
            return None;
        }
    }
    let path = str::from_utf8(&request).ok()?.split(' ').nth(1)?;
    let said = said(&Url::parse("http://localhost").ok()?.join(path).ok()?, state);
    let (status, page) =
        if said.is_some() { ("200 OK", [HEAD, DONE].concat()) } else { ("404 Not Found", String::new()) };
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    browser.write_all(answer.as_bytes()).await.ok()?;
    let _ = browser.shutdown().await;
    said
}
