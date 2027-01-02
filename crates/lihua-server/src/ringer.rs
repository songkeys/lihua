//! Calls phones when there is something to tell. A phone stops what runs on it, but keeps a line open to a push service
//! for all of its apps. What goes that way says nothing but that something is there: the phone then asks this server
//! what it is, so nobody in between learns more.

use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use lihua_core::{now, outside::leads_outside};
use lihua_sync::{http, outside, protocol::Bell};
use reqwest::{
    Client, StatusCode, Url,
    header::{AUTHORIZATION, CONTENT_LENGTH},
};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde_json::json;
use tokio::time::sleep;
use tracing::warn;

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
}

impl Ringer {
    /// With a key that `make` has made. It calls addresses that phones have brought, so the machines beside it are out of
    /// its reach unless it may go `anywhere`.
    pub fn new(key: &[u8], anywhere: bool) -> lihua_core::Result<Ringer> {
        let broken = |why: String| lihua_core::Error::Refused(format!("this server cannot call phones: {why}"));
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, key, &SystemRandom::new());
        let key = key.map_err(|error| broken(error.to_string()))?;
        let http = if anywhere { http() } else { outside() }.map_err(|error| broken(error.to_string()))?;
        let http = http.timeout(Duration::from_secs(20)).build().map_err(|error| broken(error.to_string()))?;
        Ok(Ringer { key, http, anywhere })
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
    pub fn reaches(&self, Bell::Web(address): &Bell) -> bool {
        self.anywhere || address.starts_with("https://") && leads_outside(address)
    }

    /// Calls a phone, and tries again twice if that does not get through. False when its bell is gone for good.
    pub async fn ring(&self, Bell::Web(address): &Bell) -> bool {
        for wait in [0, 5, 30] {
            sleep(Duration::from_secs(wait)).await;
            match self.call(address).await {
                Ok(StatusCode::NOT_FOUND | StatusCode::GONE) => return false,
                Ok(status) if status.is_success() => return true,
                Ok(status) => warn!("a push service answered {status}"),
                Err(error) => warn!("a push service could not be reached: {error}"),
            }
        }
        true
    }

    /// RFC 8030 has the form of a call, and RFC 8292 that of its signature.
    async fn call(&self, address: &str) -> Result<StatusCode, String> {
        let service = Url::parse(address).map_err(|error| error.to_string())?.origin().ascii_serialization();
        let signed = format!("vapid t={}, k={}", self.sign(&service), self.key());
        let call = self.http.post(address).header(AUTHORIZATION, signed).header(CONTENT_LENGTH, 0);
        // Of several calls that wait for a phone, one is enough.
        let call = call.header("TTL", KEPT).header("Urgency", "high").header("Topic", "mail");
        // The address is a secret of the phone's.
        Ok(call.send().await.map_err(|error| error.without_url().to_string())?.status())
    }

    fn sign(&self, service: &str) -> String {
        let says = json!({ "aud": service, "exp": now() / 1000 + SIGNED, "sub": CONTACT });
        let parts = [json!({ "typ": "JWT", "alg": "ES256" }), says].map(|it| URL_SAFE_NO_PAD.encode(it.to_string()));
        let token = parts.join(".");
        let signature = self.key.sign(&SystemRandom::new(), token.as_bytes()).expect("there are random numbers");
        format!("{token}.{}", URL_SAFE_NO_PAD.encode(signature))
    }
}

#[cfg(test)]
mod tests {
    use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
    use serde_json::Value;

    use super::*;

    #[test]
    fn a_call_is_signed_for_one_service() {
        let ringer = Ringer::new(&Ringer::make(), true).unwrap();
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
        let ringer = Ringer::new(&Ringer::make(), false).unwrap();
        let reaches = |address: &str| ringer.reaches(&Bell::Web(address.into()));
        assert!(reaches("https://push.example/fcm/send/a"));
        for address in ["http://push.example/a", "https://10.0.0.1/a", "https://localhost/a", "push"] {
            assert!(!reaches(address), "{address}");
        }
    }
}
