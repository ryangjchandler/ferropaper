use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};

use laravel::http::client::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use laravel::http::client::{self, Client, StreamedResponse, reqwest};
use laravel::stream::StreamExt;
use url::{Host, Url};

/// Leaves redirects to whoever sends the request, because each one needs the same checks as the request.
pub static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new().configure_transport(|transport| {
        transport
            .redirect(reqwest::redirect::Policy::none())
            .dns_resolver(Arc::new(Resolver))
    })
});

/// Read a response's body, or `None` if it's over a limit in bytes.
pub async fn read(response: StreamedResponse, limit: usize) -> Result<Option<Vec<u8>>, client::Error> {
    let mut chunks = response.chunks();
    let mut body = Vec::new();

    while let Some(chunk) = chunks.next().await {
        let chunk = chunk?;
        if body.len() + chunk.len() > limit {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }

    Ok(Some(body))
}

/// Endings that only local networks use.
const LOCAL_ENDINGS: [&str; 4] = [".local", ".lan", ".home.arpa", ".internal"];

/// Looks up hosts, but doesn't let one with a public name lead into the network that Ferropaper runs in.
///
/// Someone allows a plugin's hosts by their names, and whoever owns a public name can point it anywhere. An address such
/// as `192.168.1.10`, or a name such as `homeassistant.local`, says what it is.
struct Resolver;

impl Resolve for Resolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let is_local = is_local_name(name.as_str());
            // The port is replaced by the URL's...
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| {
                    let ip = address.ip().to_canonical();

                    !is_link_local(ip) && (is_local || is_public(ip))
                })
                .collect();

            if addresses.is_empty() {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied).into());
            }

            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

fn is_local_name(name: &str) -> bool {
    let name = name.trim_end_matches('.');

    !name.contains('.') || LOCAL_ENDINGS.iter().any(|ending| name.ends_with(ending))
}

/// Whether a URL has a name that looks public. [`Resolver`] then makes sure that it is.
pub fn has_public_name(url: &Url) -> bool {
    matches!(url.host(), Some(Host::Domain(name)) if !is_local_name(name))
}

/// Whether an address only works on the same link. Cloud providers answer on these with a server's credentials.
pub fn is_link_local(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_unicast_link_local(),
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            let is_shared = a == 100 && (64..128).contains(&b);
            let is_benchmark = a == 198 && (18..20).contains(&b);

            // From 240 up is reserved, and includes broadcast...
            !(a == 0
                || a >= 240
                || is_shared
                || is_benchmark
                || ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_multicast())
        }
        // Only 2000::/3 is public. Some of it carries an IPv4 address, which has to be public too...
        IpAddr::V6(ip) => ip.segments()[0] & 0xe000 == 0x2000 && carried_ipv4(ip).is_none_or(is_public),
    }
}

/// The IPv4 address inside a 6to4 address.
fn carried_ipv4(ip: Ipv6Addr) -> Option<IpAddr> {
    let [prefix, high, low, ..] = ip.segments();
    let [a, b] = high.to_be_bytes();
    let [c, d] = low.to_be_bytes();

    (prefix == 0x2002).then(|| IpAddr::from([a, b, c, d]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_are_public() {
        for ip in [
            "1.1.1.1",
            "100.63.0.1",
            "100.128.0.1",
            "172.32.0.1",
            "2606:4700::1111",
            "2002:101:101::1",
        ] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }

        for ip in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.31.0.1",
            "192.168.1.10",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "64:ff9b::a00:1",
            "fd00:ec2::254",
            "fe80::1",
            "2002:a00:1::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn local_names_say_so() {
        for name in ["homeassistant", "homeassistant.local", "nas.lan", "localhost"] {
            assert!(is_local_name(name), "{name}");
        }
        for name in ["example.com", "local.example.com", "example.com.", "notlocal.com"] {
            assert!(!is_local_name(name), "{name}");
        }
    }
}
