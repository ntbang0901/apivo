//! HTTP/1.1 requests go out byte for byte.

mod common;

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use common::*;
use s1post_core::{Body, CookieStore, RefusedCookie, WireUrl};
use s1post_http::{Client, ClientConfig, HttpError, SendOptions};

#[tokio::test]
async fn head_is_written_byte_for_byte() {
    let server = always(OK).await;
    let mut request = get(&server.url("/a%20b?x=1&x=2"));
    for (name, value) in [
        ("X-Foo", "1"),
        ("accept", "*/*"),
        ("x-foo", "2"),
        ("X-Empty", ""),
        ("X-Viet", "xin chào"),
    ] {
        request.headers.push(name, value);
    }
    let exchange = send(&client(), request).await;

    let expected = format!(
        "GET /a%20b?x=1&x=2 HTTP/1.1\r\nHost: {}\r\nX-Foo: 1\r\naccept: */*\r\nx-foo: 2\r\nX-Empty: \r\nX-Viet: xin chào\r\n\r\n",
        server.addr
    );
    assert_eq!(server.requests()[0].text(), expected);
    let sent = &exchange.last().request;
    assert_eq!(sent.header_bytes, expected.len() as u64);
    assert_eq!(sent.headers.iter().next().unwrap().name, "Host");
}

#[tokio::test]
async fn host_written_by_the_user_stays_where_it_is() {
    let server = always(OK).await;
    let mut request = get(&server.url("/"));
    request.headers.push("X-A", "1");
    request.headers.push("hOST", "other.test");
    send(&client(), request).await;
    assert_eq!(
        server.requests()[0].text(),
        "GET / HTTP/1.1\r\nX-A: 1\r\nhOST: other.test\r\n\r\n"
    );
}

#[tokio::test]
async fn length_is_added_only_where_postman_adds_it() {
    let server = always(OK).await;
    let client = client();
    for (method, expected) in [
        ("GET", None),
        ("HEAD", None),
        ("DELETE", None),
        ("OPTIONS", None),
        ("POST", Some("0")),
        ("PUT", Some("0")),
        ("PATCH", Some("0")),
        ("PURGE", Some("0")),
    ] {
        // HEAD takes no body, so the server above would desync the connection; a new one each time.
        let mut request = request(method, &server.url("/"));
        request.headers.push("Connection", "close");
        send(&client, request).await;
        let got = server.requests().last().unwrap().header("content-length");
        assert_eq!(got.as_deref(), expected, "{method}");
    }
    let mut request = post(&server.url("/"), "xin chào");
    request.method = "GET".into();
    let exchange = send(&client, request).await;
    let last = server.requests().pop().unwrap();
    assert_eq!(last.header("content-length").unwrap(), "9");
    assert_eq!(last.body, "xin chào".as_bytes());
    assert_eq!(exchange.last().request.body_bytes, 9);
}

#[tokio::test]
async fn chunked_body_is_framed_and_has_no_length() {
    let server = always(OK).await;
    let options = SendOptions {
        chunked: true,
        ..options()
    };
    send_with(&client(), post(&server.url("/"), "hello"), &options)
        .await
        .unwrap();
    let got = &server.requests()[0];
    assert_eq!(got.header("transfer-encoding").unwrap(), "chunked");
    assert_eq!(got.header("content-length"), None);
    assert_eq!(got.body, b"5\r\nhello\r\n0\r\n\r\n");
}

#[tokio::test]
async fn framing_headers_from_the_user_are_not_duplicated() {
    let server = always(OK).await;
    let client = client();
    let mut request = post(&server.url("/"), "hello");
    request.headers.push("transfer-encoding", "chunked");
    send(&client, request).await;
    let mut request = post(&server.url("/"), "hello");
    request.headers.push("content-length", "5");
    send(&client, request).await;

    let got = server.requests();
    assert_eq!(got[0].header("content-length"), None);
    assert_eq!(got[0].body, b"5\r\nhello\r\n0\r\n\r\n");
    let lengths = got[1]
        .text()
        .to_lowercase()
        .matches("content-length")
        .count();
    assert_eq!(lengths, 1);
    assert_eq!(got[1].body, b"hello");
}

#[tokio::test]
async fn line_breaks_never_reach_the_wire() {
    let server = always(OK).await;
    let client = client();
    let bad = |edit: &dyn Fn(&mut s1post_core::Request)| {
        let mut request = get(&server.url("/"));
        edit(&mut request);
        request
    };
    let cases = [
        bad(&|r| r.method = "GET / HTTP/1.1\r\nX: 1\r\n\r\n".into()),
        bad(&|r| r.method = "GE T".into()),
        bad(&|r| r.method = String::new()),
        bad(&|r| r.headers.push("X-A\r\nB", "1")),
        bad(&|r| r.headers.push("X A", "1")),
        bad(&|r| r.headers.push("", "1")),
        bad(&|r| r.headers.push("X-Token", "s3cret\r\nEvil: 1")),
        bad(&|r| r.headers.push("X-Token", "s3cret\nEvil: 1")),
        bad(&|r| r.headers.push("X-Token", "s3cret\0")),
        bad(&|r| r.url.path = "/ HTTP/1.1\r\nEvil: 1".into()),
        bad(&|r| r.url.query = Some("a\nb".into())),
        bad(&|r| r.url.host = String::new()),
        bad(&|r| r.url.host = "a\r\nb".into()),
        bad(&|r| r.headers.push("X-Token", "s3cret\u{1}")),
        bad(&|r| r.headers.push("X-Token", "s3cret\u{7f}")),
        bad(&|r| r.url.scheme = "ftp".into()),
        bad(&|r| r.url.scheme = "ws".into()),
    ];
    for request in cases {
        let shown = format!("{request:?}");
        let error = fail(&client, request, &options()).await;
        assert!(
            matches!(error, HttpError::InvalidRequest(_)),
            "{shown}: {error:?}"
        );
        assert!(!format!("{error} {error:?}").contains("s3cret"));
    }
    assert_eq!(server.accepted(), 0);
}

#[derive(Default)]
struct Jar {
    stored: Mutex<Vec<(String, Vec<String>)>>,
}

impl CookieStore for Jar {
    fn header_for(&self, url: &WireUrl) -> Option<String> {
        (url.path != "/none").then(|| format!("at={}", url.path))
    }

    /// Refuses every cookie named `b`.
    fn store(&self, url: &WireUrl, set_cookie: &[String]) -> Vec<RefusedCookie> {
        let entry = (url.path.clone(), set_cookie.to_vec());
        self.stored.lock().unwrap().push(entry);
        let refused = set_cookie.iter().filter(|text| text.starts_with("b="));
        let refuse = |_| RefusedCookie {
            name: "b".into(),
            reason: "why".into(),
        };
        refused.map(refuse).collect()
    }
}

#[tokio::test]
async fn cookies_from_the_store_follow_the_ones_the_user_wrote() {
    let server = always(
        "HTTP/1.1 200 OK\r\nSet-Cookie: a=1; Path=/\r\nset-cookie: b=2\r\nContent-Length: 0\r\n\r\n",
    )
    .await;
    let jar = Arc::new(Jar::default());
    let client = Client::new(ClientConfig {
        cookies: Some(jar.clone()),
        ..ClientConfig::default()
    })
    .unwrap();
    let off = SendOptions {
        use_cookies: false,
        ..options()
    };
    let first = send(&client, get(&server.url("/one"))).await;
    let refused = first.last().refused_cookies.iter();
    assert_eq!(refused.map(|c| c.name.as_str()).collect::<Vec<_>>(), ["b"]);
    send(&client, get(&server.url("/none"))).await;
    let mut own = get(&server.url("/own"));
    own.headers.push("cookie", "mine=1");
    send(&client, own).await;
    send_with(&client, get(&server.url("/off")), &off)
        .await
        .unwrap();

    let sent: Vec<_> = server
        .requests()
        .iter()
        .map(|r| r.header("cookie"))
        .collect();
    let expected = [Some("at=/one"), None, Some("mine=1; at=/own"), None];
    assert_eq!(
        sent.iter().map(|c| c.as_deref()).collect::<Vec<_>>(),
        expected
    );
    let stored = jar.stored.lock().unwrap();
    assert_eq!(stored.len(), 3, "nothing is stored with cookies off");
    assert_eq!(
        stored[0],
        ("/one".into(), vec!["a=1; Path=/".into(), "b=2".into()])
    );
}

#[tokio::test]
async fn files_are_sent_between_bytes() {
    let server = always(OK).await;
    let path = temp_path("upload");
    let content: Vec<u8> = (0..300_000u32).map(|i| i as u8).collect();
    std::fs::write(&path, &content).unwrap();
    let mut request = post(&server.url("/"), "<");
    request.body.push_file(&path).unwrap();
    request.body.push_bytes(">");
    send(&client(), request).await;
    std::fs::remove_file(path).unwrap();

    let got = server.requests().pop().unwrap();
    assert_eq!(got.header("content-length").unwrap(), "300002");
    assert_eq!(got.body[0], b'<');
    assert_eq!(got.body[1..300_001], content);
    assert_eq!(got.body[300_001], b'>');
}

#[tokio::test]
async fn file_that_changed_size_is_an_error() {
    let server = always(OK).await;
    for (name, now) in [("shorter", &b"12"[..]), ("longer", b"1234567")] {
        let path = temp_path(name);
        std::fs::write(&path, b"1234").unwrap();
        let mut request = request("POST", &server.url("/"));
        request.body.push_file(&path).unwrap();
        std::fs::write(&path, now).unwrap();
        let error = fail(&client(), request, &options()).await;
        assert!(
            matches!(&error, HttpError::File { path: p, .. } if *p == path),
            "{name}: {error:?}"
        );
        std::fs::remove_file(path).unwrap();
    }
    let mut request = request("POST", &server.url("/"));
    let path = temp_path("gone");
    std::fs::write(&path, b"1234").unwrap();
    request.body.push_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let error = fail(&client(), request, &options()).await;
    assert_eq!(error.code(), "ENOENT");
}

/// The file changes length after part of it was sent: the server must not get the promised number of bytes.
#[tokio::test]
async fn file_truncated_while_sending_is_an_error() {
    let path = temp_path("truncated");
    const LEN: usize = 64 << 20;
    std::fs::File::create(&path)
        .unwrap()
        .set_len(LEN as u64)
        .unwrap();
    let cut = path.clone();
    let server = server(move |mut conn| {
        let cut = cut.clone();
        async move {
            conn.head().await;
            conn.take(1).await;
            std::fs::OpenOptions::new()
                .write(true)
                .open(&cut)
                .unwrap()
                .set_len(10)
                .unwrap();
            conn.closed().await;
        }
    })
    .await;
    let mut request = request("POST", &server.url("/"));
    request.body.push_file(&path).unwrap();
    let error = fail(&client(), request, &options()).await;
    std::fs::remove_file(path).unwrap();
    assert!(matches!(error, HttpError::File { .. }), "{error:?}");
}

#[tokio::test]
async fn expect_waits_for_the_go_ahead() {
    let server = server(|mut conn| async move {
        conn.head().await;
        // The body must not arrive before the 100.
        let early = tokio::time::timeout(Duration::from_millis(200), conn.more()).await;
        assert!(early.is_err());
        conn.send("HTTP/1.1 100 Continue\r\n\r\n").await;
        let body = conn.take(5).await.unwrap();
        conn.send(format!(
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n{}",
            String::from_utf8(body).unwrap()
        ))
        .await;
        conn.closed().await;
    })
    .await;
    let mut request = post(&server.url("/"), "hello");
    request.headers.push("Expect", "100-continue");
    let started = Instant::now();
    let exchange = send(&client(), request).await;
    assert_eq!(exchange.response().status, 200);
    assert_eq!(exchange.response().body, "hello");
    assert!(
        started.elapsed() < Duration::from_millis(900),
        "it must be sent as soon as the 100 arrives"
    );
}

#[tokio::test]
async fn expect_gives_up_waiting_after_a_second() {
    let server = server(|mut conn| async move {
        conn.head().await;
        conn.take(5).await;
        conn.send(OK).await;
    })
    .await;
    let mut request = post(&server.url("/"), "hello");
    request.headers.push("Expect", "100-continue");
    let started = Instant::now();
    send(&client(), request).await;
    let took = started.elapsed();
    assert!(
        took >= Duration::from_millis(950) && took < Duration::from_secs(3),
        "{took:?}"
    );
}

#[tokio::test]
async fn wrong_length_is_sent_as_written_but_costs_the_connection() {
    // The user writes a wrong value on purpose to test the server. The extra must not stick to the next request.
    let server = server(|mut conn| async move {
        while conn.request().await.is_some() {
            conn.send(OK).await;
        }
    })
    .await;
    let client = client();
    let unsized_body = SendOptions {
        hidden_headers: vec!["content-length".into()],
        ..options()
    };
    for (header, options) in [
        (Some(("Content-Length", "3")), &options()),
        (Some(("Content-Length", "5")), &options()),
        // Without a length, the server takes it that there is no body.
        (None, &unsized_body),
    ] {
        let mut request = post(&server.url("/"), "hello");
        if let Some((name, value)) = header {
            request.headers.push(name, value);
        }
        send_with(&client, request, options).await.unwrap();
    }
    send(&client, get(&server.url("/"))).await;
    let seen: Vec<_> = server
        .requests()
        .iter()
        .map(|r| (r.line(), r.body.clone()))
        .collect();
    let post = "POST / HTTP/1.1".to_owned();
    assert_eq!(
        seen,
        [
            (post.clone(), b"hel".to_vec()),
            (post.clone(), b"hello".to_vec()),
            (post, vec![]),
            ("GET / HTTP/1.1".to_owned(), vec![]),
        ]
    );
    assert_eq!(server.accepted(), 3);
}

#[tokio::test]
async fn automatic_headers_can_be_turned_off() {
    let server = always(OK).await;
    let options = SendOptions {
        hidden_headers: vec!["host".into(), "content-length".into()],
        ..options()
    };
    let client = client();
    let sent = async |request| {
        send_with(&client, request, &options).await.unwrap();
        server.requests().pop().unwrap().text()
    };
    let bare = request("POST", &server.url("/"));
    assert_eq!(sent(bare.clone()).await, "POST / HTTP/1.1\r\n\r\n");
    let mut typed = bare;
    typed.headers.push("Host", "a.test");
    typed.headers.push("Content-Length", "0");
    assert_eq!(
        sent(typed).await,
        "POST / HTTP/1.1\r\nHost: a.test\r\nContent-Length: 0\r\n\r\n"
    );
}

#[tokio::test]
async fn blank_host_means_the_host_of_the_url() {
    let server = always(OK).await;
    let mut request = get(&server.url("/"));
    request.headers.push("X-A", "1");
    request.headers.push("host", " ");
    send(&client(), request).await;
    assert_eq!(
        server.requests()[0].text(),
        format!("GET / HTTP/1.1\r\nX-A: 1\r\nhost: {}\r\n\r\n", server.addr)
    );
}

#[tokio::test]
async fn other_transfer_encodings_still_come_with_a_length() {
    let server = always(OK).await;
    let mut request = post(&server.url("/"), "hello");
    request.headers.push("Transfer-Encoding", "identity");
    send(&client(), request).await;
    let got = &server.requests()[0];
    assert_eq!(got.header("content-length").unwrap(), "5");
    assert_eq!(got.body, b"hello");
}

#[tokio::test]
async fn refused_expectation_keeps_the_body_home() {
    let (extra, mut after_head) = tokio::sync::mpsc::unbounded_channel();
    let server = server(move |mut conn| {
        let extra = extra.clone();
        async move {
            conn.head().await;
            conn.send("HTTP/1.1 417 Expectation Failed\r\nContent-Length: 2\r\n\r\n")
                .await;
            // Longer than the client waits for 100: even after that the body must not be sent.
            tokio::time::sleep(Duration::from_millis(1200)).await;
            conn.send("no").await;
            conn.closed().await;
            extra.send(conn.buf).unwrap();
        }
    })
    .await;
    let mut request = post(&server.url("/"), "hello");
    request.headers.push("Expect", "100-continue");
    let client = client();
    assert_eq!(send(&client, request).await.response().status, 417);
    // The connection still owes a body, so it must be closed rather than reused.
    let rest = tokio::time::timeout(Duration::from_secs(5), after_head.recv()).await;
    assert_eq!(rest.expect("the connection was not closed").unwrap(), b"");
    send(&client, get(&server.url("/"))).await;
    assert_eq!(server.accepted(), 2);
}

#[tokio::test]
async fn early_answer_is_read_while_the_body_is_still_going_out() {
    let server = server(|mut conn| async move {
        conn.head().await;
        conn.send("HTTP/1.1 413 Too Large\r\nContent-Length: 3\r\n\r\nbig")
            .await;
        // Stop reading the body; keep the connection open so the sender is stuck.
        std::future::pending::<()>().await;
    })
    .await;
    let mut request = request("POST", &server.url("/"));
    request.body = Body::from(vec![7; 64 << 20]);
    let exchange = send(&client(), request).await;
    assert_eq!(exchange.response().status, 413);
    assert_eq!(exchange.response().body, "big");
}

#[tokio::test]
async fn early_answer_followed_by_a_close_is_still_read() {
    let server = server(|mut conn| async move {
        conn.head().await;
        conn.send("HTTP/1.1 413 Too Large\r\nConnection: close\r\nContent-Length: 3\r\n\r\nbig")
            .await;
    })
    .await;
    let client = client();
    for _ in 0..20 {
        let request = post(&server.url("/"), vec![7; 8 << 20]);
        assert_eq!(send(&client, request).await.response().status, 413);
    }
}

/// The server receives and answers at once: the sender has to read while writing, or both deadlock.
#[tokio::test]
async fn full_duplex_echo_does_not_deadlock() {
    const LEN: usize = 32 << 20;
    let server = server(|mut conn| async move {
        conn.head().await;
        conn.send(format!("HTTP/1.1 200 OK\r\nContent-Length: {LEN}\r\n\r\n"))
            .await;
        let mut left = LEN;
        while left > 0 {
            if conn.buf.is_empty() && !conn.more().await {
                return;
            }
            let data = std::mem::take(&mut conn.buf);
            left -= data.len();
            conn.send(data).await;
        }
        conn.closed().await;
    })
    .await;
    let body: Vec<u8> = (0..LEN).map(|i| (i / 7) as u8).collect();
    let exchange = send(&client(), post(&server.url("/"), body.clone())).await;
    assert!(exchange.response().body == body);
}
