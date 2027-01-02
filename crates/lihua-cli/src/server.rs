//! `lihua server`.

use std::path::PathBuf;

use jiff::tz::TimeZone;
use lihua_core::store;
use lihua_server::{House, Iphones, Options, PUBLISHER};
use lihua_sync::protocol::Code;
use serde_json::json;
use tokio::{net::TcpListener, runtime, signal};
use tracing::{info, warn};

use crate::{
    args::Serving,
    mcp, print,
    run::{Reply, Result},
};

fn dir() -> lihua_core::Result<PathBuf> {
    Ok(store::data_dir()?.join("server"))
}

/// Runs until somebody stops it.
pub fn run(serving: Serving) -> lihua_core::Result<()> {
    let Serving { listen, open, room, any_address, key_file, apple_key, keep, .. } = serving;
    let room = if open { room.unwrap_or(usize::MAX) } else { 0 };
    // A dozen for each person. Systems often begin with 1024, and let a program have more if it asks.
    if let Err(error) = rlimit::increase_nofile_limit(u64::MAX) {
        warn!("the system allows no more open files: {error}");
    }
    let iphones = apple_key.map_or(Iphones::By(PUBLISHER.into()), Iphones::Key);
    let options = Options { dir: dir()?, key: key_file, room, anywhere: any_address, keep_days: keep, iphones };
    runtime::Builder::new_multi_thread().enable_all().build()?.block_on(async {
        let listener = TcpListener::bind(listen).await?;
        let house = House::open(&options)?;
        info!("Lihua listens at http://{}", listener.local_addr()?);
        if house.is_empty() && !open {
            anstream::println!(
                "Nobody lives here yet. Come in with this invitation:\n\n{}\n",
                told(&lihua_server::invite(&options.dir)?)
            );
        }
        Ok(lihua_server::serve(house, listener, mcp::router(), stopped()).await?)
    })
}

/// Waits for Ctrl-C, or for what systemd and Docker send.
async fn stopped() {
    #[cfg(unix)]
    let terminated = async {
        match signal::unix::signal(signal::unix::SignalKind::terminate()) {
            Ok(mut terminated) => _ = terminated.recv().await,
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminated = std::future::pending::<()>();
    tokio::select! {
        _ = signal::ctrl_c() => {}
        () = terminated => {}
    }
    info!("Lihua stops");
}

pub fn invite() -> Result {
    let code = lihua_server::invite(&dir()?)?;
    Ok(Reply { text: told(&code), json: json!(code), done: true })
}

fn told(Code { code, until }: &Code) -> String {
    format!("{}  It is good once, until {}.", print::bold(code), print::date(*until, &TimeZone::system()))
}
