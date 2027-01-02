//! Calls iPhones. Apple takes calls for an app only from whoever has published it, who signs them with a key of theirs.

use std::{fs, path::Path, sync::Mutex, time::Duration};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use lihua_core::{Error, Result, now};
use lihua_sync::{http2, protocol::Knock};
use reqwest::{Client, StatusCode, header::AUTHORIZATION};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair},
};
use serde::Deserialize;
use serde_json::json;

use crate::ringer::{refused, sign};

/// The app, and who has published it.
const APP: &str = "io.github.songkeys.lihua";
const TEAM: &str = "SQNP6F399V";
/// Where Apple takes calls for apps from its store, and for those that developers have put on their own phones. A phone is
/// known in one of them, and nothing says in which.
const PLACES: [&str; 2] = ["https://api.push.apple.com", "https://api.sandbox.push.apple.com"];
/// How long Apple keeps a call for a phone that is off, in milliseconds.
const KEPT: i64 = 24 * 3_600_000;
/// For how long calls are signed alike, in milliseconds. Apple wants no signature that is older than an hour, and not a new
/// one every time either.
const SIGNED: i64 = 40 * 60_000;
/// What stands on a phone that cannot ask its server what there is. Nobody here knows in which language.
const SOMETHING: &str = "📬";

pub struct Apple {
    key: EcdsaKeyPair,
    /// What Apple calls it.
    name: String,
    http: Client,
    places: [String; 2],
    /// What the calls are signed with, and since when.
    signed: Mutex<Option<(String, i64)>>,
}

impl Apple {
    /// With the key in a file as Apple hands it out, such as `AuthKey_ABC123DEFG.p8`.
    pub fn new(file: &Path) -> Result<Apple> {
        let broken = |why: String| Error::Refused(format!("{} is no key for calls to iPhones: {why}", file.display()));
        let name = file.file_stem().and_then(|name| name.to_str()?.strip_prefix("AuthKey_"));
        let name = name.ok_or_else(|| broken("it has to be called as Apple has called it, AuthKey_….p8".into()))?;
        let text = fs::read_to_string(file)?;
        let key = STANDARD.decode(text.lines().filter(|line| !line.starts_with('-')).collect::<String>());
        let key = key.map_err(|error| broken(error.to_string()))?;
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &key, &SystemRandom::new());
        let http = http2().map_err(|error| broken(error.to_string()))?.timeout(Duration::from_secs(20)).build();
        Ok(Apple {
            key: key.map_err(|error| broken(error.to_string()))?,
            name: name.to_owned(),
            http: http.map_err(|error| broken(error.to_string()))?,
            places: PLACES.map(str::to_owned),
            signed: Mutex::default(),
        })
    }

    /// Calls an iPhone. False if it is not there any more.
    pub async fn call(&self, knock: &Knock) -> Result<bool, String> {
        for place in &self.places {
            let (status, reason) = self.send(place, knock).await.map_err(|error| error.without_url().to_string())?;
            match status {
                StatusCode::OK => return Ok(true),
                StatusCode::GONE => return Ok(false),
                // So it is known in the other place, or nowhere.
                StatusCode::BAD_REQUEST if reason == "BadDeviceToken" => {}
                _ => return refused(status, &reason),
            }
        }
        Ok(false)
    }

    async fn send(
        &self,
        place: &str,
        Knock { phone, id, loud }: &Knock,
    ) -> Result<(StatusCode, String), reqwest::Error> {
        #[derive(Default, Deserialize)]
        struct Why {
            reason: String,
        }
        // iOS has Lihua change only what it says in a form like this.
        let mut says = json!({ "alert": { "body": SOMETHING }, "mutable-content": 1 });
        if *loud {
            says["sound"] = json!("default");
        } else {
            says["interruption-level"] = json!("passive");
        }
        let signed = format!("bearer {}", self.signed());
        let call = self.http.post(format!("{place}/3/device/{phone}")).header(AUTHORIZATION, signed);
        let call = call.header("apns-topic", APP).header("apns-push-type", "alert").header("apns-priority", 10);
        let call = call.header("apns-expiration", (now() + KEPT) / 1000).header("apns-collapse-id", id);
        let answer = call.body(json!({ "aps": says, "id": id }).to_string()).send().await?;
        let (status, why) = (answer.status(), answer.bytes().await?);
        Ok((status, serde_json::from_slice::<Why>(&why).unwrap_or_default().reason))
    }

    fn signed(&self) -> String {
        let mut signed = self.signed.lock().unwrap();
        if let Some((token, since)) = &*signed
            && now() - since < SIGNED
        {
            return token.clone();
        }
        let since = now();
        let token = sign(&self.key, Some(&self.name), &json!({ "iss": TEAM, "iat": since / 1000 }));
        signed.insert((token, since)).0.clone()
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        extract::{Path, State},
        http::HeaderMap,
        routing::post,
    };
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use ring::signature::{ECDSA_P256_SHA256_FIXED, KeyPair, UnparsedPublicKey};
    use serde_json::Value;
    use tokio::{net::TcpListener, sync::mpsc};

    use super::*;

    #[tokio::test]
    async fn an_iphone_is_called_where_apple_knows_it() {
        // One phone has the app from the store, another from its developer, and one has it no more.
        let (note, mut calls) = mpsc::unbounded_channel();
        type Note = State<mpsc::UnboundedSender<(HeaderMap, Value)>>;
        let call = async |Path((place, phone)): Path<(String, String)>, State(note): Note, headers, body: String| {
            let (status, reason) = match (&*place, &*phone) {
                ("store", "a") | ("own", "b") => (StatusCode::OK, "{}".into()),
                (_, "busy") => (StatusCode::SERVICE_UNAVAILABLE, json!({ "reason": "Shutdown" }).to_string()),
                (_, "wrong") => (StatusCode::FORBIDDEN, json!({ "reason": "InvalidProviderToken" }).to_string()),
                (_, "c") => (StatusCode::GONE, json!({ "reason": "Unregistered" }).to_string()),
                _ => (StatusCode::BAD_REQUEST, json!({ "reason": "BadDeviceToken" }).to_string()),
            };
            note.send((headers, serde_json::from_str(&body).unwrap())).unwrap();
            (status, reason)
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let apple = format!("http://{}", listener.local_addr().unwrap());
        let router = Router::new().route("/{place}/3/device/{phone}", post(call)).with_state(note);
        tokio::spawn(async { axum::serve(listener, router).await });

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("AuthKey_ABC123DEFG.p8");
        let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).unwrap();
        let text = STANDARD.encode(&key);
        fs::write(
            &file,
            format!("-----BEGIN PRIVATE KEY-----\n{}\n{}\n-----END PRIVATE KEY-----", &text[..64], &text[64..]),
        )
        .unwrap();
        let ringer = Apple { places: ["store", "own"].map(|it| format!("{apple}/{it}")), ..Apple::new(&file).unwrap() };

        let knock = |phone: &str, loud| Knock { phone: phone.into(), id: "thr_tea".into(), loud };
        assert_eq!(ringer.call(&knock("a", true)).await, Ok(true));
        let (headers, body) = calls.recv().await.unwrap();
        assert_eq!(
            (&headers["apns-topic"], &headers["apns-collapse-id"]),
            (&APP.parse().unwrap(), &"thr_tea".parse().unwrap())
        );
        assert_eq!(
            body,
            json!({
                "aps": { "alert": { "body": "📬" }, "mutable-content": 1, "sound": "default" },
                "id": "thr_tea"
            })
        );
        let token = headers["authorization"].to_str().unwrap().strip_prefix("bearer ").unwrap();
        let (says, signature) = token.rsplit_once('.').unwrap();
        let signature = URL_SAFE_NO_PAD.decode(signature).unwrap();
        let known = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, ringer.key.public_key());
        known.verify(says.as_bytes(), &signature).unwrap();
        let how: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(says.split_once('.').unwrap().0).unwrap()).unwrap();
        assert_eq!((&how["alg"], &how["kid"]), (&json!("ES256"), &json!("ABC123DEFG")));

        assert_eq!(ringer.call(&knock("b", false)).await, Ok(true));
        let _ = calls.recv().await;
        let (again, body) = calls.recv().await.unwrap();
        assert_eq!((&again["authorization"], &body["aps"]["sound"]), (&headers["authorization"], &Value::Null));
        for gone in ["c", "d"] {
            assert_eq!(ringer.call(&knock(gone, true)).await, Ok(false));
        }
        assert!(ringer.call(&knock("busy", true)).await.is_err(), "to be tried again");
        assert_eq!(ringer.call(&knock("wrong", true)).await, Ok(true), "no other try would help");
    }
}
