//! Mở cổng trên máy, và nói tên chương trình đang giữ cổng đã bận.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, UdpSocket},
    process::Command,
};

use tokio::net::TcpListener;

/// Nghe cùng một cổng trên mọi địa chỉ. `wanted` là 0 thì lấy cổng nào còn trống ở địa chỉ đầu.
pub async fn bind(addresses: &[IpAddr], wanted: u16) -> io::Result<(u16, Vec<TcpListener>)> {
    let mut listeners: Vec<TcpListener> = vec![];
    let mut port = wanted;
    for address in addresses {
        match TcpListener::bind((*address, port)).await {
            Ok(listener) => {
                port = listener.local_addr()?.port();
                listeners.push(listener);
            }
            // Máy tắt IPv6 thì nơi gọi cũng không dùng nó.
            Err(error) if !listeners.is_empty() && error.kind() != io::ErrorKind::AddrInUse => {}
            Err(error) => return Err(error),
        }
    }
    Ok((port, listeners))
}

/// Địa chỉ mà máy khác trong mạng nội bộ dùng để gọi máy này. Không gói tin nào được gửi đi.
pub fn lan_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// Tên chương trình đang giữ cổng, để người dùng biết phải tắt cái gì.
pub fn holder(port: u16) -> Option<String> {
    let output = Command::new("lsof")
        .args(["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-Fpc"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = |kind: char| text.lines().find_map(|line| line.strip_prefix(kind));
    Some(format!("{} (PID {})", line('c')?, line('p')?))
}
