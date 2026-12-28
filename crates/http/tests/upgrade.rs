//! Asking to switch protocols and getting the connection back after the 101 answer.

mod common;

use common::{pki::*, proxies::tunnel_proxy, *};
use openssl::ssl::{AlpnError, SslVerifyMode, select_next_proto};
use s1post_http::{
    CertSource, Client, ClientCert, ClientConfig, ProxyConfig, ProxyKind, ProxyRule, SendOptions,
    Upgrade, VersionChoice,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SWITCH: &str =
    "HTTP/1.1 101 Switching Protocols\r\nUpgrade: thu\r\nConnection: Upgrade\r\n\r\n";

fn headers() -> Vec<(String, String)> {
    [
        ("Connection", "Upgrade"),
        ("Upgrade", "thu"),
        ("X-Key", "mới"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .into()
}

fn asking(upgrade: &Upgrade) -> SendOptions {
    SendOptions {
        upgrade: Some(upgrade.clone()),
        ..options()
    }
}

/// Switches protocols, then echoes the bytes received, after a greeting sent right with the answer.
async fn switches(mut conn: Conn) {
    if conn.head().await.is_none() {
        return;
    }
    conn.send(format!("{SWITCH}chào")).await;
    while conn.more().await {
        let echo = std::mem::take(&mut conn.buf);
        conn.send(echo).await;
    }
}

/// Reads the greeting that arrived with the answer, then sends a piece and reads it back.
async fn talk(upgrade: &Upgrade) {
    let mut io = upgrade
        .take()
        .expect("there must be a connection after 101");
    let mut hello = vec![0; "chào".len()];
    io.read_exact(&mut hello).await.unwrap();
    assert_eq!(hello, "chào".as_bytes());
    io.write_all(b"ping").await.unwrap();
    let mut echo = [0; 4];
    io.read_exact(&mut echo).await.unwrap();
    assert_eq!(&echo, b"ping");
    assert!(upgrade.take().is_none());
}

#[tokio::test]
async fn the_connection_is_handed_over_with_what_came_behind_the_answer() {
    let server = server(switches).await;
    let upgrade = Upgrade::new(headers(), None, vec![]);
    let address = format!("ws://{}/gia?a=1", server.addr);
    let mut request = post(&address, "body");
    request.headers.push("connection", "close");
    request.headers.push("x-key", "cũ");
    request.headers.push("X-Mine", "giữ");
    let answer = send_with(&client(), request, &asking(&upgrade))
        .await
        .unwrap();
    assert_eq!(answer.response().status, 101);
    let sent = &server.requests()[0];
    assert_eq!(sent.line(), "GET /gia?a=1 HTTP/1.1");
    let lower = sent.text().to_lowercase();
    assert!(!lower.contains("content-length"), "{lower}");
    assert!(!lower.contains("close") && !lower.contains("cũ"), "{lower}");
    assert_eq!(sent.header("X-Key").as_deref(), Some("mới"));
    assert_eq!(sent.header("X-Mine").as_deref(), Some("giữ"));
    assert_eq!(upgrade.asked().unwrap().to_string(), address);
    talk(&upgrade).await;
}

#[tokio::test]
async fn the_path_can_be_replaced_and_parameters_added() {
    let server = server(switches).await;
    let query = vec![("EIO".into(), "4".into()), ("tên".into(), "a b&c".into())];
    let upgrade = Upgrade::new(headers(), Some("/socket.io/".into()), query);
    let address = format!("ws://{}/chat?a=1", server.addr);
    send_with(&client(), get(&address), &asking(&upgrade))
        .await
        .unwrap();
    let line = server.requests()[0].line();
    assert_eq!(line, "GET /socket.io/?a=1&EIO=4&t%C3%AAn=a+b%26c HTTP/1.1");
    assert_eq!(upgrade.asked().unwrap().to_string(), address);
}

#[tokio::test]
async fn a_refusal_keeps_its_headers_and_body_and_gives_no_connection() {
    let server =
        once("HTTP/1.1 403 Forbidden\r\nX-Why: thu\r\nContent-Length: 5\r\n\r\nkhong").await;
    let upgrade = Upgrade::new(headers(), None, vec![]);
    let request = get(&format!("ws://{}/", server.addr));
    let answer = send_with(&client(), request, &asking(&upgrade))
        .await
        .unwrap();
    assert_eq!(answer.response().status, 403);
    assert_eq!(answer.response().headers.get("x-why"), Some("thu"));
    assert_eq!(answer.response().body, "khong");
    assert!(upgrade.take().is_none());
}

#[tokio::test]
async fn a_redirect_to_another_ws_address_is_followed() {
    let second = server(switches).await;
    let first = always(format!(
        "HTTP/1.1 302 Found\r\nLocation: ws://{}/moi\r\nContent-Length: 0\r\n\r\n",
        second.addr
    ))
    .await;
    let upgrade = Upgrade::new(headers(), None, vec![]);
    let request = get(&format!("ws://{}/cu", first.addr));
    let answer = send_with(&client(), request, &asking(&upgrade))
        .await
        .unwrap();
    assert_eq!(answer.hops().count(), 2);
    assert_eq!(
        second.requests()[0].header("Upgrade").as_deref(),
        Some("thu")
    );
    talk(&upgrade).await;
}

#[tokio::test]
async fn an_http_proxy_is_always_asked_for_a_tunnel() {
    let server = server(switches).await;
    let proxy = tunnel_proxy(server.addr, None).await;
    let rule = ProxyRule {
        matches: vec![],
        bypass: vec![],
        kind: ProxyKind::Http,
        host: proxy.addr.ip().to_string(),
        port: proxy.addr.port(),
        username: None,
        password: None,
        tunnel: false,
    };
    let config = ClientConfig {
        proxy: ProxyConfig {
            rules: vec![rule],
            ..ProxyConfig::default()
        },
        ..ClientConfig::default()
    };
    let upgrade = Upgrade::new(headers(), None, vec![]);
    let request = get("ws://server.test/");
    send_with(&Client::new(config).unwrap(), request, &asking(&upgrade))
        .await
        .unwrap();
    assert!(
        proxy.requests()[0]
            .line()
            .starts_with("CONNECT server.test:80 ")
    );
    talk(&upgrade).await;
}

#[tokio::test]
async fn tls_with_own_authority_and_client_certificate_stays_on_http1() {
    let root = authority("s1post Root");
    let identity = issue(Spec::default(), Some(&root));
    let client_side = issue(
        Spec {
            name: "client",
            ..Spec::default()
        },
        Some(&root),
    );
    let mut demanding = acceptor(&identity, &[]);
    demanding.set_verify(SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT);
    demanding
        .cert_store_mut()
        .add_cert(root.cert.clone())
        .unwrap();
    // The server prefers h2: a client offering h2 could no longer switch protocols.
    demanding.set_alpn_select_callback(|_, offered| {
        select_next_proto(b"\x02h2\x08http/1.1", offered).ok_or(AlpnError::NOACK)
    });
    let server = tls_server(demanding, switches).await;

    let trust = file("root.pem", pem(&[&root.cert]));
    let chain = file("client.pem", pem(&[&client_side.cert]));
    let key = file(
        "client.key",
        client_side.key.private_key_to_pem_pkcs8().unwrap(),
    );
    let client = Client::new(ClientConfig {
        extra_ca: vec![trust.0.clone()],
        client_certs: vec![ClientCert {
            matches: vec![],
            source: CertSource::Pem {
                cert: chain.0.clone(),
                key: Some(key.0.clone()),
            },
            passphrase: None,
        }],
        ..ClientConfig::default()
    })
    .unwrap();
    let upgrade = Upgrade::new(headers(), None, vec![]);
    let options = SendOptions {
        version: VersionChoice::Http2,
        ..asking(&upgrade)
    };
    let request = get(&format!("wss://localhost:{}/", server.addr.port()));
    let answer = send_with(&client, request, &options).await.unwrap();
    let tls = answer
        .last()
        .connection
        .as_ref()
        .unwrap()
        .tls
        .clone()
        .unwrap();
    assert_eq!(tls.alpn.as_deref(), Some("http/1.1"));
    talk(&upgrade).await;
}

#[test]
fn headers_that_may_carry_secrets_are_not_printed() {
    let upgrade = Upgrade::new(
        vec![("Authorization".into(), "bí mật".into())],
        None,
        vec![],
    );
    let shown = format!("{upgrade:?}");
    assert!(!shown.contains("bí mật"), "{shown}");
}
