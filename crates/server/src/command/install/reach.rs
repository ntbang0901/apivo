//! Who the server is for, which decides where it listens and what others type to reach it.

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
};

use url::{Host, Url};

use super::super::{
    Options,
    ask::{line, say},
    interview,
    service::{Machine, System},
};
use crate::{config::TlsMode, door::error::Trouble};

const PORT: u16 = 8443;
pub(super) const CADDY: &str = "apivo.example.com {\n    reverse_proxy 127.0.0.1:8443\n}\n";

/// Who the server is for, which decides where it listens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Me,
    Lan,
    Internet,
}

pub fn reach_named(text: &str) -> Result<Reach, String> {
    match text {
        "me" => Ok(Reach::Me),
        "lan" => Ok(Reach::Lan),
        "internet" => Ok(Reach::Internet),
        _ => Err("choose me, lan or internet".into()),
    }
}

/// An address of this machine and the network interface it belongs to.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) ip: Ipv4Addr,
    pub(super) on: String,
}

/// Reads what `ip -4 -o addr show` or `ifconfig` print.
pub(super) fn addresses(listing: &str) -> Vec<Found> {
    let mut found: Vec<Found> = vec![];
    let mut interface = String::new();
    for line in listing.lines() {
        let mut words = line.split_whitespace();
        if !line.starts_with(char::is_whitespace)
            && let Some(first) = words.next()
        {
            // `en0: flags=…` from ifconfig, `2: eth0    inet …` from ip.
            let name = match first.trim_end_matches(':').parse::<u32>() {
                Ok(_) => words.next().unwrap_or_default(),
                Err(_) => first,
            };
            interface = name.trim_end_matches(':').into();
        }
        let mut words = line.split_whitespace().skip_while(|word| *word != "inet");
        let Some(written) = words.nth(1) else {
            continue;
        };
        let ip = written
            .split('/')
            .next()
            .unwrap_or_default()
            .parse::<Ipv4Addr>();
        if let Ok(ip) = ip
            && !ip.is_loopback()
            && !ip.is_link_local()
        {
            found.push(Found {
                ip,
                on: interface.clone(),
            });
        }
    }
    found
}

pub(super) fn found_here(machine: &Machine) -> Vec<Found> {
    let listed = match machine.system {
        System::Mac => (machine.run)("/sbin/ifconfig", &[]),
        _ => (machine.run)("ip", &["-4", "-o", "addr", "show"]),
    };
    addresses(&listed.unwrap_or_default())
}

/// An address only reachable from a private network, VPNs included.
fn is_internal(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();
            ip.is_private() || (first == 100 && (64..128).contains(&second))
        }
        IpAddr::V6(ip) => ip.is_unique_local(),
    }
}

/// The IP of an address, when it is one rather than a name, and the port it is reached on.
fn parts(address: &str) -> Result<(Option<IpAddr>, u16), Trouble> {
    let url = Url::parse(address)
        .map_err(|_| Trouble::invalid(format!("{address} is not an address")))?;
    let ip = match url.host() {
        Some(Host::Ipv4(ip)) => Some(ip.into()),
        Some(Host::Ipv6(ip)) => Some(ip.into()),
        Some(Host::Domain("localhost")) => Some(Ipv4Addr::LOCALHOST.into()),
        _ => None,
    };
    Ok((ip, url.port_or_known_default().unwrap_or(PORT)))
}

/// Fills in where to listen and what others connect to. `public_accepted` is set once the person
/// was told that a public address lets anyone on the Internet knock.
pub(super) fn reach_options(
    reach: Reach,
    options: &mut Options,
    found: &[Found],
    public_accepted: bool,
) -> Result<(), Trouble> {
    let proxied = options.tls == Some(TlsMode::Proxy);
    if let Some(typed) = &options.address {
        options.address = Some(interview::address(typed, proxied).map_err(Trouble::invalid)?);
    }
    let written = options.address.as_deref().map(parts).transpose()?;
    match reach {
        Reach::Me => {
            let listen = options
                .listen
                .unwrap_or_else(|| (Ipv4Addr::LOCALHOST, PORT).into());
            let elsewhere = written.is_some_and(|(ip, _)| !ip.is_some_and(|ip| ip.is_loopback()));
            if !listen.ip().is_loopback() || elsewhere || proxied {
                return Err(Trouble::invalid(
                    "--for me is for this machine only; use --for lan or --for internet to let \
                     others in",
                ));
            }
            options.listen = Some(listen);
        }
        Reach::Lan => {
            let internal: Vec<&Found> = found
                .iter()
                .filter(|found| is_internal(found.ip.into()))
                .collect();
            let ip = options
                .listen
                .map(|listen| listen.ip())
                .or(written.and_then(|(ip, _)| ip));
            let ip = match (ip, internal.as_slice()) {
                (Some(ip), _) => ip,
                (None, [only]) => only.ip.into(),
                (None, []) => {
                    return Err(Trouble::invalid(
                        "no address on a private network was found on this machine; pass --listen \
                         IP:PORT, or use --for internet",
                    ));
                }
                (None, several) => {
                    let listed: Vec<String> = several
                        .iter()
                        .map(|found| format!("{} ({})", found.ip, found.on))
                        .collect();
                    return Err(Trouble::invalid(format!(
                        "this machine is on several private networks; pass --listen IP:{PORT} \
                         with one of: {}",
                        listed.join(", ")
                    )));
                }
            };
            if ip.is_unspecified() || ip.is_loopback() {
                return Err(Trouble::invalid(
                    "--for lan listens on one address of this machine, the one the others reach",
                ));
            }
            if !is_internal(ip) && !public_accepted {
                return Err(Trouble::invalid(format!(
                    "{ip} is a public address, so anyone on the Internet could knock; use --for \
                     internet"
                )));
            }
            let port = options
                .listen
                .map(|listen| listen.port())
                .or(written.map(|(_, port)| port))
                .unwrap_or(PORT);
            let listen = SocketAddr::new(ip, port);
            options.listen = Some(listen);
            options
                .address
                .get_or_insert_with(|| format!("https://{listen}"));
        }
        Reach::Internet => {
            let mode = options.tls.unwrap_or(
                match options.certificate.is_some() || options.key.is_some() {
                    true => TlsMode::Files,
                    false => TlsMode::SelfSigned,
                },
            );
            if mode == TlsMode::Files && (options.certificate.is_none() || options.key.is_none()) {
                return Err(Trouble::invalid(
                    "a certificate of your own needs both --certificate and --key",
                ));
            }
            let Some((ip, port)) = written else {
                return Err(Trouble::invalid(
                    "pass --address, the address others use, for example \
                     https://apivo.example.com",
                ));
            };
            if ip.is_some_and(|ip| ip.is_loopback()) {
                return Err(Trouble::invalid(
                    "--address has to be what others type to reach this machine",
                ));
            }
            let listen = options.listen.unwrap_or_else(|| match mode {
                TlsMode::Proxy => (Ipv4Addr::LOCALHOST, PORT).into(),
                _ => (Ipv4Addr::UNSPECIFIED, port).into(),
            });
            if mode == TlsMode::Proxy
                && listen.ip().is_loopback()
                && options.trusted_proxies.is_empty()
            {
                options.trusted_proxies = vec![Ipv4Addr::LOCALHOST.into()];
            }
            options.tls = Some(mode);
            options.listen = Some(listen);
        }
    }
    Ok(())
}

/// One of the numbered answers, asked until it is one of them.
async fn choose(prompt: &str, count: usize) -> Result<usize, Trouble> {
    loop {
        match line(prompt).await?.trim().parse::<usize>() {
            Ok(number) if (1..=count).contains(&number) => return Ok(number - 1),
            _ => say(&format!("Type a number from 1 to {count}\n")),
        }
    }
}

pub(super) async fn ask_reach() -> Result<Reach, Trouble> {
    say("\nWho will use this server?\n  \
         1) only me, on this machine\n  \
         2) people on the same network, such as an office or home\n  \
         3) people anywhere on the Internet\n");
    Ok([Reach::Me, Reach::Lan, Reach::Internet][choose("Type 1, 2 or 3: ", 3).await?])
}

/// Which address of this machine the others on the network use. Returns whether a public one was
/// accepted.
pub(super) async fn ask_network(options: &mut Options, found: &[Found]) -> Result<bool, Trouble> {
    if options.listen.is_some() || options.address.is_some() {
        return Ok(false);
    }
    let (internal, public): (Vec<&Found>, Vec<&Found>) =
        found.iter().partition(|found| is_internal(found.ip.into()));
    let public_only = internal.is_empty() && !public.is_empty();
    let offered = if public_only { public } else { internal };
    let ip: IpAddr = match offered.as_slice() {
        [] => loop {
            let typed = line("\nAddress of this machine on your network: ").await?;
            match typed.trim().parse::<IpAddr>() {
                Ok(ip) if is_internal(ip) => break ip,
                _ => say("Type an address on a private network, for example 192.168.1.10\n"),
            }
        },
        [only] => only.ip.into(),
        several => {
            say("\nWhich network are the others on?\n");
            for (number, found) in several.iter().enumerate() {
                say(&format!("  {}) {} ({})\n", number + 1, found.ip, found.on));
            }
            several[choose("Type its number: ", several.len()).await?]
                .ip
                .into()
        }
    };
    if public_only {
        say(&format!(
            "\nThis machine only has a public address, {ip}: anyone on the Internet can knock.\n"
        ));
        if !line("Type yes to listen on it anyway: ")
            .await?
            .trim()
            .eq_ignore_ascii_case("yes")
        {
            return Err(Trouble::invalid("setup was cancelled; nothing was written"));
        }
    }
    options.listen = Some(SocketAddr::new(ip, PORT));
    say(&format!(
        "Others will reach the server at https://{}\n",
        SocketAddr::new(ip, PORT)
    ));
    Ok(public_only)
}

pub(super) async fn ask_internet(options: &mut Options) -> Result<(), Trouble> {
    if options.tls.is_none() && options.certificate.is_none() {
        say("\nHow will connections be encrypted?\n  \
             1) I have a certificate and its key file for my domain\n  \
             2) a reverse proxy such as Caddy or nginx on this machine does it\n  \
             3) neither: the server makes its own certificate, and the invite link carries its \
             fingerprint\n");
        options.tls = Some(
            [TlsMode::Files, TlsMode::Proxy, TlsMode::SelfSigned]
                [choose("Type 1, 2 or 3: ", 3).await?],
        );
    }
    let proxied = options.tls == Some(TlsMode::Proxy);
    if proxied {
        say(&format!(
            "\nFor Caddy these lines are enough, with your domain:\n\n{CADDY}"
        ));
    }
    if options.address.is_none() {
        say("\nThe address your team will use, for example apivo.example.com\n");
        options.address = Some(loop {
            match interview::address(&line("Address: ").await?, proxied) {
                Ok(address) => break address,
                Err(why) => say(&format!("{why}\n")),
            }
        });
    }
    if options.tls == Some(TlsMode::Files) {
        for (prompt, file) in [
            ("Certificate file: ", &mut options.certificate),
            ("Private key file: ", &mut options.key),
        ] {
            while file.is_none() {
                let typed = PathBuf::from(line(prompt).await?.trim());
                match typed.is_file() {
                    true => *file = Some(typed),
                    false => say("There is no such file\n"),
                }
            }
        }
    }
    Ok(())
}
