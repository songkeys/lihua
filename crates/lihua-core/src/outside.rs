//! What is on the open internet, and not on the user's own machine or network.

use std::{net::IpAddr, sync::LazyLock};

use ipnet::IpNet;
use url::{Host, Url};

/// Whether an address is on the open internet, by what IANA has set aside for
/// other things (its two special-purpose address registries, December 2026).
/// `IpAddr::is_global` will tell, once it is stable.
pub fn is_public(address: IpAddr) -> bool {
    static SET_ASIDE: LazyLock<Vec<IpNet>> = LazyLock::new(|| {
        let nets =
            "0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16 172.16.0.0/12 192.0.0.0/24 192.0.2.0/24
            192.88.99.0/24 192.168.0.0/16 198.18.0.0/15 198.51.100.0/24 203.0.113.0/24 224.0.0.0/3
            ::/3 2001::/23 2001:db8::/32 2002::/16 3fff::/20 4000::/2 8000::/1";
        nets.split_whitespace().map(|net| net.parse().expect("a network")).collect()
    });
    let address = address.to_canonical();
    !SET_ASIDE.iter().any(|net| net.contains(&address))
}

/// Whether what a stranger's letter names may be asked from the user's own
/// computer: only what is on the open internet. A proxy on it may answer for
/// every name with an address that no machine has, and find the real one itself.
pub fn is_outside(address: IpAddr) -> bool {
    static MADE_UP: LazyLock<IpNet> = LazyLock::new(|| "198.18.0.0/15".parse().expect("a network"));
    is_public(address) || MADE_UP.contains(&address)
}

/// The same for the address of a page or a picture, by what it says itself: a
/// name is not looked up.
pub fn leads_outside(url: &str) -> bool {
    /// How names end that no machine on the open internet has.
    const OWN: [&str; 5] = ["arpa", "internal", "lan", "local", "localhost"];
    match Url::parse(url).ok().and_then(|url| url.host().map(|host| host.to_owned())) {
        Some(Host::Ipv4(address)) => is_outside(address.into()),
        Some(Host::Ipv6(address)) => is_outside(address.into()),
        Some(Host::Domain(name)) => {
            name.trim_end_matches('.').rsplit_once('.').is_some_and(|(_, last)| !OWN.contains(&last))
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_set_aside_is_not_on_the_open_internet() {
        let public = |address: &str| is_public(address.parse().unwrap());
        for address in ["8.8.8.8", "101.33.47.206", "172.15.0.1", "2607:f8b0:4023:1000::6d", "::ffff:8.8.8.8"] {
            assert!(public(address), "{address}");
        }
        for address in [
            "127.0.0.1",
            "10.1.2.3",
            "172.31.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.100.100.100",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fd00::1",
            "ff02::1",
            "2002:7f00:1::",
        ] {
            assert!(!public(address), "{address}");
        }
    }

    #[test]
    fn an_address_says_where_it_leads() {
        for url in
            ["https://a.example/i.png", "https://8.8.8.8/i.png", "https://a.example.:8443/", "https://例子.中国/"]
        {
            assert!(leads_outside(url), "{url}");
        }
        for url in [
            "https://127.0.0.1:8080/i.png",
            "http://mei@192.168.1.1/i.png",
            "http://2130706433/",
            "http://0x7f.1/",
            "https:\\\\127.0.0.1\\i.png",
            "https://[::1]/",
            "https://localhost./",
            "https://LOCALHOST:3000/",
            "https://router/",
            "https://printer.local/",
            "https:///",
        ] {
            assert!(!leads_outside(url), "{url}");
        }
    }
}
