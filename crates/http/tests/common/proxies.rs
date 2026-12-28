//! Small HTTP and SOCKS proxies. Every target is connected to a given address, so tests never leave
//! the machine.

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncWriteExt, copy_bidirectional},
    net::TcpStream,
};

use super::{Conn, Server, server};

/// Joins both ends, along with the bytes already read ahead.
async fn relay(mut conn: Conn, to: SocketAddr) {
    let mut target = TcpStream::connect(to).await.unwrap();
    target.write_all(&conn.buf).await.unwrap();
    let _ = copy_bidirectional(&mut conn.io, &mut target).await;
}

/// Opens the tunnel when Proxy-Authorization is what was expected, otherwise 407.
pub async fn tunnel_proxy(to: SocketAddr, authorization: Option<&'static str>) -> Server {
    server(move |mut conn| async move {
        let request = conn.request().await.unwrap();
        assert!(request.line().starts_with("CONNECT "), "{}", request.line());
        if request.header("proxy-authorization").as_deref() == authorization {
            conn.send("HTTP/1.1 200 Connection established\r\nVia: test\r\n\r\n")
                .await;
            relay(conn, to).await;
        } else {
            conn.send("HTTP/1.1 407 Proxy Authentication Required\r\nContent-Length: 0\r\n\r\n")
                .await;
        }
    })
    .await
}

/// What the client told the SOCKS proxy: the login, then the address type, address and port.
pub type Heard = Arc<Mutex<Vec<String>>>;

pub async fn socks_proxy(
    to: SocketAddr,
    login: Option<(&'static str, &'static str)>,
    refuse: u8,
) -> (Server, Heard) {
    let heard = Heard::default();
    let log = heard.clone();
    let server = server(move |mut conn| {
        let log = log.clone();
        async move {
            let first = conn.take(1).await.unwrap()[0];
            let done = if first == 5 {
                socks5(&mut conn, &log, login, refuse).await
            } else {
                assert_eq!(first, 4);
                socks4(&mut conn, &log, refuse).await
            };
            if done.is_some() {
                relay(conn, to).await;
            }
        }
    })
    .await;
    (server, heard)
}

async fn text(conn: &mut Conn) -> Option<String> {
    let len = conn.take(1).await?[0] as usize;
    Some(String::from_utf8(conn.take(len).await?).unwrap())
}

async fn zero_ended(conn: &mut Conn) -> Option<String> {
    let mut out = vec![];
    loop {
        match conn.take(1).await?[0] {
            0 => return Some(String::from_utf8(out).unwrap()),
            byte => out.push(byte),
        }
    }
}

async fn socks5(
    conn: &mut Conn,
    log: &Heard,
    login: Option<(&str, &str)>,
    refuse: u8,
) -> Option<()> {
    let count = conn.take(1).await?[0] as usize;
    let methods = conn.take(count).await?;
    let wanted = if login.is_some() { 2 } else { 0 };
    if !methods.contains(&wanted) {
        conn.send([5, 0xff]).await;
        return None;
    }
    conn.send([5, wanted]).await;
    if let Some((user, password)) = login {
        assert_eq!(conn.take(1).await?, [1]);
        let given = (text(conn).await?, text(conn).await?);
        let ok = given == (user.to_owned(), password.to_owned());
        conn.send([1, u8::from(!ok)]).await;
        if !ok {
            return None;
        }
    }
    let head = conn.take(4).await?;
    assert_eq!(head[..3], [5, 1, 0]);
    let host = match head[3] {
        1 => format!("v4 {:?}", conn.take(4).await?),
        3 => format!("name {}", text(conn).await?),
        4 => format!("v6 {:?}", conn.take(16).await?),
        other => panic!("unknown address type {other}"),
    };
    let port = conn.take(2).await?;
    let port = u16::from_be_bytes([port[0], port[1]]);
    log.lock().unwrap().push(format!("{host} {port}"));
    // Return the address as a host name: its length varies, the easiest to read wrong.
    conn.send([&[5, refuse, 0, 3, 5][..], b"proxy", &[0, 80]].concat())
        .await;
    (refuse == 0).then_some(())
}

async fn socks4(conn: &mut Conn, log: &Heard, refuse: u8) -> Option<()> {
    let head = conn.take(7).await?;
    assert_eq!(head[0], 1);
    let port = u16::from_be_bytes([head[1], head[2]]);
    let user = zero_ended(conn).await?;
    let host = if head[3..6] == [0, 0, 0] && head[6] != 0 {
        format!("name {}", zero_ended(conn).await?)
    } else {
        format!("v4 {:?}", &head[3..])
    };
    log.lock().unwrap().push(format!("{user}@{host} {port}"));
    conn.send([0, if refuse == 0 { 90 } else { refuse }, 0, 0, 0, 0, 0, 0])
        .await;
    (refuse == 0).then_some(())
}
