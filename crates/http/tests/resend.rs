//! An old connection dies right at send time: when to resend automatically, and when to report the error.

mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use common::{pki::*, *};
use s1post_core::Request;
use s1post_http::{Client, ClientConfig, HttpError, SendOptions, VersionChoice};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The first connection answers once, takes the whole second request and closes without a word.
async fn reads_then_dies(mut conn: Conn) {
    conn.request().await;
    conn.send(OK).await;
    if conn.index == 0 {
        conn.request().await;
    } else {
        replies(conn).await;
    }
}

/// Closes with an RST instead of a FIN, like a server with SO_LINGER at 0 or some firewalls.
async fn server_that_cuts() -> Server {
    let abrupt = |io: tokio::net::TcpStream| async {
        io.set_zero_linger().unwrap();
        Some(Box::new(io) as Box<dyn Io>)
    };
    wrapped("127.0.0.1:0", abrupt, reads_then_dies).await
}

struct Secure {
    client: Client,
    identity: Cert,
    _ca: Temp,
}

fn secure() -> Secure {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    let config = ClientConfig {
        extra_ca: vec![ca.0.clone()],
        ..ClientConfig::default()
    };
    Secure {
        client: Client::new(config).unwrap(),
        identity,
        _ca: ca,
    }
}

#[tokio::test]
async fn post_the_server_has_read_is_never_sent_twice() {
    let s = secure();
    let polite = server(reads_then_dies).await;
    let abrupt = server_that_cuts().await;
    let tls = tls_server(acceptor(&s.identity, &[]), reads_then_dies).await;
    for (server, url) in [
        (&polite, polite.url("/")),
        (&abrupt, abrupt.url("/")),
        (&tls, tls.https("localhost", "/")),
    ] {
        send(&s.client, get(&url)).await;
        let error = fail(&s.client, post(&url, "pay"), &options()).await;
        assert!(matches!(error, HttpError::Closed), "{url}: {error:?}");
        let paid = server
            .requests()
            .iter()
            .filter(|r| r.body == b"pay")
            .count();
        assert_eq!(paid, 1, "{url}");
    }
}

#[tokio::test]
async fn harmless_request_is_sent_again() {
    for server in [server(reads_then_dies).await, server_that_cuts().await] {
        let client = client();
        send(&client, get(&server.url("/1"))).await;
        let mut put = request("PUT", &server.url("/2"));
        put.body = "same".into();
        let exchange = send(&client, put).await;
        let hop = exchange.last();
        assert!(!hop.connection.as_ref().unwrap().reused);
        assert!(hop.timings.tcp.is_some());
        assert_eq!(hop.request.body_bytes, 4);
        let seen: Vec<_> = server
            .requests()
            .iter()
            .map(|r| (r.line(), r.body.clone()))
            .collect();
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[1], seen[2]);
    }
}

/// The first connection closes while the second request is still in flight.
///
/// On one machine packets travel too fast for the two to overlap, so the server fakes it: it closes its
/// sending side on the first byte, then waits as if the line had latency. It does not read the rest, so
/// the operating system answers with an RST, just as when data reaches a closed connection.
async fn closes_too_early(mut conn: Conn) {
    if conn.index > 0 {
        return replies(conn).await;
    }
    conn.request().await;
    conn.send(OK).await;
    let _ = conn.io.read(&mut [0; 1]).await;
    let _ = conn.io.shutdown().await;
    tokio::time::sleep(Duration::from_millis(30)).await;
}

#[tokio::test]
async fn post_that_came_too_late_is_sent_again() {
    let s = secure();
    let plain = server(closes_too_early).await;
    let tls = tls_server(acceptor(&s.identity, &[]), closes_too_early).await;
    let body = "x".repeat(60_000);
    for (server, url) in [
        (&plain, plain.url("/")),
        (&tls, tls.https("localhost", "/")),
    ] {
        send(&s.client, get(&url)).await;
        let exchange = send(&s.client, post(&url, body.clone())).await;
        assert!(!exchange.last().connection.as_ref().unwrap().reused);
        let whole = server
            .requests()
            .iter()
            .filter(|r| r.body == body.as_bytes())
            .count();
        assert_eq!((whole, server.accepted()), (1, 2), "{url}");
    }
}

/// A hand-written HTTP/2 frame, so the server can do what the h2 crate does not allow.
fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = (payload.len() as u32).to_be_bytes()[1..].to_vec();
    out.extend([kind, flags]);
    out.extend(stream.to_be_bytes());
    out.extend(payload);
    out
}

const HEADERS: u8 = 1;
const SETTINGS: u8 = 4;
const GOAWAY: u8 = 7;
const END_STREAM: u8 = 1;
const END_HEADERS: u8 = 4;
const ACK: u8 = 1;

/// Reads until the client has sent the whole request on this stream. Returns false if the connection closes first.
async fn whole_stream(conn: &mut Conn, stream: u32) -> bool {
    loop {
        let Some(head) = conn.take(9).await else {
            return false;
        };
        let len = u32::from_be_bytes([0, head[0], head[1], head[2]]);
        if conn.take(len as usize).await.is_none() {
            return false;
        }
        let id = u32::from_be_bytes(head[5..].try_into().unwrap());
        if id == stream && head[3] <= HEADERS && head[4] & END_STREAM != 0 {
            return true;
        }
    }
}

/// An HTTP/2 server that answers the first request, takes the whole second one, then sends goodbye and closes.
async fn h2_that_dies(goodbye: Vec<u8>) -> (Server, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let counter = count.clone();
    let server = server(move |mut conn| {
        let (goodbye, count) = (goodbye.clone(), counter.clone());
        async move {
            conn.take("PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".len()).await;
            conn.send(frame(SETTINGS, 0, 0, &[])).await;
            conn.send(frame(SETTINGS, ACK, 0, &[])).await;
            for stream in (1..).step_by(2) {
                if !whole_stream(&mut conn, stream).await {
                    return;
                }
                count.fetch_add(1, Ordering::SeqCst);
                if conn.index == 0 && stream == 3 {
                    return conn.send(&goodbye).await;
                }
                // 0x88 is ":status: 200" in the HPACK static table.
                let answer = frame(HEADERS, END_STREAM | END_HEADERS, stream, &[0x88]);
                conn.send(answer).await;
            }
        }
    })
    .await;
    (server, count)
}

fn goaway(last_stream: u32, code: u32) -> Vec<u8> {
    let payload = [last_stream.to_be_bytes(), code.to_be_bytes()].concat();
    frame(GOAWAY, 0, 0, &payload)
}

#[tokio::test]
async fn http2_follows_what_the_server_says_it_processed() {
    let http2 = SendOptions {
        version: VersionChoice::Http2Direct,
        ..options()
    };
    let first = 1;
    let both = 3;
    for (goodbye, post_again) in [
        (vec![], false),
        (goaway(both, 0), false),
        (goaway(first, 0), true),
        (goaway(first, 11), true),
    ] {
        for (method, again) in [("POST", post_again), ("GET", true)] {
            let (server, count) = h2_that_dies(goodbye.clone()).await;
            let client = client();
            send_with(&client, get(&server.url("/")), &http2)
                .await
                .unwrap();
            let request = Request {
                body: "pay".into(),
                ..request(method, &server.url("/"))
            };
            let result = send_with(&client, request, &http2).await;
            let label = format!("{method} {goodbye:?}: {result:?}");
            assert_eq!(result.is_ok(), again, "{label}");
            assert_eq!(
                count.load(Ordering::SeqCst),
                if again { 3 } else { 2 },
                "{label}"
            );
        }
    }
}
