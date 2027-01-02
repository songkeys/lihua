//! A server that runs for a test, and people who come to it.

#![allow(dead_code, reason = "each test file uses some of it")]

use std::{net::SocketAddr, path::Path, time::Duration};

use lihua_core::{Hosts, Server};
use lihua_server::{
    Caller, House, Iphones, Options,
    axum::{Extension, Router, routing::post},
};
use lihua_sync::{
    SignIn,
    protocol::{Enter, Who},
};
use reqwest::{Client, Method, StatusCode};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::oneshot, task::JoinHandle};

use crate::support::{
    Manner, PASSWORD, Post, plain,
    services::{Imap, Service},
};

pub struct Running {
    pub at: SocketAddr,
    stop: oneshot::Sender<()>,
    ended: JoinHandle<std::io::Result<()>>,
}

impl Running {
    /// Starts a server that takes new people by invitation.
    pub async fn new(dir: &Path) -> Running {
        Running::start(dir, 0).await
    }

    /// Starts one that takes in so many people without one.
    pub async fn start(dir: &Path, room: usize) -> Running {
        Running::with(dir, room, "http://127.0.0.1:1").await
    }

    /// Starts one for which another at this address calls iPhones.
    pub async fn with(dir: &Path, room: usize, publisher: &str) -> Running {
        // The HTTP client wants it, though nothing here is encrypted.
        #[expect(deprecated, reason = "it is the one Lihua uses")]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let iphones = Iphones::By(publisher.into());
        let options = Options { dir: dir.into(), key: None, room, anywhere: true, keep_days: 30, iphones };
        let house = House::open(&options).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (at, (stop, stopped)) = (listener.local_addr().unwrap(), oneshot::channel());
        // In place of the tools: it says who has come.
        let agents = Router::new().route("/", post(async |Extension(caller): Extension<Caller>| caller.agent));
        let ended = tokio::spawn(lihua_server::serve(house, listener, agents, async { _ = stopped.await }));
        Running { at, stop, ended }
    }

    pub async fn stop(self) {
        self.stop.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(3), self.ended).await.expect("it stops soon").unwrap().unwrap();
    }

    pub fn guest(&self) -> Device {
        Device { at: self.at, token: String::new() }
    }
}

/// An account at a mail service.
pub struct Mailbox {
    pub email: &'static str,
    pub imap: Imap,
    pub smtp: Post,
}

impl Mailbox {
    pub fn new(email: &'static str) -> Mailbox {
        Mailbox { email, imap: Imap::new(Service::Gmail), smtp: Post::new(Manner::Takes) }
    }

    pub fn hosts(&self) -> Hosts {
        let (imap, smtp) = (plain(self.imap.at), plain(self.smtp.at));
        Hosts { username: self.email.into(), imap, smtp, keeps_sent: true }
    }

    pub fn server(&self) -> Server {
        Server::Hosts(self.hosts())
    }

    /// What its owner adds it with.
    pub fn sign_in(&self) -> SignIn {
        let (email, name, password) = (self.email.into(), "Li Hua".into(), PASSWORD.into());
        SignIn { id: None, email, name, password, server: self.server() }
    }

    /// What its owner comes in with.
    pub fn enter(&self, device: &str, code: Option<&str>) -> Enter {
        Enter {
            email: self.email.into(),
            name: "Li Hua".into(),
            password: PASSWORD.into(),
            server: Some(self.server()),
            code: code.map(str::to_owned),
            device: device.into(),
            moving: None,
            who: Who::Anybody,
        }
    }
}

#[derive(Clone)]
pub struct Device {
    pub at: SocketAddr,
    pub token: String,
}

impl Device {
    pub async fn send(&self, method: Method, path: &str, body: impl Into<reqwest::Body>) -> reqwest::Response {
        let request = Client::new().request(method, format!("http://{}{path}", self.at));
        let request = request.bearer_auth(&self.token).header("Content-Type", "application/json");
        request.body(body).send().await.unwrap()
    }

    pub async fn try_ask<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: impl Serialize,
    ) -> Result<T, (StatusCode, Value)> {
        let answer = self.send(method, path, serde_json::to_vec(&body).unwrap()).await;
        let (status, text) = (answer.status(), answer.text().await.unwrap());
        let value = if text.is_empty() { json!(null) } else { serde_json::from_str(&text).expect(&text) };
        if status.is_success() { Ok(serde_json::from_value(value).unwrap()) } else { Err((status, value)) }
    }

    pub async fn post<T: DeserializeOwned>(&self, path: &str, body: impl Serialize) -> T {
        self.try_ask(Method::POST, path, body).await.unwrap()
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> T {
        self.try_ask(Method::GET, path, ()).await.unwrap()
    }

    pub async fn status(&self, method: Method, path: &str) -> StatusCode {
        self.send(method, path, "").await.status()
    }
}
