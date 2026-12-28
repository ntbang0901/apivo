//! Opens ports on this machine, and names the program holding a busy one.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket},
    process::Command,
};

use tokio::net::{TcpListener, TcpSocket};

/// Listens on the same port on every address. With `wanted` 0, takes any port free on the first address.
pub async fn bind(addresses: &[IpAddr], wanted: u16) -> io::Result<(u16, Vec<TcpListener>)> {
    loop {
        match bind_once(addresses, wanted).await {
            // A port free on the first address may be busy on a later one; then pick another.
            Err(error) if wanted == 0 && error.kind() == io::ErrorKind::AddrInUse => {}
            done => return done,
        }
    }
}

async fn bind_once(addresses: &[IpAddr], wanted: u16) -> io::Result<(u16, Vec<TcpListener>)> {
    let mut listeners: Vec<TcpListener> = vec![];
    let mut port = wanted;
    for address in addresses {
        match TcpListener::bind((*address, port)).await {
            Ok(listener) => {
                port = listener.local_addr()?.port();
                listeners.push(listener);
            }
            // With IPv6 off on the machine, callers do not use it either.
            Err(error) if !listeners.is_empty() && error.kind() != io::ErrorKind::AddrInUse => {}
            Err(error) => return Err(error),
        }
    }
    Ok((port, listeners))
}

/// Whether a program is listening on this port on every address of the machine. macOS still allows opening the
/// same port on `127.0.0.1` alone, and calls meant for that program then silently come here.
pub(crate) fn is_taken_everywhere(port: u16) -> bool {
    let everywhere: [IpAddr; 2] = [Ipv4Addr::UNSPECIFIED.into(), Ipv6Addr::UNSPECIFIED.into()];
    everywhere.into_iter().any(|address| {
        let tried = match address {
            IpAddr::V4(_) => TcpSocket::new_v4(),
            IpAddr::V6(_) => TcpSocket::new_v6(),
        }
        .and_then(|socket| {
            // A port a mock just released still has some connections closing; it is not busy.
            socket.set_reuseaddr(true)?;
            // Only holds the place without listening, so the machine's firewall asks nothing.
            socket.bind(SocketAddr::new(address, port))
        });
        tried.is_err_and(|error| error.kind() == io::ErrorKind::AddrInUse)
    })
}

/// The address other machines on the local network use to reach this one. No packet is sent.
pub fn lan_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// The name of the program holding the port, so the user knows what to close.
pub fn holder(port: u16) -> Option<String> {
    let output = Command::new("lsof")
        .args(["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-Fpc"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = |kind: char| text.lines().find_map(|line| line.strip_prefix(kind));
    Some(format!("{} (PID {})", line('c')?, line('p')?))
}
