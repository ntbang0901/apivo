//! Mở cổng trên máy, và nói tên chương trình đang giữ cổng đã bận.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket},
    process::Command,
};

use tokio::net::{TcpListener, TcpSocket};

/// Nghe cùng một cổng trên mọi địa chỉ. `wanted` là 0 thì lấy cổng nào còn trống ở địa chỉ đầu.
pub async fn bind(addresses: &[IpAddr], wanted: u16) -> io::Result<(u16, Vec<TcpListener>)> {
    loop {
        match bind_once(addresses, wanted).await {
            // Cổng trống ở địa chỉ đầu có thể đang bận ở địa chỉ sau, khi đó chọn cổng khác.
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
            // Máy tắt IPv6 thì nơi gọi cũng không dùng nó.
            Err(error) if !listeners.is_empty() && error.kind() != io::ErrorKind::AddrInUse => {}
            Err(error) => return Err(error),
        }
    }
    Ok((port, listeners))
}

/// Có chương trình đang nghe cổng này ở mọi địa chỉ của máy không. macOS vẫn cho mở cùng cổng ở riêng
/// `127.0.0.1`, và khi đó lời gọi tới chương trình kia âm thầm đi vào đây.
pub(crate) fn is_taken_everywhere(port: u16) -> bool {
    let everywhere: [IpAddr; 2] = [Ipv4Addr::UNSPECIFIED.into(), Ipv6Addr::UNSPECIFIED.into()];
    everywhere.into_iter().any(|address| {
        let tried = match address {
            IpAddr::V4(_) => TcpSocket::new_v4(),
            IpAddr::V6(_) => TcpSocket::new_v6(),
        }
        .and_then(|socket| {
            // Cổng mà một mock vừa bỏ còn vài kết nối đang đóng dở, không phải đang bận.
            socket.set_reuseaddr(true)?;
            // Chỉ giữ chỗ chứ không nghe, nên tường lửa của máy không hỏi gì.
            socket.bind(SocketAddr::new(address, port))
        });
        tried.is_err_and(|error| error.kind() == io::ErrorKind::AddrInUse)
    })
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
