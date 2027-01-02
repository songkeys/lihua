//! A server that looks after the mail of many people: it is there when their
//! devices are not. Each has a folder of their own, with a store and an engine
//! that keeps it in step with their mailboxes, just as on a single computer.
//! Devices follow that store, and agents work in it.

mod api;
mod apple;
mod desk;
mod failure;
mod home;
mod house;
mod people;
mod ringer;

use std::{
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

pub use axum;
use axum::Router;
pub use house::House;
use lihua_core::Result;
use lihua_sync::{Machine, protocol::Code};
use tokio::{net::TcpListener, select, time::sleep};

pub struct Options {
    /// Where the server keeps everything.
    pub dir: PathBuf,
    /// The file with the key that passwords are sealed with. It is best kept
    /// apart from the rest, and lies with it if nothing else is said.
    pub key: Option<PathBuf>,
    /// How many people can live here who bring nothing but a mailbox. Whoever
    /// comes after them needs an invitation, and with 0 everybody does.
    pub room: usize,
    /// Whether it may connect to mail servers on its own network.
    pub anywhere: bool,
    /// For how many days it keeps what letters say, and their files.
    pub keep_days: u32,
    pub iphones: Iphones,
}

/// How a server calls iPhones. Apple takes that only from whoever has published
/// the app.
pub enum Iphones {
    /// It is theirs, and has their key in this file.
    Key(PathBuf),
    /// By way of the one at this address, which is.
    By(String),
}

/// The server of whoever has published the app.
pub const PUBLISHER: &str = "https://lihua.app";

/// The agent a request to `/mcp` comes from, and the mail it is let to. It is
/// in the request's extensions.
#[derive(Clone)]
pub struct Caller {
    pub agent: String,
    pub dir: PathBuf,
    pub machine: Machine,
}

/// Answers until `stop` is over, and stops the engines then. Agents find
/// `agents` at `/mcp`.
pub async fn serve(
    house: Arc<House>,
    listener: TcpListener,
    agents: Router,
    stop: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    let (closing, mut closed) = (house.clone(), house.closing.subscribe());
    let stop = async move {
        stop.await;
        closing.closing.send_replace(true);
    };
    let answers = api::router(house.clone(), agents).into_make_service_with_connect_info::<SocketAddr>();
    select! {
        served = axum::serve(listener, answers).with_graceful_shutdown(stop) => served?,
        () = house.call_phones() => {}
        // Whoever is not done by then asks again later.
        () = async {
            let _ = closed.wait_for(|closed| *closed).await;
            sleep(Duration::from_secs(5)).await;
        } => {}
    }
    house.stop().await;
    Ok(())
}

/// Makes an invitation for somebody new. The server in `dir` can be running
/// meanwhile.
pub fn invite(dir: &Path) -> Result<Code> {
    house::invite(dir)
}
