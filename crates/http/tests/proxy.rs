//! Going through HTTP and SOCKS proxies.

mod common;

use common::{pki::*, proxies::*, *};
use s1post_http::{
    Client, ClientConfig, HttpError, ProxyConfig, ProxyKind, ProxyRule, ResolveOverride,
};

const LOGIN: &str = "Basic bWU6czNjcmV0"; // me:s3cret

fn rule(kind: ProxyKind, proxy: &Server) -> ProxyRule {
    ProxyRule {
        matches: vec![],
        bypass: vec![],
        kind,
        host: proxy.addr.ip().to_string(),
        port: proxy.addr.port(),
        username: None,
        password: None,
        tunnel: false,
    }
}

fn with_login(rule: ProxyRule, password: &str) -> ProxyRule {
    ProxyRule {
        username: Some("me".into()),
        password: Some(password.into()),
        ..rule
    }
}

fn config(rule: ProxyRule) -> ClientConfig {
    ClientConfig {
        proxy: ProxyConfig {
            rules: vec![rule],
            ..ProxyConfig::default()
        },
        ..ClientConfig::default()
    }
}

fn through(rule: ProxyRule) -> Client {
    Client::new(config(rule)).unwrap()
}

#[tokio::test]
async fn plain_requests_are_handed_to_the_proxy() {
    let proxy = always(OK).await;
    let client = through(with_login(rule(ProxyKind::Http, &proxy), "s3cret"));
    let exchange = send(&client, get("http://a.test/x?y=1#z")).await;
    send(&client, get("http://b.test:8080/")).await;
    let seen = proxy.requests();
    assert_eq!(
        seen[0].text(),
        format!(
            "GET http://a.test/x?y=1 HTTP/1.1\r\nHost: a.test\r\nProxy-Authorization: {LOGIN}\r\n\r\n"
        )
    );
    assert_eq!(seen[1].line(), "GET http://b.test:8080/ HTTP/1.1");
    assert_eq!(
        proxy.accepted(),
        1,
        "one proxy connection serves every server"
    );

    let connection = exchange.last().connection.as_ref().unwrap();
    assert_eq!(connection.proxy, Some(format!("http://{}", proxy.addr)));
    let shown = &exchange.last().request.headers;
    assert_eq!(shown.get("Proxy-Authorization"), Some("Basic ***"));

    let mut request = get("http://a.test/");
    request.headers.push("proxy-authorization", "Mine");
    send(&client, request).await;
    let sent = proxy.requests()[2].text();
    assert!(
        sent.contains("proxy-authorization: Mine") && !sent.contains(LOGIN),
        "{sent}"
    );
}

#[tokio::test]
async fn tunnel_hides_the_request_from_the_proxy() {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    let secure = tls_server(acceptor(&identity, &[]), replies).await;
    let plain = always(OK).await;
    for (server, url, connect) in [
        (&secure, "https://server.test/a", "server.test:443"),
        (&plain, "http://server.test/a", "server.test:80"),
        (&plain, "http://[::1]:81/a", "[::1]:81"),
    ] {
        let proxy = tunnel_proxy(server.addr, Some(LOGIN)).await;
        let client = Client::new(ClientConfig {
            extra_ca: vec![ca.0.clone()],
            ..config(ProxyRule {
                tunnel: url.starts_with("http:"),
                ..with_login(rule(ProxyKind::Http, &proxy), "s3cret")
            })
        })
        .unwrap();
        for _ in 0..2 {
            let exchange = send(&client, get(url)).await;
            assert_eq!(exchange.response().body, "ok");
            assert!(
                !exchange
                    .last()
                    .request
                    .headers
                    .contains("Proxy-Authorization")
            );
        }
        assert_eq!(proxy.requests().len(), 1, "the tunnel is reused");
        assert_eq!(
            proxy.requests()[0].text(),
            format!(
                "CONNECT {connect} HTTP/1.1\r\nHost: {connect}\r\nProxy-Authorization: {LOGIN}\r\n\r\n"
            )
        );
        let inside = server.requests().pop().unwrap();
        assert_eq!(inside.line(), "GET /a HTTP/1.1");
        assert!(!inside.text().contains("Proxy"));
    }
}

/// The user types this header for the proxy. The target server must not see the proxy password.
#[tokio::test]
async fn a_typed_proxy_login_goes_to_the_proxy_only() {
    let server = always(OK).await;
    let proxy = tunnel_proxy(server.addr, Some(LOGIN)).await;
    for rule in [
        rule(ProxyKind::Http, &proxy),
        with_login(rule(ProxyKind::Http, &proxy), "wr0ng"),
    ] {
        let client = through(ProxyRule {
            tunnel: true,
            ..rule
        });
        let mut request = get("http://a.test/");
        request.headers.push("proxy-authorization", LOGIN);
        let exchange = send(&client, request).await;
        assert_eq!(exchange.response().status, 200);
        let shown = &exchange.last().request.headers;
        assert!(!shown.contains("Proxy-Authorization"));
        let inside = server.requests().pop().unwrap().text();
        assert!(!inside.to_lowercase().contains("proxy"), "{inside}");
        // A request without the typed header must not share the tunnel that already logged in.
        assert!(
            send_with(&client, get("http://a.test/"), &options())
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn login_kinds_we_cannot_do_are_named() {
    for (asked, reason) in [
        (
            "NTLM\r\nProxy-Authenticate: Negotiate",
            "asks for NTLM, Negotiate",
        ),
        ("Digest realm=\"a\", nonce=\"b\"", "asks for Digest"),
        (
            "NTLM\r\nProxy-Authenticate: Basic realm=\"a\"",
            "rejected the username and password",
        ),
    ] {
        let proxy = always(format!(
            "HTTP/1.1 407 No\r\nProxy-Authenticate: {asked}\r\nContent-Length: 0\r\n\r\n"
        ))
        .await;
        let client = through(with_login(rule(ProxyKind::Http, &proxy), "s3cret"));
        let error = fail(&client, get("https://a.test/"), &options()).await;
        assert!(error.to_string().contains(reason), "{error}");
    }
}

#[tokio::test]
async fn an_unknown_proxy_name_is_not_blamed_on_the_server() {
    let nowhere = always(OK).await;
    let lost = ProxyRule {
        host: "khong-co.invalid".into(),
        ..rule(ProxyKind::Http, &nowhere)
    };
    let error = fail(&through(lost), get("http://a.test/"), &options()).await;
    assert_eq!(error.code(), "ENOTFOUND");
    assert!(
        error.to_string().contains("proxy khong-co.invalid"),
        "{error}"
    );
}

#[tokio::test]
async fn tunnels_are_not_shared_between_servers() {
    let server = always(OK).await;
    let proxy = tunnel_proxy(server.addr, None).await;
    let client = through(ProxyRule {
        tunnel: true,
        ..rule(ProxyKind::Http, &proxy)
    });
    for url in [
        "http://a.test/",
        "http://b.test/",
        "http://a.test:81/",
        "http://a.test/",
    ] {
        send(&client, get(url)).await;
    }
    assert_eq!(proxy.accepted(), 3);
}

#[tokio::test]
async fn proxy_that_wants_a_login_says_so() {
    let nowhere = always(OK).await;
    let proxy = tunnel_proxy(nowhere.addr, Some(LOGIN)).await;
    let bare = rule(ProxyKind::Http, &proxy);
    for (rule, reason) in [
        (bare.clone(), "it requires a username and password (407)"),
        (
            with_login(bare, "wr0ng"),
            "it rejected the username and password (407)",
        ),
    ] {
        assert!(!format!("{rule:?}").contains("wr0ng"));
        let error = send_with(&through(rule), get("https://a.test/"), &options())
            .await
            .unwrap_err();
        assert!(
            matches!(&error.error, HttpError::Proxy { proxy: p, reason: r }
            if *p == format!("http://{}", proxy.addr) && r == reason),
            "{error}"
        );
        assert!(!format!("{error} {error:?} {:?}", error.hops).contains("wr0ng"));
    }

    // Without a tunnel, a 407 is an ordinary response with the proxy's explanation page.
    let proxy =
        always("HTTP/1.1 407 Proxy Authentication Required\r\nContent-Length: 2\r\n\r\nno").await;
    let exchange = send(
        &through(rule(ProxyKind::Http, &proxy)),
        get("http://a.test/"),
    )
    .await;
    assert_eq!(
        (
            exchange.response().status,
            exchange.response().body.as_ref()
        ),
        (407, &b"no"[..])
    );
}

#[tokio::test]
async fn proxy_failures_are_not_blamed_on_the_server() {
    for (reply, reason) in [
        (
            "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n",
            "502 Bad Gateway",
        ),
        ("", "closed the connection"),
        ("SSH-2.0-OpenSSH\r\n\r\n", "HTTP"),
        ("HTTP/1.1 200 OK\r\n\r\nextra", "extra data"),
    ] {
        let proxy = once(reply).await;
        let error = fail(
            &through(rule(ProxyKind::Http, &proxy)),
            get("https://a.test/"),
            &options(),
        )
        .await;
        assert!(
            matches!(&error, HttpError::Proxy { reason: r, .. } if r.contains(reason)),
            "{error:?}"
        );
    }
    let proxy = always(OK).await;
    let dead = rule(ProxyKind::Socks5, &proxy);
    let addr = proxy.addr;
    drop(proxy);
    // Wait for the port to really close: the server task is dropped on a later turn.
    while tokio::net::TcpStream::connect(addr).await.is_ok() {
        tokio::task::yield_now().await;
    }
    let error = fail(&through(dead), get("http://a.test/"), &options()).await;
    assert_eq!(error.code(), "ECONNREFUSED");
    assert!(
        error
            .to_string()
            .contains(&format!("proxy socks5://{addr}")),
        "{error}"
    );
}

#[tokio::test]
async fn socks_versions_decide_who_resolves_the_name() {
    let server = always(OK).await;
    for (kind, host, heard_as) in [
        (ProxyKind::Socks5h, "far.test", "name far.test 81"),
        (ProxyKind::Socks5, "near.test", "v4 [10, 1, 2, 3] 81"),
        (ProxyKind::Socks5h, "10.0.0.1", "v4 [10, 0, 0, 1] 81"),
        (
            ProxyKind::Socks5,
            "[::2]",
            "v6 [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2] 81",
        ),
        (ProxyKind::Socks4, "near.test", "@v4 [10, 1, 2, 3] 81"),
        (ProxyKind::Socks4a, "far.test", "@name far.test 81"),
        (ProxyKind::Socks4a, "10.0.0.1", "@v4 [10, 0, 0, 1] 81"),
    ] {
        let (proxy, heard) = socks_proxy(server.addr, None, 0).await;
        let client = Client::new(ClientConfig {
            resolve: vec![ResolveOverride {
                host: "near.test".into(),
                port: None,
                address: [10, 1, 2, 3].into(),
            }],
            ..config(rule(kind, &proxy))
        })
        .unwrap();
        let exchange = send(&client, get(&format!("http://{host}:81/"))).await;
        assert_eq!(exchange.response().body, "ok");
        assert_eq!(*heard.lock().unwrap(), [heard_as], "{kind:?} {host}");
        assert_eq!(server.requests().pop().unwrap().line(), "GET / HTTP/1.1");
    }
    let (proxy, _) = socks_proxy(server.addr, None, 0).await;
    let error = fail(
        &through(rule(ProxyKind::Socks4, &proxy)),
        get("http://[::2]/"),
        &options(),
    )
    .await;
    assert!(error.to_string().contains("IPv6"), "{error}");
}

#[tokio::test]
async fn socks_logins_and_refusals() {
    let server = always(OK).await;
    let url = "http://10.0.0.1/";
    let (proxy, _) = socks_proxy(server.addr, Some(("me", "s3cret")), 0).await;
    let base = rule(ProxyKind::Socks5, &proxy);
    send(&through(with_login(base.clone(), "s3cret")), get(url)).await;
    for (rule, reason) in [
        (base.clone(), "requires a username and password"),
        (with_login(base.clone(), "wr0ng"), "rejected"),
        (with_login(base, &"wr0ng".repeat(60)), "255"),
    ] {
        let error = fail(&through(rule), get(url), &options()).await;
        assert!(error.to_string().contains(reason), "{error}");
        assert!(!format!("{error:?}").contains("wr0ng"));
    }
    for (kind, code, reason) in [
        (ProxyKind::Socks5, 5, "the target refused the connection"),
        (ProxyKind::Socks5, 2, "rules"),
        (ProxyKind::Socks4, 91, "refused"),
        (ProxyKind::Socks4a, 93, "rejected the username"),
    ] {
        let (proxy, _) = socks_proxy(server.addr, None, code).await;
        let error = fail(&through(rule(kind, &proxy)), get(url), &options()).await;
        assert!(
            matches!(&error, HttpError::Proxy { reason: r, .. } if r.contains(reason)),
            "{error}"
        );
    }
    // The user picked the wrong kind of proxy.
    for kind in [ProxyKind::Socks5, ProxyKind::Socks4] {
        let http = server_that_answers_anything().await;
        let error = fail(&through(rule(kind, &http)), get(url), &options()).await;
        assert!(error.to_string().contains("not be SOCKS"), "{error}");
    }
}

async fn server_that_answers_anything() -> Server {
    server(|mut conn| async move {
        conn.more().await;
        conn.send("HTTP/1.1 400 Bad Request\r\n\r\n").await;
        conn.closed().await;
    })
    .await
}

#[tokio::test]
async fn bypassed_and_unmatched_urls_go_direct() {
    let server = always(OK).await;
    let proxy = always("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nproxy").await;
    for (matches, bypass, body) in [
        (vec![], vec![], "proxy"),
        (vec![], vec!["localhost"], "ok"),
        (vec!["http://other.test:*/*"], vec![], "ok"),
        (vec!["http://localhost:*/*"], vec!["x.test"], "proxy"),
    ] {
        let own = |list: Vec<&str>| list.into_iter().map(str::to_owned).collect();
        let client = through(ProxyRule {
            matches: own(matches.clone()),
            bypass: own(bypass.clone()),
            ..rule(ProxyKind::Http, &proxy)
        });
        let url = format!("http://localhost:{}/", server.addr.port());
        let exchange = send(&client, get(&url)).await;
        assert_eq!(exchange.response().body, body, "{matches:?} {bypass:?}");
        assert_eq!(
            exchange.last().connection.as_ref().unwrap().proxy.is_some(),
            body == "proxy"
        );
    }
}

/// Environment variables belong to the whole process, so they have to be tested in a child process.
#[tokio::test]
async fn environment_variables_are_honoured() {
    const CHILD: &str = "S1POST_HTTP_TEST_CHILD";
    if let Ok(port) = std::env::var(CHILD) {
        let client = Client::new(ClientConfig {
            proxy: ProxyConfig {
                from_environment: true,
                ..ProxyConfig::default()
            },
            ..ClientConfig::default()
        })
        .unwrap();
        assert_eq!(
            send(&client, get("http://a.test/")).await.response().body,
            "proxy"
        );
        // A server on this very machine does not go through the proxy of the environment variables.
        let local = send(&client, get(&format!("http://127.0.0.1:{port}/"))).await;
        assert_eq!(local.response().body, "ok");
        return;
    }
    let server = always(OK).await;
    let proxy = always("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nproxy").await;
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "environment_variables_are_honoured"])
        .env(CHILD, server.addr.port().to_string())
        .env("http_proxy", format!("http://me:s3cret@{}", proxy.addr));
    let output = tokio::task::spawn_blocking(move || command.output())
        .await
        .unwrap()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(
        proxy.requests()[0].header("proxy-authorization").unwrap(),
        LOGIN
    );
}
