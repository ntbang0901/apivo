//! HTTP/2 over TLS and h2c, talking to a server built with the h2 crate.

mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use bytes::Bytes;
use common::{pki::*, *};
use h2::{
    Reason, RecvStream,
    server::{Connection, SendResponse},
};
use openssl::ssl::{AlpnError, SslAcceptorBuilder, SslVerifyMode, select_next_proto};
use s1post_core::HttpVersion;
use s1post_http::{Client, ClientConfig, ConnectionUse, HttpError, SendOptions, VersionChoice};
use tokio::sync::{Barrier, Notify};

type H2Server = Connection<Box<dyn Io>, Bytes>;
type Incoming = http::Request<RecvStream>;

async fn accept(conn: Conn) -> Option<H2Server> {
    h2::server::Builder::new()
        .initial_window_size(1 << 20)
        .initial_connection_window_size(1 << 20)
        .handshake(conn.io)
        .await
        .ok()
}

/// Runs each stream in its own task until the connection closes.
async fn serve<F, Fut>(mut connection: H2Server, handler: F)
where
    F: Fn(Incoming, SendResponse<Bytes>) -> Fut,
    Fut: Future<Output = ()> + Send + 'static,
{
    while let Some(Ok((request, respond))) = connection.accept().await {
        tokio::spawn(handler(request, respond));
    }
}

async fn h2c<F, Fut>(handler: F) -> Server
where
    F: Fn(Incoming, SendResponse<Bytes>) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    server(move |conn| {
        let handler = handler.clone();
        async move {
            if let Some(connection) = accept(conn).await {
                serve(connection, handler).await;
            }
        }
    })
    .await
}

fn offering(mut acceptor: SslAcceptorBuilder, protocols: &'static [u8]) -> SslAcceptorBuilder {
    acceptor.set_alpn_select_callback(move |_, client| {
        select_next_proto(protocols, client).ok_or(AlpnError::NOACK)
    });
    acceptor
}

fn reply(status: u16) -> http::Response<()> {
    http::Response::builder().status(status).body(()).unwrap()
}

fn answer(mut respond: SendResponse<Bytes>, body: impl Into<Bytes>) {
    if let Ok(mut stream) = respond.send_response(reply(200), false) {
        let _ = stream.send_data(body.into(), true);
    }
}

async fn read_all(mut body: RecvStream) -> Vec<u8> {
    let mut all = vec![];
    while let Some(Ok(data)) = body.data().await {
        let _ = body.flow_control().release_capacity(data.len());
        all.extend_from_slice(&data);
    }
    all
}

/// Echoes the body it received, respecting the client's window.
async fn echo(request: Incoming, mut respond: SendResponse<Bytes>) {
    let mut body = Bytes::from(read_all(request.into_body()).await);
    let mut stream = respond.send_response(reply(200), body.is_empty()).unwrap();
    while !body.is_empty() {
        stream.reserve_capacity(body.len());
        let Some(Ok(room)) = std::future::poll_fn(|cx| stream.poll_capacity(cx)).await else {
            return;
        };
        let part = body.split_to(room.min(body.len()));
        if stream.send_data(part, body.is_empty()).is_err() {
            return;
        }
    }
}

fn http2() -> SendOptions {
    SendOptions {
        version: VersionChoice::Http2Direct,
        ..options()
    }
}

struct Secure {
    identity: Cert,
    client: Client,
    _ca: Temp,
}

fn secure() -> Secure {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    let client = Client::new(ClientConfig {
        extra_ca: vec![ca.0.clone()],
        ..ClientConfig::default()
    });
    Secure {
        identity,
        client: client.unwrap(),
        _ca: ca,
    }
}

#[tokio::test]
async fn negotiated_requests_follow_the_header_rules() {
    let s = secure();
    let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
    let acceptor = offering(acceptor(&s.identity, &[]), b"\x02h2\x08http/1.1");
    let server = tls_server(acceptor, move |conn| {
        let tell = tell.clone();
        async move {
            serve(accept(conn).await.unwrap(), move |request, respond| {
                let tell = tell.clone();
                async move {
                    let (head, body) = request.into_parts();
                    tell.send((head, read_all(body).await)).unwrap();
                    let mut respond = respond;
                    let response = http::Response::builder()
                        .status(201)
                        .header("X-Two", "1")
                        .header("X-Two", "2")
                        .header(
                            "X-Ten",
                            http::HeaderValue::from_bytes("tiếng Việt".as_bytes()).unwrap(),
                        )
                        .body(())
                        .unwrap();
                    respond
                        .send_response(response, false)
                        .unwrap()
                        .send_data("ok".into(), true)
                        .unwrap();
                }
            })
            .await;
        }
    })
    .await;
    let mut request = post(&server.https("localhost", "/a%20b?q=1#f"), "body");
    for (name, value) in [
        ("X-Mixed-Case", "ề"),
        ("Dup", "1"),
        ("dup", "2"),
        ("Connection", "keep-alive, X-Hop"),
        ("X-Hop", "drop me"),
        ("Keep-Alive", "5"),
        ("TE", "trailers"),
        ("Authorization", "Bearer x"),
    ] {
        request.headers.push(name, value);
    }
    let exchange = send(&s.client, request).await;
    let (head, body) = told.recv().await.unwrap();
    assert_eq!(head.version, http::Version::HTTP_2);
    assert_eq!(
        head.uri.to_string(),
        server.https("localhost", "/a%20b?q=1")
    );
    let seen: Vec<_> = head
        .headers
        .iter()
        .map(|(n, v)| (n.as_str(), std::str::from_utf8(v.as_bytes()).unwrap()))
        .collect();
    let expected = [
        ("x-mixed-case", "ề"),
        ("dup", "1"),
        ("dup", "2"),
        ("te", "trailers"),
        ("authorization", "Bearer x"),
        ("content-length", "4"),
    ];
    assert_eq!(seen, expected);
    assert_eq!(body, b"body");

    let hop = exchange.last();
    assert_eq!(hop.request.version, HttpVersion::Http2);
    let shown: Vec<_> = hop
        .request
        .headers
        .iter()
        .map(|h| (h.name.as_str(), h.value.as_str()))
        .collect();
    assert_eq!(shown, expected);
    assert_eq!(hop.request.body_bytes, 4);
    assert_eq!(
        hop.connection
            .as_ref()
            .unwrap()
            .tls
            .as_ref()
            .unwrap()
            .alpn
            .as_deref(),
        Some("h2")
    );
    let response = exchange.response();
    assert_eq!(
        (response.status, response.version),
        (201, HttpVersion::Http2)
    );
    assert_eq!(
        response.headers.get_all("x-two").collect::<Vec<_>>(),
        ["1", "2"]
    );
    assert_eq!(response.headers.get("x-ten"), Some("tiếng Việt"));
    assert_eq!(
        (response.body.as_ref(), response.body_bytes),
        (&b"ok"[..], 2)
    );
}

#[tokio::test]
async fn version_choice_decides_what_is_offered() {
    let s = secure();
    let old = tls_server(
        offering(acceptor(&s.identity, &[]), b"\x08http/1.1"),
        replies,
    )
    .await;
    let exchange = send(&s.client, get(&old.https("localhost", "/"))).await;
    assert_eq!(exchange.response().version, HttpVersion::Http11);
    let error = fail(&s.client, get(&old.https("localhost", "/")), &http2()).await;
    assert!(
        error.to_string().contains("does not support HTTP/2")
            || matches!(error, HttpError::Tls { .. }),
        "{error}"
    );

    // The server supports both and the user picks HTTP/1.1.
    let both = tls_server(
        offering(acceptor(&s.identity, &[]), b"\x02h2\x08http/1.1"),
        replies,
    )
    .await;
    let http1 = SendOptions {
        version: VersionChoice::Http1,
        ..options()
    };
    // A pinned connection for NTLM authentication, which cannot run over HTTP/2.
    let pinned = SendOptions {
        connection: ConnectionUse::Pinned(1),
        ..options()
    };
    for options in [http1, pinned] {
        let request = get(&both.https("localhost", "/"));
        let exchange = send_with(&s.client, request, &options).await.unwrap();
        assert_eq!(exchange.response().version, HttpVersion::Http11);
    }
}

#[tokio::test]
async fn cleartext_http2_needs_no_upgrade() {
    let server = h2c(echo).await;
    let client = client();
    for body in ["", "một ít chữ"] {
        let exchange = send_with(&client, post(&server.url("/"), body), &http2())
            .await
            .unwrap();
        assert_eq!(exchange.response().version, HttpVersion::Http2);
        assert_eq!(exchange.response().body, body);
    }
    assert_eq!(server.accepted(), 1);

    let old = server_that_speaks_http1().await;
    let secure_only = SendOptions {
        version: VersionChoice::Http2,
        ..options()
    };
    let exchange = send_with(&client, get(&old.url("/")), &secure_only).await;
    let version = exchange.unwrap().last().request.version;
    assert_eq!(version, s1post_core::HttpVersion::Http11);
    let error = fail(&client, get(&old.url("/")), &http2()).await;
    assert!(error.to_string().contains("HTTP/1.1"), "{error}");
}

async fn server_that_speaks_http1() -> Server {
    server(|mut conn| async move {
        conn.more().await;
        conn.send("HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")
            .await;
        conn.closed().await;
    })
    .await
}

#[tokio::test]
async fn bodies_larger_than_any_window_arrive_whole() {
    let server = h2c(echo).await;
    let body: Vec<u8> = (0..20_000_000u32).map(|i| (i / 7) as u8).collect();
    let exchange = send_with(&client(), post(&server.url("/"), body.clone()), &http2())
        .await
        .unwrap();
    assert!(exchange.response().body == body);
    assert_eq!(exchange.last().request.body_bytes, body.len() as u64);
}

#[tokio::test]
async fn simultaneous_requests_share_one_connection() {
    let s = secure();
    let barrier = Arc::new(Barrier::new(20));
    let server = tls_server(
        offering(acceptor(&s.identity, &[]), b"\x02h2"),
        move |conn| {
            let barrier = barrier.clone();
            async move {
                serve(accept(conn).await.unwrap(), move |request, respond| {
                    let barrier = barrier.clone();
                    async move {
                        barrier.wait().await;
                        answer(respond, request.uri().path().to_owned());
                    }
                })
                .await;
            }
        },
    )
    .await;
    let mut reused = 0;
    let sends: Vec<_> = (0..20)
        .map(|n| {
            let (client, request) = (
                s.client.clone(),
                get(&server.https("localhost", &format!("/{n}"))),
            );
            tokio::spawn(async move { send(&client, request).await })
        })
        .collect();
    for (n, handle) in sends.into_iter().enumerate() {
        let exchange = handle.await.unwrap();
        assert_eq!(exchange.response().body, format!("/{n}"));
        reused += usize::from(exchange.last().connection.as_ref().unwrap().reused);
    }
    assert_eq!((server.accepted(), reused), (1, 19));
}

/// The server allows only a few concurrent streams, and says so after the client is ready to flood it.
#[tokio::test]
async fn burst_stays_within_the_stream_limit() {
    for (limit, says_goodbye) in [(1, false), (5, false), (5, true), (100, true)] {
        let server = server(move |conn| async move {
            let is_first = conn.index == 0;
            let mut connection: H2Server = h2::server::Builder::new()
                .max_concurrent_streams(limit)
                .handshake(conn.io)
                .await
                .unwrap();
            let mut count = 0;
            while let Some(Ok((request, respond))) = connection.accept().await {
                count += 1;
                if says_goodbye && is_first && count == 20 {
                    connection.graceful_shutdown();
                }
                tokio::spawn(echo(request, respond));
            }
            // Closing the socket while the client is still writing makes the system send RST, the unread goodbye
            // is lost with it, and a request on a fresh connection may not be resent by itself.
            tokio::time::sleep(Duration::from_millis(500)).await;
        })
        .await;
        let client = client();
        let sends: Vec<_> = (0..50)
            .map(|n| {
                let (client, body) = (client.clone(), format!("{n}").repeat(2000));
                let mut request = post(&server.url("/"), body.clone());
                if says_goodbye {
                    // If the server closes the connection too early, the goodbye may get lost on the way, and then
                    // only requests that are safe to repeat are resent.
                    request.method = "PUT".into();
                }
                tokio::spawn(async move {
                    let exchange = send_with(&client, request, &http2()).await.unwrap();
                    assert_eq!(exchange.response().body, body);
                })
            })
            .collect();
        for handle in sends {
            handle.await.unwrap();
        }
        // With 100 streams all 50 requests may already be on the first connection before the server says bye.
        let most = 1 + usize::from(says_goodbye);
        let least = if limit < 50 { most } else { 1 };
        let found = server.accepted();
        assert!(
            (least..=most).contains(&found),
            "{limit} {says_goodbye}: {found}"
        );
    }
}

#[tokio::test]
async fn goodbye_from_the_server_moves_to_a_new_connection() {
    // The server says goodbye after every request: the next one must use a new connection, not fail.
    let server = server(|conn| async move {
        let mut connection = accept(conn).await.unwrap();
        if let Some(Ok((_, respond))) = connection.accept().await {
            answer(respond, "ok");
            connection.graceful_shutdown();
            while connection.accept().await.is_some() {}
        }
    })
    .await;
    let client = client();
    for _ in 0..5 {
        let exchange = send_with(&client, post(&server.url("/"), "x"), &http2())
            .await
            .unwrap();
        assert_eq!(exchange.response().body, "ok");
    }
    assert_eq!(server.accepted(), 5);
}

#[tokio::test]
async fn refused_streams_are_sent_again_but_not_forever() {
    let count = Arc::new(AtomicUsize::new(0));
    let refuse = |times: usize| {
        let count = count.clone();
        move |_: Incoming, mut respond: SendResponse<Bytes>| {
            let count = count.clone();
            async move {
                if count.fetch_add(1, Ordering::SeqCst) < times {
                    respond.send_reset(Reason::REFUSED_STREAM);
                } else {
                    answer(respond, "ok");
                }
            }
        }
    };
    let server = h2c(refuse(1)).await;
    let exchange = send_with(&client(), post(&server.url("/"), "x"), &http2())
        .await
        .unwrap();
    assert_eq!(exchange.response().body, "ok");

    count.store(0, Ordering::SeqCst);
    let server = h2c(refuse(usize::MAX)).await;
    let error = fail(&client(), post(&server.url("/"), "x"), &http2()).await;
    assert!(matches!(error, HttpError::Protocol(_)), "{error:?}");
    assert_eq!(count.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn reset_stream_fails_alone() {
    let server = h2c(|request, mut respond| async move {
        match request.uri().path() {
            "/reset" => respond.send_reset(Reason::INTERNAL_ERROR),
            "/midway" => {
                let mut stream = respond.send_response(reply(200), false).unwrap();
                stream.send_data("half".into(), false).unwrap();
                tokio::time::sleep(Duration::from_millis(50)).await;
                stream.send_reset(Reason::INTERNAL_ERROR);
            }
            _ => answer(respond, "ok"),
        }
    })
    .await;
    let client = client();
    let error = fail(&client, post(&server.url("/reset"), "x"), &http2()).await;
    assert!(
        matches!(&error, HttpError::Protocol(r) if r.contains("reset the HTTP/2 stream")),
        "{error:?}"
    );
    assert_eq!(error.code(), "ERR_HTTP2_STREAM_ERROR");
    let error = send_with(&client, get(&server.url("/midway")), &http2())
        .await
        .unwrap_err();
    assert_eq!(error.hops[0].response.as_ref().unwrap().body, "half");
    send_with(&client, get(&server.url("/")), &http2())
        .await
        .unwrap();
    assert_eq!(server.accepted(), 1, "the connection is still in use");
}

#[tokio::test]
async fn unfinished_body_does_not_hold_up_a_redirect() {
    let server = h2c(|request, mut respond| async move {
        if request.uri().path() == "/t" {
            return answer(respond, "ok");
        }
        let mut found = reply(302);
        let to = http::HeaderValue::from_static("/t");
        found.headers_mut().insert("location", to);
        let _stream = respond.send_response(found, false).unwrap();
        std::future::pending().await
    })
    .await;
    let started = std::time::Instant::now();
    let exchange = send_with(&client(), get(&server.url("/")), &http2())
        .await
        .unwrap();
    assert_eq!(exchange.response().body, "ok");
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(server.accepted(), 1, "the connection is still in use");
}

#[tokio::test]
async fn a_body_of_the_wrong_length_is_explained() {
    let server = h2c(|_, mut respond| async move {
        let mut head = reply(200);
        head.headers_mut().insert("content-length", 9.into());
        let mut stream = respond.send_response(head, false).unwrap();
        stream.send_data("half".into(), true).unwrap();
    })
    .await;
    let error = fail(&client(), get(&server.url("/")), &http2()).await;
    assert!(error.to_string().contains("the 9 bytes"), "{error}");
    assert_eq!(error.code(), "ERR_HTTP2_STREAM_ERROR");
}

#[tokio::test]
async fn server_can_insist_on_http1() {
    let s = secure();
    let acceptor = offering(acceptor(&s.identity, &[]), b"\x02h2\x08http/1.1");
    let server = tls_server(acceptor, |mut conn| async move {
        while conn.buf.len() < 3 {
            if !conn.more().await {
                return;
            }
        }
        if !conn.buf.starts_with(b"PRI") {
            return replies(conn).await;
        }
        let read = std::io::Cursor::new(std::mem::take(&mut conn.buf));
        let (reader, writer) = tokio::io::split(conn.io);
        let io = tokio::io::join(tokio::io::AsyncReadExt::chain(read, reader), writer);
        let mut connection = h2::server::handshake(io).await.unwrap();
        while let Some(Ok((_, mut respond))) = connection.accept().await {
            let _: &mut SendResponse<Bytes> = &mut respond;
            respond.send_reset(Reason::HTTP_1_1_REQUIRED);
        }
    })
    .await;
    let exchange = send(&s.client, get(&server.https("localhost", "/"))).await;
    assert_eq!(exchange.response().version, HttpVersion::Http11);
    assert_eq!(exchange.last().request.version, HttpVersion::Http11);
    assert_eq!(server.requests()[0].line(), "GET / HTTP/1.1");
    let error = fail(&s.client, get(&server.https("localhost", "/")), &http2()).await;
    assert!(
        error.to_string().contains("HTTP_1_1_REQUIRED") || error.to_string().contains("HTTP/1.1"),
        "{error}"
    );
}

#[tokio::test]
async fn early_answer_stops_the_upload() {
    let server = h2c(|request, mut respond| async move {
        let mut stream = respond.send_response(reply(413), false).unwrap();
        stream.send_data("too big".into(), true).unwrap();
        // Dropping an unread body: h2 sends RST_STREAM(NO_ERROR), as the standard says.
        drop(request);
    })
    .await;
    let body = vec![7; 30_000_000];
    let exchange = send_with(&client(), post(&server.url("/"), body), &http2())
        .await
        .unwrap();
    assert_eq!(
        (
            exchange.response().status,
            exchange.response().body.as_ref()
        ),
        (413, &b"too big"[..])
    );
    assert!(exchange.last().request.body_bytes < 30_000_000);
}

#[tokio::test]
async fn trailers_and_expect_work() {
    let server = h2c(|request, mut respond| async move {
        assert_eq!(request.headers()["expect"], "100-continue");
        respond
            .send_informational(http::Response::builder().status(100).body(()).unwrap())
            .unwrap();
        let body = read_all(request.into_body()).await;
        let mut stream = respond.send_response(reply(200), false).unwrap();
        stream.send_data(body.into(), false).unwrap();
        let mut trailers = http::HeaderMap::new();
        trailers.insert("grpc-status", "0".parse().unwrap());
        stream.send_trailers(trailers).unwrap();
    })
    .await;
    let mut request = post(&server.url("/"), "waited");
    request.headers.push("Expect", "100-continue");
    let started = std::time::Instant::now();
    let exchange = send_with(&client(), request, &http2()).await.unwrap();
    assert!(
        started.elapsed() < Duration::from_millis(900),
        "it must go as soon as the 100 arrives"
    );
    assert_eq!(exchange.response().body, "waited");
    assert_eq!(exchange.response().trailers.get("grpc-status"), Some("0"));
}

#[tokio::test]
async fn dropping_one_request_leaves_the_others_and_the_client_leaves_nothing() {
    let before = tokio::runtime::Handle::current()
        .metrics()
        .num_alive_tasks();
    let (got, reset, gone) = (
        Arc::new(Notify::new()),
        Arc::new(Notify::new()),
        Arc::new(Notify::new()),
    );
    let (tell_got, tell_reset, tell_gone) = (got.clone(), reset.clone(), gone.clone());
    let server = server(move |conn| {
        let (got, reset, gone) = (tell_got.clone(), tell_reset.clone(), tell_gone.clone());
        async move {
            serve(accept(conn).await.unwrap(), move |request, mut respond| {
                let (got, reset) = (got.clone(), reset.clone());
                async move {
                    if request.uri().path() == "/hang" {
                        got.notify_one();
                        let _ = std::future::poll_fn(|cx| respond.poll_reset(cx)).await;
                        reset.notify_one();
                    } else {
                        answer(respond, "ok");
                    }
                }
            })
            .await;
            gone.notify_one();
        }
    })
    .await;
    let client = client();
    let options = http2();
    tokio::select! {
        _ = client.send(get(&server.url("/hang")), &options) => panic!("the server never answers"),
        _ = got.notified() => {}
    }
    let soon = Duration::from_secs(5);
    tokio::time::timeout(soon, reset.notified())
        .await
        .expect("the stream was not cancelled");
    send_with(&client, get(&server.url("/")), &http2())
        .await
        .unwrap();
    assert_eq!(server.accepted(), 1);
    drop(client);
    tokio::time::timeout(soon, gone.notified())
        .await
        .expect("the connection did not close");
    drop(server);
    let deadline = std::time::Instant::now() + soon;
    while tokio::runtime::Handle::current()
        .metrics()
        .num_alive_tasks()
        > before
    {
        assert!(
            std::time::Instant::now() < deadline,
            "tasks are left behind"
        );
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn demand_for_a_client_certificate_is_named_after_the_handshake() {
    let identity = issue(Spec::default(), None);
    let trust = file("late.pem", pem(&[&identity.cert]));
    let mut demanding = offering(acceptor(&identity, &[]), b"\x02h2");
    demanding.set_verify(SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT);
    let server = tls_server(demanding, common::pki::replies).await;
    let client = Client::new(ClientConfig {
        extra_ca: vec![trust.0.clone()],
        ..ClientConfig::default()
    })
    .unwrap();
    let url = server.https("localhost", "/");
    let error = fail(&client, get(&url), &options()).await;
    assert!(
        matches!(&error, HttpError::Tls { reason, .. } if reason.contains("client certificate")),
        "{error:?}"
    );
}

#[tokio::test]
async fn connection_cut_midway_is_reported_as_closed() {
    let server = server(|conn| async move {
        let mut connection = accept(conn).await.unwrap();
        if let Some(Ok((_, mut respond))) = connection.accept().await {
            let mut stream = respond.send_response(reply(200), false).unwrap();
            stream.send_data("half".into(), false).unwrap();
            let flush = std::future::poll_fn(|cx| connection.poll_closed(cx));
            let _ = tokio::time::timeout(Duration::from_millis(50), flush).await;
        }
    })
    .await;
    let error = send_with(&client(), get(&server.url("/")), &http2())
        .await
        .unwrap_err();
    assert!(matches!(error.error, HttpError::Closed), "{error:?}");
    assert_eq!(error.hops[0].response.as_ref().unwrap().body, "half");
}
