//! Servers and proxies broken in every possible way: cutting off, going silent, trickling.

mod common;

use std::time::{Duration, Instant};

use common::*;
use s1post_core::Request;
use s1post_http::{
    Client, ClientConfig, HttpError, ProxyConfig, ProxyKind, ProxyRule, SendOptions, VersionChoice,
};

fn through(kind: ProxyKind, proxy: &Server, tunnel: bool) -> Client {
    let rule = ProxyRule {
        matches: vec![],
        bypass: vec![],
        kind,
        host: proxy.addr.ip().to_string(),
        port: proxy.addr.port(),
        username: None,
        password: None,
        tunnel,
    };
    Client::new(ClientConfig {
        proxy: ProxyConfig {
            rules: vec![rule],
            ..ProxyConfig::default()
        },
        ..ClientConfig::default()
    })
    .unwrap()
}

/// Connection n gets exactly the first n bytes of the script and is then closed.
async fn cut_later_each_time(script: Vec<u8>) -> Server {
    server(move |mut conn| {
        let part = script[..conn.index.min(script.len())].to_vec();
        async move {
            conn.more().await;
            conn.send(part).await;
        }
    })
    .await
}

#[tokio::test]
async fn answer_cut_at_any_byte_is_closed_never_half_a_success() {
    for reply in [
        "HTTP/1.1 200 OK\r\nX: 1\r\nContent-Length: 5\r\n\r\nhello",
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nhel\r\n2;x=1\r\nlo\r\n0\r\nT: 1\r\n\r\n",
        "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n",
    ] {
        let server = cut_later_each_time(reply.into()).await;
        let client = client();
        for cut in 0..reply.len() {
            let error = fail(&client, get(&server.url("/")), &options()).await;
            assert!(matches!(error, HttpError::Closed), "{cut}: {error:?}");
        }
        send(&client, get(&server.url("/"))).await;
        assert_eq!(server.accepted(), reply.len() + 1);
    }
}

#[tokio::test]
async fn proxy_cut_at_any_byte_is_blamed_on_the_proxy() {
    let socks5 = [&[5, 0][..], &[5, 0, 0, 1, 1, 2, 3, 4, 0, 80]].concat();
    for (kind, script) in [
        (
            ProxyKind::Http,
            b"HTTP/1.1 200 Connection established\r\nA: b\r\n\r\n".to_vec(),
        ),
        (ProxyKind::Socks5h, socks5),
        (ProxyKind::Socks4a, vec![0, 90, 0, 0, 0, 0, 0, 0]),
    ] {
        let len = script.len();
        let proxy = cut_later_each_time(script).await;
        let client = through(kind, &proxy, true);
        for cut in 0..=len {
            let error = fail(&client, get("http://a.test/"), &options()).await;
            // Once the whole answer arrived, the tunnel is open and errors are the server's from then on.
            let of_proxy = matches!(error, HttpError::Proxy { .. });
            let of_server = matches!(error, HttpError::Closed);
            let expected = if cut < len { of_proxy } else { of_server };
            assert!(expected, "{kind:?} {cut}: {error:?}");
        }
    }
}

#[tokio::test]
async fn time_limit_holds_in_every_phase() {
    const LIMIT: Duration = Duration::from_millis(300);
    let mute = server(|mut conn| async move { conn.closed().await }).await;
    // Reads nothing, so a large body gets stuck halfway.
    let deaf = server(|conn| async move {
        std::future::pending::<()>().await;
        drop(conn);
    })
    .await;
    let mut expecting = post(&mute.url("/"), "x");
    expecting.headers.push("Expect", "100-continue");
    let far = "http://a.test/";
    let auto = VersionChoice::Auto;
    let cases: Vec<(&str, Client, Request, VersionChoice)> = vec![
        ("header", client(), get(&mute.url("/")), auto),
        ("tls", client(), get(&mute.https("localhost", "/")), auto),
        (
            "h2",
            client(),
            get(&mute.url("/")),
            VersionChoice::Http2Direct,
        ),
        (
            "connect",
            through(ProxyKind::Http, &mute, true),
            get(far),
            auto,
        ),
        (
            "forward",
            through(ProxyKind::Http, &mute, false),
            get(far),
            auto,
        ),
        (
            "socks",
            through(ProxyKind::Socks5h, &mute, false),
            get(far),
            auto,
        ),
        (
            "upload",
            client(),
            post(&deaf.url("/"), vec![1; 50_000_000]),
            auto,
        ),
        ("expect", client(), expecting, auto),
    ];
    for (phase, client, request, version) in cases {
        let options = SendOptions {
            timeout: Some(LIMIT),
            version,
            ..options()
        };
        let started = Instant::now();
        let error = send_with(&client, request, &options).await.unwrap_err();
        let took = started.elapsed();
        assert!(
            matches!(error.error, HttpError::Timeout { .. }),
            "{phase}: {error:?}"
        );
        assert_eq!(error.hops.len(), 1, "{phase}");
        assert!(
            took >= LIMIT && took < LIMIT + Duration::from_millis(200),
            "{phase}: {took:?}"
        );
    }
}

#[tokio::test]
async fn huge_headers_arrive_whole() {
    let cookies: String = (0..100)
        .map(|n| format!("Set-Cookie: c{n}={}\r\n", "v".repeat(10_000)))
        .collect();
    let server = always(format!(
        "HTTP/1.1 200 OK\r\n{cookies}Content-Length: 2\r\n\r\nok"
    ))
    .await;
    let exchange = send(&client(), get(&server.url("/"))).await;
    let response = exchange.response();
    assert_eq!(response.headers.get_all("set-cookie").count(), 100);
    assert!(response.header_bytes > 1_000_000);
    assert_eq!(response.body, "ok");
}

/// Rescanning from the start on every new byte would take quadratic time on a long header.
#[tokio::test]
async fn header_that_trickles_in_byte_by_byte_costs_little() {
    let reply = format!(
        "HTTP/1.1 200 OK\r\n{}Content-Length: 2\r\n\r\nok",
        "X-N: 0123456789\r\n".repeat(4000)
    );
    let server = server(move |mut conn| {
        let reply = reply.clone();
        async move {
            conn.request().await;
            for byte in reply.as_bytes() {
                conn.send([*byte]).await;
            }
            conn.closed().await;
        }
    })
    .await;
    let started = Instant::now();
    let exchange = send(&client(), get(&server.url("/"))).await;
    assert_eq!(exchange.response().headers.len(), 4001);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}
