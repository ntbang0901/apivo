use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};

use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::{TcpListener, TcpStream},
};

use super::*;
use crate::net::Io;

fn key(host: impl ToString) -> Key {
    Key {
        origin: Some((host.to_string(), 80)),
        proxy: None,
        tls: None,
        cleartext_h2: false,
    }
}

/// The client end and the server end of a real connection.
async fn connect(listener: &TcpListener) -> (TcpStream, TcpStream) {
    let client = TcpStream::connect(listener.local_addr().unwrap());
    let (client, server) = tokio::join!(client, listener.accept());
    (client.unwrap(), server.unwrap().0)
}

fn put(pool: &Pool, key: &Key, io: impl Io + 'static) {
    let info = Connection {
        mock: None,
        local: None,
        remote: None,
        reused: false,
        proxy: None,
        tls: None,
    };
    pool.put(key, H1::new(Box::new(io)), info, None);
}

fn ago(awake: u64, wall: u64) -> Moment {
    let now = Moment::now();
    Moment {
        awake: now.awake.checked_sub(Duration::from_secs(awake)).unwrap(),
        wall: now.wall - Duration::from_secs(wall),
    }
}

#[tokio::test]
async fn connection_is_forgotten_after_a_minute_even_if_the_machine_slept() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    for (since, usable) in [
        (ago(0, 0), true),
        (ago(50, 50), true),
        (ago(70, 70), false),
        // The machine sleeps for an hour: Instant stands still, only the wall clock moves.
        (ago(1, 3600), false),
        // The user sets the clock back.
        (ago(70, 0), false),
    ] {
        let (pool, key) = (Pool::default(), key("a.test"));
        let (client, _server) = connect(&listener).await;
        put(&pool, &key, client);
        lock(&pool.slots).get_mut(&key).unwrap().idle[0].since = since;
        assert_eq!(pool.take(&key, false).is_some(), usable, "{since:?}");
    }
}

#[tokio::test]
async fn oldest_connections_go_first_when_there_are_too_many() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let pool = Pool::default();
    let mut servers = vec![];
    for n in 0..MAX_IDLE + 2 {
        let (client, server) = connect(&listener).await;
        put(&pool, &key(n), client);
        servers.push(server);
    }
    let kept: Vec<bool> = (0..MAX_IDLE + 2)
        .map(|n| pool.take(&key(n), false).is_some())
        .collect();
    assert_eq!(kept[..3], [false, false, true]);
    assert_eq!(kept.iter().filter(|kept| **kept).count(), MAX_IDLE);
}

/// Like TLS when the server sends session tickets or a key update: bytes arrive with no data in them.
struct OnlyTickets(TcpStream);

impl AsyncRead for OnlyTickets {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        while self.0.try_read(&mut [0; 64]).is_ok_and(|got| got > 0) {}
        Poll::Pending
    }
}

impl AsyncWrite for OnlyTickets {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, data)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

impl Io for OnlyTickets {
    fn socket(&self) -> &TcpStream {
        &self.0
    }
}

#[tokio::test]
async fn tls_housekeeping_does_not_cost_the_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    for (tls, usable) in [(true, true), (false, false)] {
        let (pool, key) = (Pool::default(), key("a.test"));
        let (client, mut server) = connect(&listener).await;
        server.write_all(b"ticket").await.unwrap();
        client.readable().await.unwrap();
        match tls {
            true => put(&pool, &key, OnlyTickets(client)),
            false => put(&pool, &key, client),
        }
        assert_eq!(pool.take(&key, false).is_some(), usable, "{tls}");
    }
}
