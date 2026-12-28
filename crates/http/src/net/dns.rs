use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs},
    thread,
    time::Duration,
};

use tokio::sync::oneshot;

use crate::{HttpError, ResolveOverride};

/// Dev servers often listen on IPv4 only. The wait for ::1 matches the reference.
const LOCALHOST_V6: Duration = Duration::from_millis(500);

pub(crate) struct Found {
    pub addresses: Vec<SocketAddr>,
    /// The operating system had to be asked, so there is a DNS step to time.
    pub asked_system: bool,
    /// A limit for each address that is not the last one.
    pub first_limit: Option<Duration>,
}

/// The form used to compare host names: lowercase, without the trailing dot.
pub(crate) fn normalize(host: &str) -> String {
    host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase()
}

pub(crate) async fn lookup(
    host: &str,
    port: u16,
    overrides: &[ResolveOverride],
) -> Result<Found, HttpError> {
    let name = normalize(host);
    let known = |addresses: Vec<IpAddr>, first_limit| Found {
        addresses: addresses.into_iter().map(|ip| (ip, port).into()).collect(),
        asked_system: false,
        first_limit,
    };
    let forced: Vec<IpAddr> = overrides
        .iter()
        .filter(|o| normalize(&o.host) == name && o.port.is_none_or(|p| p == port))
        .map(|o| o.address)
        .collect();
    if !forced.is_empty() {
        return Ok(known(forced, None));
    }
    if let Ok(ip) = name.parse() {
        return Ok(known(vec![ip], None));
    }
    if name == "localhost" || name.ends_with(".localhost") {
        let both = vec![Ipv6Addr::LOCALHOST.into(), Ipv4Addr::LOCALHOST.into()];
        return Ok(known(both, Some(LOCALHOST_V6)));
    }
    let addresses = ask_system(host, port).await?;
    Ok(Found {
        addresses,
        asked_system: true,
        first_limit: None,
    })
}

/// Uses its own thread instead of `spawn_blocking`: getaddrinfo can hang for tens of seconds, and a
/// tokio runtime shutting down waits for everything `spawn_blocking` is running.
async fn ask_system(host: &str, port: u16) -> Result<Vec<SocketAddr>, HttpError> {
    let fail = |reason: String| HttpError::Dns {
        host: host.to_owned(),
        reason,
    };
    // A URL writes an IPv6 zone as %25en0, but the operating system expects %en0.
    let name = host.replace("%25", "%");
    let (answer, waiting) = oneshot::channel();
    thread::Builder::new()
        .name("s1post-dns".into())
        .spawn(move || {
            let found = (name.as_str(), port).to_socket_addrs();
            let _ = answer.send(found.map(|list| list.collect::<Vec<_>>()));
        })
        .map_err(|error| fail(error.to_string()))?;
    let mut addresses = match waiting.await {
        Ok(Ok(addresses)) => addresses,
        Ok(Err(_)) => {
            return Err(fail(
                "the name does not exist, or this machine is offline".into(),
            ));
        }
        Err(_) => return Err(fail("the name lookup was interrupted".into())),
    };
    let mut seen = std::collections::HashSet::new();
    addresses.retain(|address| seen.insert(*address));
    if addresses.is_empty() {
        return Err(fail("the name has no address".into()));
    }
    Ok(addresses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn localhost_names_never_ask_the_system() {
        for host in ["localhost", "LOCALHOST.", "app.localhost"] {
            let found = lookup(host, 80, &[]).await.unwrap();
            let expected: [SocketAddr; 2] = [
                (Ipv6Addr::LOCALHOST, 80).into(),
                (Ipv4Addr::LOCALHOST, 80).into(),
            ];
            assert_eq!(found.addresses, expected, "{host}");
            assert_eq!(found.first_limit, Some(LOCALHOST_V6));
            assert!(!found.asked_system);
        }
    }

    #[tokio::test]
    async fn override_matches_name_and_port() {
        let rule = |port| ResolveOverride {
            host: "Api.Test".into(),
            port,
            address: [10, 0, 0, 9].into(),
        };
        let found = lookup("api.test", 80, &[rule(Some(81)), rule(None)]).await;
        assert_eq!(found.unwrap().addresses, [([10, 0, 0, 9], 80).into()]);
        let literal = lookup("127.0.0.1", 80, &[rule(None)]).await.unwrap();
        assert_eq!(literal.addresses, [([127, 0, 0, 1], 80).into()]);
    }
}
