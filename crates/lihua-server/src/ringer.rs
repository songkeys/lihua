//! Calls phones when there is something to tell. A phone stops what runs on it, but keeps a line open to a push service
//! for all of its apps. What goes that way says nothing but that something is there: the phone then asks this server
//! what it is, so nobody in between learns more.
//!
//! An Android phone looks for itself once it is called. An iPhone shows something for every call, and asks about that one
//! thing. So it is called for each, and the calls say which by its id.

use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use lihua_core::{ids::is_id, now, outside::leads_outside};
use lihua_sync::{
    http, outside,
    protocol::{Bell, Knock},
};
use reqwest::{
    Client, Response, StatusCode, Url,
    header::{AUTHORIZATION, CONTENT_LENGTH},
};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde_json::{Value, json};
use tokio::time::sleep;
use tracing::warn;

use crate::{Iphones, apple::Apple};

/// Whom a push service can turn to if it has anything to say about the calls.
const CONTACT: &str = "https://github.com/songkeys/lihua";
/// How long the service keeps a call for a phone that is off, in seconds.
const KEPT: u32 = 24 * 3600;
/// How long a signature is good for. No service takes one for more than a day.
const SIGNED: i64 = 12 * 3600;

pub struct Ringer {
    key: EcdsaKeyPair,
    http: Client,
    anywhere: bool,
    iphones: Way,
}

/// How a call gets to Apple.
enum Way {
    Straight(Box<Apple>),
    /// By the server at this address.
    By(String),
}

impl Ringer {
    /// With a key that `make` has made. It calls addresses that phones have brought, so the machines beside it are out of
    /// its reach unless it may go `anywhere`.
    pub fn new(key: &[u8], anywhere: bool, iphones: &Iphones) -> lihua_core::Result<Ringer> {
        let broken = |why: String| lihua_core::Error::Refused(format!("this server cannot call phones: {why}"));
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, key, &SystemRandom::new());
        let key = key.map_err(|error| broken(error.to_string()))?;
        let http = if anywhere { http() } else { outside() }.map_err(|error| broken(error.to_string()))?;
        let http = http.timeout(Duration::from_secs(20)).build().map_err(|error| broken(error.to_string()))?;
        let iphones = match iphones {
            Iphones::Key(file) => Way::Straight(Apple::new(file)?.into()),
            Iphones::By(server) => Way::By(server.clone()),
        };
        Ok(Ringer { key, http, anywhere, iphones })
    }

    pub fn make() -> Vec<u8> {
        let made = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new());
        made.expect("every system has random numbers").as_ref().to_vec()
    }

    /// The key as phones and push services want it.
    pub fn key(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.key.public_key())
    }

    /// Whether it may call this one at all.
    pub fn reaches(&self, bell: &Bell) -> bool {
        match bell {
            Bell::Web(address) => self.anywhere || address.starts_with("https://") && leads_outside(address),
            Bell::Apple(phone) => is_iphone(phone),
        }
    }

    /// Calls a phone for what waits there, of which the first matters most. False when its bell is gone for good.
    pub async fn ring(&self, bell: &Bell, waiting: &[String]) -> bool {
        match bell {
            Bell::Web(address) => insist(|| self.call(address)).await,
            Bell::Apple(phone) => {
                // The last one lies on top of the others there.
                for (place, id) in waiting.iter().enumerate().rev() {
                    let knock = Knock { phone: phone.clone(), id: id.clone(), loud: place == 0 };
                    if !insist(|| self.knock(&knock)).await {
                        return false;
                    }
                }
                true
            }
        }
    }

    /// RFC 8030 has the form of a call, and RFC 8292 that of its signature.
    async fn call(&self, address: &str) -> Result<bool, String> {
        let service = Url::parse(address).map_err(|error| error.to_string())?.origin().ascii_serialization();
        let signed = format!("vapid t={}, k={}", self.sign(&service), self.key());
        let call = self.http.post(address).header(AUTHORIZATION, signed).header(CONTENT_LENGTH, 0);
        // Of several calls that wait for a phone, one is enough.
        let call = call.header("TTL", KEPT).header("Urgency", "high").header("Topic", "mail");
        there(call.send().await)
    }

    /// Calls an iPhone, or has that done.
    async fn knock(&self, knock: &Knock) -> Result<bool, String> {
        match &self.iphones {
            Way::Straight(apple) => apple.call(knock).await,
            Way::By(server) => there(self.http.post(format!("{server}/v1/knocks")).json(knock).send().await),
        }
    }

    /// Calls one for another server, which cannot do that itself. `None` if this cannot either, or if that is no call as a
    /// server makes them: strangers get no others through to Apple.
    pub async fn pass_on(&self, knock: &Knock) -> Option<Result<bool, String>> {
        let Way::Straight(apple) = &self.iphones else { return None };
        let is_call = is_iphone(&knock.phone) && (1..=LONGEST).contains(&knock.id.len()) && is_id(&knock.id);
        if is_call { Some(apple.call(knock).await) } else { None }
    }

    fn sign(&self, service: &str) -> String {
        sign(&self.key, None, &json!({ "aud": service, "exp": now() / 1000 + SIGNED, "sub": CONTACT }))
    }
}

/// How much of an id Apple takes, in bytes.
const LONGEST: usize = 64;

/// Whether Apple can know an iPhone by this: it is a part of an address there.
fn is_iphone(phone: &str) -> bool {
    (1..=200).contains(&phone.len()) && phone.bytes().all(|it| it.is_ascii_hexdigit())
}

/// Tries again twice if a call does not get through. False when the bell is gone for good.
async fn insist<F: Future<Output = Result<bool, String>>>(call: impl Fn() -> F) -> bool {
    for wait in [0, 5, 30] {
        sleep(Duration::from_secs(wait)).await;
        match call().await {
            Ok(there) => return there,
            Err(error) => warn!("a phone could not be called: {error}"),
        }
    }
    true
}

/// What an answer says of the phone that was called. An error says no address, since that is a secret of the phone's.
fn there(answer: reqwest::Result<Response>) -> Result<bool, String> {
    match answer.map_err(|error| error.without_url().to_string())?.status() {
        StatusCode::NOT_FOUND | StatusCode::GONE => Ok(false),
        status if status.is_success() => Ok(true),
        status => refused(status, ""),
    }
}

/// What comes of a call that was not taken. It is an error if another try may help.
pub fn refused(status: StatusCode, why: &str) -> Result<bool, String> {
    let why = format!("the answer was {status} {why}");
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        return Err(why);
    }
    warn!("a phone cannot be called: {why}");
    Ok(true)
}

/// A token as RFC 7519 has it, signed with a key that whoever reads it may know by a name.
pub fn sign(key: &EcdsaKeyPair, name: Option<&str>, says: &Value) -> String {
    let mut how = json!({ "typ": "JWT", "alg": "ES256" });
    if let Some(name) = name {
        how["kid"] = json!(name);
    }
    let token = [&how, says].map(|it| URL_SAFE_NO_PAD.encode(it.to_string())).join(".");
    let signature = key.sign(&SystemRandom::new(), token.as_bytes()).expect("there are random numbers");
    format!("{token}.{}", URL_SAFE_NO_PAD.encode(signature))
}

#[cfg(test)]
mod tests {
    use axum::{Json, Router, routing::post};
    use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
    use serde_json::Value;
    use tokio::{net::TcpListener, sync::mpsc};

    use super::*;

    #[test]
    fn a_call_is_signed_for_one_service() {
        let ringer = Ringer::new(&Ringer::make(), true, &Iphones::By(String::new())).unwrap();
        let signed = ringer.sign("https://push.example");
        let (token, signature) = signed.rsplit_once('.').unwrap();
        let read = |text: &str| URL_SAFE_NO_PAD.decode(text).unwrap();
        let key = read(&ringer.key());
        assert_eq!((key.len(), key[0]), (65, 4), "a whole point");
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key).verify(token.as_bytes(), &read(signature)).unwrap();
        let says: Value = serde_json::from_slice(&read(token.split_once('.').unwrap().1)).unwrap();
        assert_eq!(says["aud"], "https://push.example");
        assert!((1..=SIGNED).contains(&(says["exp"].as_i64().unwrap() - now() / 1000)), "{says}");
    }

    #[test]
    fn nobody_calls_the_machines_beside_a_server() {
        let ringer = Ringer::new(&Ringer::make(), false, &Iphones::By(String::new())).unwrap();
        let reaches = |address: &str| ringer.reaches(&Bell::Web(address.into()));
        assert!(reaches("https://push.example/fcm/send/a"));
        for address in ["http://push.example/a", "https://10.0.0.1/a", "https://localhost/a", "push"] {
            assert!(!reaches(address), "{address}");
        }
        assert!(ringer.reaches(&Bell::Apple("80c7a1".into())) && !ringer.reaches(&Bell::Apple("../80c7a1".into())));
    }

    #[tokio::test]
    async fn an_iphone_makes_one_sound_for_what_comes_together() {
        // The publisher's server, which hears from Apple at the third call that the iPhone is gone.
        let (note, mut knocks) = mpsc::unbounded_channel();
        let knock = async move |Json(knock): Json<Knock>| {
            let status = if knock.id == "thr_last" { StatusCode::GONE } else { StatusCode::NO_CONTENT };
            note.send((knock.id, knock.loud)).unwrap();
            status
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let publisher = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async { axum::serve(listener, Router::new().route("/v1/knocks", post(knock))).await });

        let ringer = Ringer::new(&Ringer::make(), true, &Iphones::By(publisher)).unwrap();
        let bell = Bell::Apple("80c7a1".into());
        assert!(ringer.ring(&bell, &["thr_code".into(), "thr_news".into()]).await);
        assert!(!ringer.ring(&bell, &["thr_unheard".into(), "thr_last".into()]).await);
        for heard in [("thr_news", false), ("thr_code", true), ("thr_last", false)] {
            let (id, loud) = knocks.recv().await.unwrap();
            assert_eq!((&*id, loud), heard);
        }
        assert!(knocks.try_recv().is_err());
    }
}
