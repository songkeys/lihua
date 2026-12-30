//! What a domain says of itself besides its addresses, which no system tells an
//! app by itself.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    time::Duration,
};

use simple_dns::{CLASS, Name, Packet, PacketFlag, Question, RCODE, TYPE, rdata::RData};
use tokio::{net::UdpSocket, time::timeout};

use crate::net::{Error, Result};

/// The records of one kind that a domain has. There are none where this machine
/// does not say which name server knows, which is so on Windows.
pub async fn records(domain: &str, kind: TYPE) -> Result<Vec<RData<'static>>> {
    let (Some(server), Ok(domain)) = (server(), Name::new(domain)) else { return Ok(vec![]) };
    ask(server, domain, kind).await.ok_or(Error::Offline)
}

/// The name server that this machine asks.
#[cfg(not(target_os = "android"))]
fn server() -> Option<IpAddr> {
    let settings = std::fs::read_to_string("/etc/resolv.conf").ok()?;
    settings.lines().find_map(|line| line.strip_prefix("nameserver")?.trim().parse().ok())
}

/// The one of the network that the phone is in.
#[cfg(target_os = "android")]
fn server() -> Option<IpAddr> {
    let server: String = lihua_core::android::ask(|env, app| {
        let which = env.new_string("connectivity")?;
        let service = "(Ljava/lang/String;)Ljava/lang/Object;";
        let networks = env.call_method(app, "getSystemService", service, &[(&which).into()])?.l()?;
        let network = env.call_method(&networks, "getActiveNetwork", "()Landroid/net/Network;", &[])?.l()?;
        let of = "(Landroid/net/Network;)Landroid/net/LinkProperties;";
        let link = env.call_method(&networks, "getLinkProperties", of, &[(&network).into()])?.l()?;
        let servers = env.call_method(&link, "getDnsServers", "()Ljava/util/List;", &[])?.l()?;
        let first = env.call_method(&servers, "get", "(I)Ljava/lang/Object;", &[0.into()])?.l()?;
        let address = env.call_method(&first, "getHostAddress", "()Ljava/lang/String;", &[])?.l()?;
        Ok(env.get_string(&address.into())?.into())
    })?;
    server.parse().ok()
}

/// `None` when the name server does not answer.
async fn ask(server: IpAddr, domain: Name<'_>, kind: TYPE) -> Option<Vec<RData<'static>>> {
    let here: IpAddr = if server.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    let socket = UdpSocket::bind((here, 0)).await.ok()?;
    socket.connect((server, 53)).await.ok()?;

    let mut question = Packet::new_query(1);
    question.set_flags(PacketFlag::RECURSION_DESIRED);
    question.questions.push(Question::new(domain, kind.into(), CLASS::IN.into(), false));
    let question = question.build_bytes_vec().ok()?;
    let mut answer = [0; 4096];
    for _ in 0..3 {
        socket.send(&question).await.ok()?;
        let Ok(Ok(length)) = timeout(Duration::from_secs(2), socket.recv(&mut answer)).await else { continue };
        let answer = Packet::parse(&answer[..length]).ok().filter(|answer| answer.rcode() != RCODE::ServerFailure)?;
        return Some(answer.answers.into_iter().map(|record| record.rdata.into_owned()).collect());
    }
    None
}
