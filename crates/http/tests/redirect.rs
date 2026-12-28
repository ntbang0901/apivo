//! Redirects, checked against results from running real Postman.

mod common;

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use common::{pki::*, *};
use s1post_core::{CookieStore, RefusedCookie, WireUrl};
use s1post_http::{Client, ClientConfig, HttpError, Observer, Progress, SendOptions};
use serde::Deserialize;

/// One cell of the status × method × origin × option matrix. `second` is the second request the server
/// got from Postman, without the headers Postman adds to every request.
#[derive(Deserialize)]
struct Case {
    code: u16,
    method: String,
    cross: bool,
    option: String,
    second: Second,
}

#[derive(Deserialize)]
struct Second {
    method: String,
    headers: Vec<(String, String)>,
    body: String,
}

/// Answers /r with the given response and every other path with 200. PORT in the response is replaced
/// with the server's own port.
async fn redirecting(reply: impl Into<String>) -> Server {
    let reply = Arc::new(reply.into());
    server(move |mut conn| {
        let reply = reply.replace("PORT", &conn.addr.port().to_string());
        async move {
            while let Some(request) = conn.request().await {
                let is_first = request.line().contains(" /r");
                conn.send(if is_first { reply.as_str() } else { OK }).await;
            }
        }
    })
    .await
}

fn to(code: u16, location: &str) -> String {
    format!("HTTP/1.1 {code} Moved\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n")
}

#[tokio::test]
async fn matrix_matches_postman() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("fixtures/redirects.json")).unwrap();
    assert_eq!(cases.len(), 200);
    let client = client();
    for case in cases {
        let target = if case.cross { "localhost" } else { "127.0.0.1" };
        let server = redirecting(to(case.code, &format!("http://{target}:PORT/t"))).await;
        let port = server.addr.port();
        let (host, other) = (format!("127.0.0.1:{port}"), format!("localhost:{port}"));

        let mut request = request(&case.method, &server.url("/r"));
        for (name, value) in [
            ("Authorization", "Bearer tok"),
            ("Cookie", "mine=1"),
            ("X-Foo", "a"),
            ("Content-Type", "text/plain"),
            ("Host", "custom.test"),
        ] {
            request.headers.push(name, value);
        }
        if matches!(case.method.as_str(), "POST" | "PUT") {
            request.body = s1post_core::Body::from("hello");
        }
        let options = SendOptions {
            keep_method_on_redirect: case.option == "keepMethod",
            keep_authorization_on_redirect: case.option == "keepAuth",
            send_referer_on_redirect: case.option != "noReferer",
            ..options()
        };
        let label = format!(
            "{} {} cross={} {}",
            case.code, case.method, case.cross, case.option
        );
        send_with(&client, request, &options)
            .await
            .unwrap_or_else(|e| panic!("{label}: {e}"));

        let seen = server.requests();
        assert_eq!(seen.len(), 2, "{label}");
        assert_eq!(
            seen[1].line(),
            format!("{} /t HTTP/1.1", case.second.method),
            "{label}"
        );
        assert_eq!(seen[1].body, case.second.body.as_bytes(), "{label}");
        let fill = |value: &str| {
            value
                .replace("__OTHERHOST__", &other)
                .replace("__HOST__", &host)
                .replace("__OTHER__", &format!("http://{other}"))
                .replace("__BASE__", &format!("http://{host}"))
        };
        let lower = |headers: Vec<(String, String)>| -> Vec<_> {
            let lower = headers.into_iter().map(|(n, v)| (n.to_lowercase(), v));
            lower.collect()
        };
        let expected = case
            .second
            .headers
            .iter()
            .map(|(n, v)| (n.clone(), fill(v)))
            .collect();
        assert_eq!(lower(seen[1].headers()), lower(expected), "{label}");
    }
}

#[tokio::test]
async fn which_answers_are_followed() {
    let none = "HTTP/1.1 302 Found\r\nContent-Length: 0\r\n\r\n".to_owned();
    for (reply, hops) in [
        (to(300, "/t"), 2),
        (to(399, "/t"), 2),
        (to(200, "/t"), 1),
        (to(201, "/t"), 1),
        (to(302, ""), 1),
        (none, 1),
        ("HTTP/1.1 304 Not Modified\r\nLocation: /t\r\n\r\n".into(), 2),
        ("HTTP/1.1 302 Found\r\nLocation: /t\r\nLocation: http://[bad\r\nContent-Length: 0\r\n\r\n".into(), 2),
    ] {
        let server = redirecting(&*reply).await;
        let exchange = send(&client(), get(&server.url("/r"))).await;
        assert_eq!(exchange.hops().count(), hops, "{reply}");
        let options = SendOptions {
            follow_redirects: false,
            ..options()
        };
        let exchange = send_with(&client(), get(&server.url("/r")), &options).await.unwrap();
        assert_eq!(exchange.hops().count(), 1, "{reply}");
    }
}

/// Old servers often forget Content-Length on a 302, or promise a body and never send it.
#[tokio::test]
async fn an_unfinished_body_does_not_hold_up_the_redirect() {
    for head in [
        "",
        "Content-Length: 10\r\n",
        "Transfer-Encoding: chunked\r\n",
        "Content-Length: 10\r\nContent-Encoding: gzip\r\n",
    ] {
        for (part, close) in [("", false), ("3\r\nabc", false), ("zzz", true)] {
            let server = server(move |mut conn| async move {
                let Some(request) = conn.request().await else {
                    return;
                };
                if request.line().contains("/t") {
                    return conn.send(OK).await;
                }
                conn.send(format!(
                    "HTTP/1.1 302 Found\r\nLocation: /t\r\n{head}\r\n{part}"
                ))
                .await;
                if !close {
                    conn.closed().await;
                }
            })
            .await;
            let started = Instant::now();
            let exchange = send(&client(), get(&server.url("/r"))).await;
            let label = format!("{head:?} {part:?} {close}");
            assert_eq!(exchange.response().status, 200, "{label}");
            assert!(started.elapsed() < Duration::from_secs(1), "{label}");
        }
    }
}

#[tokio::test]
async fn an_unfinished_body_still_counts_when_the_redirect_is_not_followed() {
    let server = server(|mut conn| async move {
        conn.request().await;
        conn.send("HTTP/1.1 302 Found\r\nLocation: /t\r\nContent-Length: 10\r\n\r\nabc")
            .await;
    })
    .await;
    let options = SendOptions {
        follow_redirects: false,
        ..options()
    };
    let error = fail(&client(), get(&server.url("/r")), &options).await;
    assert!(matches!(error, HttpError::Closed), "{error:?}");
}

#[tokio::test]
async fn location_reaches_the_wire_properly_encoded() {
    for (location, line) in [
        (
            "/đường dẫn?x=é#g",
            "GET /%C4%91%C6%B0%E1%BB%9Dng%20d%E1%BA%ABn?x=%C3%A9 HTTP/1.1",
        ),
        ("next?a=1", "GET /r/next?a=1 HTTP/1.1"),
        ("../up", "GET /up HTTP/1.1"),
        ("?only=query", "GET /r/x?only=query HTTP/1.1"),
    ] {
        let server = server(move |mut conn| async move {
            conn.request().await;
            conn.send(to(302, location)).await;
            conn.request().await;
            conn.send(OK).await;
        })
        .await;
        let exchange = send(&client(), get(&server.url("/r/x?old=1"))).await;
        assert_eq!(server.requests()[1].line(), line);
        assert_eq!(
            format!("GET {} HTTP/1.1", exchange.last().request.url.target()),
            line
        );
    }
}

#[tokio::test]
async fn limit_is_reported_with_every_hop() {
    let server = redirecting(to(302, "/r")).await;
    for max in [0, 1, 10] {
        let options = SendOptions {
            max_redirects: max,
            ..options()
        };
        let error = send_with(&client(), get(&server.url("/r")), &options)
            .await
            .unwrap_err();
        assert!(matches!(error.error, HttpError::TooManyRedirects { max: m } if m == max));
        assert_eq!(error.hops.len() as u32, max + 1);
        assert!(
            error
                .hops
                .iter()
                .all(|hop| hop.response.as_ref().unwrap().status == 302)
        );
    }
}

#[tokio::test]
async fn failure_midway_keeps_earlier_hops() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead = format!("http://{}/", listener.local_addr().unwrap());
    drop(listener);
    for (location, code, hops) in [
        (dead.as_str(), "ECONNREFUSED", 2),
        ("ftp://h/", "ERR_INVALID_PROTOCOL", 1),
        ("http://me:s3cret@h:bad/", "ERR_SOCKET_BAD_PORT", 1),
    ] {
        let server = redirecting(to(302, location)).await;
        let error = send_with(&client(), get(&server.url("/r")), &options())
            .await
            .unwrap_err();
        assert_eq!(
            (error.error.code(), error.hops.len()),
            (code, hops),
            "{location}"
        );
        assert_eq!(error.hops[0].response.as_ref().unwrap().status, 302);
        assert!(!format!("{error} {error:?}").contains("s3cret"));
    }
}

#[tokio::test]
async fn login_in_the_url_becomes_a_header_but_never_a_referer() {
    let server = redirecting(to(302, "http://new:p%40ss@localhost:PORT/t")).await;
    let mut request = get(&server.url("/r#part"));
    request.url.username = Some("old".into());
    request.url.password = Some("s3cret".into());
    send(&client(), request).await;
    let second = &server.requests()[1];
    assert_eq!(second.header("referer").unwrap(), server.url("/r"));
    assert_eq!(
        second.header("authorization").unwrap(),
        "Basic bmV3OnBAc3M="
    );

    // Still the same server, so headers typed by the user are kept, not replaced by Location.
    let server = redirecting(to(302, "http://new:pw@127.0.0.1:PORT/t")).await;
    let mut request = get(&server.url("/r"));
    request.headers.push("Authorization", "Mine");
    send(&client(), request).await;
    assert_eq!(
        server.requests()[1].header("authorization").unwrap(),
        "Mine"
    );
}

/// The simplest cookie jar: remembers by host name, ignoring path and expiry.
#[derive(Default)]
struct Jar(Mutex<Vec<(String, String)>>);

impl CookieStore for Jar {
    fn header_for(&self, url: &WireUrl) -> Option<String> {
        let all = self.0.lock().unwrap();
        let mine: Vec<_> = all
            .iter()
            .filter(|(h, _)| *h == url.host)
            .map(|(_, c)| c.as_str())
            .collect();
        (!mine.is_empty()).then(|| mine.join("; "))
    }

    fn store(&self, url: &WireUrl, set_cookie: &[String]) -> Vec<RefusedCookie> {
        let pairs = set_cookie
            .iter()
            .map(|c| (url.host.clone(), c.split(';').next().unwrap().to_owned()));
        self.0.lock().unwrap().extend(pairs);
        vec![]
    }
}

#[tokio::test]
async fn cookies_are_stored_and_sent_hop_by_hop() {
    let server = server(|mut conn| async move {
        while let Some(request) = conn.request().await {
            let port = conn.addr.port();
            let reply = match request.line().split(' ').nth(1).unwrap() {
                "/login" => {
                    "Set-Cookie: sid=1; Path=/\r\nSet-Cookie: b=2\r\nLocation: /home\r\n".to_owned()
                }
                "/home" => format!("Set-Cookie: c=3\r\nLocation: http://localhost:{port}/away\r\n"),
                _ => String::new(),
            };
            let status = if reply.is_empty() {
                "200 OK"
            } else {
                "302 Found"
            };
            conn.send(format!(
                "HTTP/1.1 {status}\r\n{reply}Content-Length: 0\r\n\r\n"
            ))
            .await;
        }
    })
    .await;
    let client = Client::new(ClientConfig {
        cookies: Some(Arc::new(Jar::default())),
        ..ClientConfig::default()
    })
    .unwrap();
    let exchange = send(&client, get(&server.url("/login"))).await;
    let sent: Vec<_> = server
        .requests()
        .iter()
        .map(|r| r.header("cookie"))
        .collect();
    assert_eq!(sent, [None, Some("sid=1; b=2".into()), None]);
    let shown: Vec<_> = exchange
        .hops()
        .map(|h| h.request.headers.get("Cookie"))
        .collect();
    assert_eq!(shown, [None, Some("sid=1; b=2"), None]);

    let off = SendOptions {
        use_cookies: false,
        ..options()
    };
    send_with(&client, get(&server.url("/x")), &off)
        .await
        .unwrap();
    assert_eq!(server.requests()[3].header("cookie"), None);
    send(&client, get(&server.url("/x"))).await;
    assert_eq!(
        server.requests()[4].header("cookie").unwrap(),
        "sid=1; b=2; c=3"
    );
}

#[tokio::test]
async fn cookies_count_as_soon_as_the_head_arrives() {
    let server = server(|mut conn| async move {
        conn.request().await;
        conn.send("HTTP/1.1 200 OK\r\nSet-Cookie: sid=1\r\nContent-Length: 9\r\n\r\npart")
            .await;
        conn.closed().await;
    })
    .await;
    let client = Client::new(ClientConfig {
        cookies: Some(Arc::new(Jar::default())),
        ..ClientConfig::default()
    })
    .unwrap();
    let options = SendOptions {
        timeout: Some(Duration::from_millis(100)),
        ..options()
    };
    for expected in [None, Some("sid=1".to_owned())] {
        let error = fail(&client, get(&server.url("/")), &options).await;
        assert!(matches!(error, HttpError::Timeout { .. }), "{error:?}");
        let last = server.requests().pop().unwrap();
        assert_eq!(last.header("cookie"), expected);
    }
}

/// The same host over https or back over http is still another place, as in Postman.
#[tokio::test]
async fn secrets_stay_home_when_the_scheme_changes() {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    let client = Client::new(ClientConfig {
        extra_ca: vec![ca.0.clone()],
        ..ClientConfig::default()
    })
    .unwrap();
    let sends_to = |target: String| {
        move |mut conn: Conn| {
            let reply = to(302, &target);
            async move {
                conn.request().await;
                conn.send(reply).await;
            }
        }
    };
    let plain = always(OK).await;
    let secure = tls_server(acceptor(&identity, &[]), replies).await;
    let plain_url = format!("http://localhost:{}/", plain.addr.port());
    let up = server(sends_to(secure.https("localhost", "/"))).await;
    let down = tls_server(acceptor(&identity, &[]), sends_to(plain_url)).await;
    for (first, second, url) in [
        (
            &up,
            &secure,
            format!("http://localhost:{}/", up.addr.port()),
        ),
        (&down, &plain, down.https("localhost", "/")),
    ] {
        let mut request = get(&url);
        request.headers.push("Authorization", "Bearer tok");
        request.headers.push("Cookie", "mine=1");
        request.headers.push("X-Foo", "a");
        let exchange = send(&client, request).await;
        let warnings: Vec<_> = exchange.hops().flat_map(|hop| &hop.warnings).collect();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].contains("Authorization and Cookie"),
            "{warnings:?}"
        );
        assert!(!warnings[0].contains("tok"), "{warnings:?}");
        let headers = ["authorization", "cookie", "x-foo"];
        let seen = |server: &Server| headers.map(|name| server.requests()[0].header(name));
        assert!(seen(first).iter().all(Option::is_some));
        assert_eq!(seen(second), [None, None, Some("a".into())], "{url}");
    }
}

#[derive(Default)]
struct Statuses(Mutex<Vec<u16>>);

impl Observer for Statuses {
    fn on_progress(&self, progress: Progress) {
        if let Progress::Started { status, .. } = progress {
            self.0.lock().unwrap().push(status);
        }
    }
}

#[tokio::test]
async fn each_hop_has_its_own_connection_and_clock() {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    let secure = tls_server(acceptor(&identity, &[]), replies).await;
    let first = redirecting(to(307, &secure.https("localhost", "/t"))).await;
    let client = Client::new(ClientConfig {
        extra_ca: vec![ca.0.clone()],
        ..ClientConfig::default()
    })
    .unwrap();
    let upload = file("upload.txt", "from a file");
    let mut request = request("POST", &first.url("/r"));
    request.body.push_file(&upload.0).unwrap();
    let statuses = Arc::new(Statuses::default());
    let options = SendOptions {
        observer: Some(statuses.clone()),
        ..options()
    };
    let exchange = send_with(&client, request, &options).await.unwrap();
    assert_eq!(*statuses.0.lock().unwrap(), [307, 200]);
    assert_eq!(secure.requests()[0].body, b"from a file");
    let hops: Vec<_> = exchange.hops().collect();
    assert!(hops[0].timings.tls.is_none() && hops[1].timings.tls.is_some());
    assert!(hops[1].timings.started_at >= hops[0].timings.started_at);
    assert_eq!(
        hops[1].connection.as_ref().unwrap().remote,
        Some(secure.addr)
    );
}
