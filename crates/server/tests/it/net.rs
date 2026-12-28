//! HTTPS, the user's own certificate, and plain HTTP behind a proxy.

use std::{net::SocketAddr, time::Duration};

use s1post_server::{
    Surroundings,
    command::{self, Options},
    config::{Config, TlsMode},
    log::Log,
    testing::{Client, TestServer},
    tls,
};
use serde_json::json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Instant, timeout},
};

/// Sends one plain HTTP request and returns the whole answer. Empty means closed at once.
async fn plain(address: SocketAddr, request: String) -> String {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let mut answer = vec![];
    if stream.write_all(request.as_bytes()).await.is_ok() {
        let _ = timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
    }
    String::from_utf8_lossy(&answer).into_owned()
}

/// A server behind a proxy with a list of trusted proxies; returns the caller's address as the
/// server records it.
async fn seen_address(trusted: &[&str], forwarded: &str) -> Option<String> {
    let dir = tempfile::tempdir().unwrap();
    let password = format!("a long enough passphrase {}", std::process::id());
    let proxies: Vec<_> = trusted.iter().map(|ip| ip.parse().unwrap()).collect();
    let listen = SocketAddr::from(([127, 0, 0, 1], 0));
    let options = Options {
        data: dir.path().to_owned(),
        login: "an".into(),
        password: password.clone(),
        listen: Some(listen),
        tls: Some(TlsMode::Proxy),
        trusted_proxies: proxies,
        ..Options::default()
    };
    command::setup(options).await.unwrap();
    let config = Config {
        listen,
        ..Config::load(dir.path()).unwrap()
    };
    let around = Surroundings {
        log: Log::memory().0,
        ..Surroundings::default()
    };
    let running = s1post_server::start(dir.path(), config, around)
        .await
        .unwrap();
    let body = json!({ "login": "an", "password": password }).to_string();
    let request = format!(
        "POST /api/v1/login HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\
         X-Forwarded-For: {forwarded}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let answer = plain(running.address(), request).await;
    let found = if answer.is_empty() {
        None
    } else {
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        let ip = running
            .app
            .store
            .readers
            .read(|db| {
                Ok(
                    db.query_row("SELECT ip FROM audit WHERE act = 'login'", [], |r| {
                        r.get::<_, String>(0)
                    })?,
                )
            })
            .await
            .unwrap();
        Some(ip)
    };
    running.stop().await;
    found
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forwarded_address_is_believed_only_from_a_declared_proxy() {
    let forwarded = "203.0.113.9, 198.51.100.7, 127.0.0.1";
    let behind = seen_address(&["127.0.0.1"], forwarded).await;
    assert_eq!(behind.as_deref(), Some("198.51.100.7"));
    // Loopback only and no proxy declared: anyone can write that header, so it is ignored.
    let direct = seen_address(&[], forwarded).await;
    assert_eq!(direct.as_deref(), Some("127.0.0.1"));
    // A peer that is not a declared proxy is closed at once, without an answer.
    assert_eq!(seen_address(&["10.9.9.9"], forwarded).await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_half_done_handshake_blocks_nobody_and_is_cut() {
    let server = TestServer::start().await;
    let started = Instant::now();
    let mut silent = TcpStream::connect(server.address).await.unwrap();
    let mut half = server.owner.client.connect().await.unwrap();
    half.write_all(b"GET /healthz HTTP/1.1\r\n").await.unwrap();
    assert_eq!(server.owner.get("/me").await.0, 200);
    assert!(started.elapsed() < Duration::from_secs(5));
    let mut rest = vec![];
    for read in [
        timeout(Duration::from_secs(20), silent.read_to_end(&mut rest)).await,
        timeout(Duration::from_secs(20), half.read_to_end(&mut rest)).await,
    ] {
        assert!(
            read.is_ok(),
            "a half-open connection must not be held forever"
        );
    }
    assert!(started.elapsed() >= Duration::from_secs(9));
}

#[tokio::test(flavor = "multi_thread")]
async fn plain_http_gets_no_answer_from_the_secure_port() {
    let server = TestServer::start().await;
    let request = "GET /healthz HTTP/1.1\r\nHost: x\r\n\r\n".to_owned();
    assert!(!plain(server.address, request).await.contains("HTTP/1.1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_certificate_of_the_owners_own_is_used() {
    let elsewhere = tempfile::tempdir().unwrap();
    tls::ensure_own(elsewhere.path()).unwrap();
    let (certificate, key) = tls::own_files(elsewhere.path());
    let pin = tls::fingerprint(&certificate).unwrap();
    let server = TestServer::start_with(
        |config| {
            config.tls = TlsMode::Files;
            config.certificate = Some(certificate);
            config.key = Some(key);
        },
        false,
    )
    .await;
    assert_eq!(server.pin, pin);
    assert_eq!(server.owner.get("/me").await.0, 200);
    let stranger = Client::new(server.address, "sha256:other");
    assert!(stranger.send("GET", "/healthz", &[], vec![]).await.is_err());
    assert!(!server.data().join("tls").exists());
}
