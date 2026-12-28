//! SOCKS4, 4a, 5 (RFC 1928, 1929) and 5h.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{Proxy, connect::Fail};
use crate::{
    ProxyKind, ResolveOverride,
    net::{BoxIo, lookup},
};

/// The target given to the proxy: an address, or a name for the proxy to resolve.
enum Target {
    Address(IpAddr),
    Name(String),
}

pub(super) async fn connect(
    io: &mut BoxIo,
    proxy: &Proxy,
    host: &str,
    port: u16,
    overrides: &[ResolveOverride],
) -> Result<(), Fail> {
    let remote = matches!(proxy.kind, ProxyKind::Socks4a | ProxyKind::Socks5h);
    let v4_only = matches!(proxy.kind, ProxyKind::Socks4 | ProxyKind::Socks4a);
    let target = match host.parse() {
        Ok(ip) => Target::Address(ip),
        Err(_) if remote => Target::Name(host.to_owned()),
        Err(_) => {
            let found = lookup(host, port, overrides).await.map_err(Fail::Other)?;
            let is_v4 = |a: &&SocketAddr| a.is_ipv4();
            // Prefer IPv4 because SOCKS proxies often have no IPv6, and localhost here is the
            // proxy's localhost.
            let address = found.addresses.iter().find(is_v4);
            let address = address.or_else(|| found.addresses.first().filter(|_| !v4_only));
            let missing = || {
                Fail::Proxy(format!(
                    "it only takes IPv4, and {host} has no IPv4 address"
                ))
            };
            Target::Address(address.ok_or_else(missing)?.ip())
        }
    };
    if v4_only {
        socks4(io, proxy, target, port).await
    } else {
        socks5(io, proxy, target, port).await
    }
}

async fn socks4(io: &mut BoxIo, proxy: &Proxy, target: Target, port: u16) -> Result<(), Fail> {
    let user = proxy.username.as_deref().unwrap_or_default();
    if user.contains('\0') {
        return Err(Fail::Proxy("the username is not valid".into()));
    }
    // 0.0.0.1 marks 4a: the host name comes at the end.
    let (ip, name) = match target {
        Target::Address(IpAddr::V4(ip)) => (ip, None),
        Target::Address(IpAddr::V6(_)) => {
            return Err(Fail::Proxy(
                "SOCKS4 cannot connect to an IPv6 address".into(),
            ));
        }
        Target::Name(name) => (Ipv4Addr::new(0, 0, 0, 1), Some(name)),
    };
    let mut message = vec![4, 1];
    message.extend(port.to_be_bytes());
    message.extend(ip.octets());
    message.extend(user.as_bytes());
    message.push(0);
    if let Some(name) = name {
        message.extend(name.as_bytes());
        message.push(0);
    }
    io.write_all(&message).await?;
    io.flush().await?;
    let mut reply = [0; 8];
    io.read_exact(&mut reply).await?;
    match reply[1] {
        90 => Ok(()),
        92 | 93 => Err(Fail::Proxy("it rejected the username".into())),
        91 => Err(Fail::Proxy(
            "it refused, or could not connect to the target".into(),
        )),
        code => Err(Fail::Proxy(format!(
            "it responded with the unknown code {code}; this may not be SOCKS4"
        ))),
    }
}

async fn socks5(io: &mut BoxIo, proxy: &Proxy, target: Target, port: u16) -> Result<(), Fail> {
    let has_login = proxy.username.is_some();
    io.write_all(if has_login { &[5, 2, 0, 2] } else { &[5, 1, 0] })
        .await?;
    io.flush().await?;
    let mut choice = [0; 2];
    io.read_exact(&mut choice).await?;
    match choice {
        [5, 0] => {}
        [5, 2] if has_login => login(io, proxy).await?,
        [5, 2 | 0xff] => {
            return Err(Fail::Proxy(if has_login {
                "it does not accept username and password authentication".into()
            } else {
                "it requires a username and password".into()
            }));
        }
        _ => {
            return Err(Fail::Proxy(
                "it sent an invalid response; this may not be SOCKS5".into(),
            ));
        }
    }

    let mut message = vec![5, 1, 0];
    match target {
        Target::Address(IpAddr::V4(ip)) => {
            message.push(1);
            message.extend(ip.octets());
        }
        Target::Address(IpAddr::V6(ip)) => {
            message.push(4);
            message.extend(ip.octets());
        }
        Target::Name(name) => {
            message.push(3);
            message.push(short_len(&name, "host name")?);
            message.extend(name.as_bytes());
        }
    }
    message.extend(port.to_be_bytes());
    io.write_all(&message).await?;
    io.flush().await?;

    let mut reply = [0; 4];
    io.read_exact(&mut reply).await?;
    if reply[1] != 0 {
        return Err(Fail::Proxy(refusal(reply[1])));
    }
    // The address the proxy connected from; read all of it so it does not mix into later data.
    let address_len = match reply[3] {
        1 => 4,
        4 => 16,
        3 => io.read_u8().await? as usize,
        _ => return Err(Fail::Proxy("its response is not valid SOCKS5".into())),
    };
    let mut rest = vec![0; address_len + 2];
    io.read_exact(&mut rest).await?;
    Ok(())
}

async fn login(io: &mut BoxIo, proxy: &Proxy) -> Result<(), Fail> {
    let mut message = vec![1];
    let password = proxy.password.as_deref().unwrap_or_default();
    for (text, what) in [
        (proxy.username.as_deref().unwrap_or_default(), "username"),
        (password, "password"),
    ] {
        message.push(short_len(text, what)?);
        message.extend(text.as_bytes());
    }
    io.write_all(&message).await?;
    io.flush().await?;
    let mut reply = [0; 2];
    io.read_exact(&mut reply).await?;
    if reply[1] == 0 {
        Ok(())
    } else {
        Err(Fail::Proxy("it rejected the username and password".into()))
    }
}

fn short_len(text: &str, what: &str) -> Result<u8, Fail> {
    let too_long = |_| Fail::Proxy(format!("the {what} is longer than 255 bytes"));
    u8::try_from(text.len()).map_err(too_long)
}

fn refusal(code: u8) -> String {
    match code {
        2 => "its rules do not allow connecting to this target".into(),
        3 => "the target network is unreachable".into(),
        4 => "the target is unreachable, or its name was not found".into(),
        5 => "the target refused the connection".into(),
        6 => "connecting to the target took too long".into(),
        8 => "it does not support this address type".into(),
        code => format!("it could not connect to the target (code {code})"),
    }
}
