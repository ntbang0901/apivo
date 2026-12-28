//! Reading HTTP/1.x responses, including the common ways of breaking the standard.

mod common;

use std::sync::{Arc, Mutex};

use bytes::Bytes;
use common::*;
use s1post_core::{HttpVersion, Response};
use s1post_http::{HttpError, Observer, Progress, SendOptions};

const H: &str = "HTTP/1.1 200 OK\r\n";

async fn answer(reply: impl AsRef<[u8]>, lenient: bool) -> Result<Response, HttpError> {
    let server = once(reply).await;
    let options = SendOptions {
        lenient,
        ..options()
    };
    match send_with(&client(), get(&server.url("/")), &options).await {
        Ok(exchange) => Ok(exchange.response().clone()),
        Err(error) => Err(error.error),
    }
}

#[tokio::test]
async fn reads_every_way_to_end_a_body() {
    for (name, rest) in [
        ("length", "Content-Length: 5\r\n\r\nhello"),
        (
            "same length twice",
            "Content-Length: 5\r\ncontent-length: 5\r\n\r\nhello",
        ),
        ("same length in a list", "Content-Length: 5, 5\r\n\r\nhello"),
        (
            "chunked",
            "Transfer-Encoding: chunked\r\n\r\n2\r\nhe\r\n3\r\nllo\r\n0\r\n\r\n",
        ),
        (
            "chunk extension",
            "transfer-encoding: Chunked\r\n\r\n5;a=b;c=\"d\"\r\nhello\r\n0;x\r\n\r\n",
        ),
        (
            "upper hex and zeros",
            "Transfer-Encoding: chunked\r\n\r\n0005\r\nhello\r\n000\r\n\r\n",
        ),
        (
            "chunked wins over length",
            "Content-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
        ),
        ("close", "\r\nhello"),
        (
            "unknown transfer coding",
            "Transfer-Encoding: identity\r\nContent-Length: 5\r\n\r\nhello",
        ),
    ] {
        let response = answer(format!("{H}{rest}"), false).await.unwrap();
        assert_eq!(response.body, "hello", "{name}");
        assert_eq!(response.body_bytes, 5, "{name}");
    }
}

#[tokio::test]
async fn trailers_are_kept_apart_from_headers() {
    let reply = format!(
        "{H}Transfer-Encoding: chunked\r\n\r\n1\r\na\r\n0\r\nX-Sum: 9\r\nx-two:  b \r\n\r\n"
    );
    let response = answer(reply, false).await.unwrap();
    assert_eq!(response.trailers.get("X-Sum"), Some("9"));
    assert_eq!(response.trailers.get("X-Two"), Some("b"));
    assert!(!response.headers.contains("X-Sum"));
}

#[tokio::test]
async fn statuses_without_a_body_leave_the_connection_usable() {
    for (method, status) in [("HEAD", 200), ("GET", 204), ("GET", 304)] {
        let server = always(format!("HTTP/1.1 {status} X\r\nContent-Length: 5\r\n\r\n")).await;
        let client = client();
        for _ in 0..2 {
            let exchange = send(&client, request(method, &server.url("/"))).await;
            assert_eq!(exchange.response().status, status);
            assert_eq!(exchange.response().body, "");
        }
        assert_eq!(server.accepted(), 1, "{method} {status}");
    }
}

#[tokio::test]
async fn interim_answers_are_skipped() {
    let reply = "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 103 Early Hints\r\nLink: </a>\r\n\r\nHTTP/1.1 201 Created\r\nContent-Length: 1\r\n\r\nx";
    let response = answer(reply, false).await.unwrap();
    assert_eq!((response.status, &response.body[..]), (201, &b"x"[..]));
    assert!(!response.headers.contains("Link"));
    let upgrade = answer(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: x\r\n\r\n",
        false,
    )
    .await
    .unwrap();
    assert_eq!(upgrade.status, 101);
}

#[tokio::test]
async fn status_line_and_versions() {
    let response = answer("HTTP/1.1 200\r\nContent-Length: 0\r\n\r\n", false)
        .await
        .unwrap();
    assert_eq!((response.status, response.reason.as_str()), (200, ""));
    let response = answer("HTTP/1.1 404 \r\nContent-Length: 0\r\n\r\n", false)
        .await
        .unwrap();
    assert_eq!((response.status, response.reason.as_str()), (404, ""));
    let response = answer("HTTP/1.1 200 Tốt lắm\r\nContent-Length: 0\r\n\r\n", false)
        .await
        .unwrap();
    assert_eq!(response.reason, "Tốt lắm");
    let response = answer("HTTP/1.0 200 OK\r\nX: 1\r\n\r\nold", false)
        .await
        .unwrap();
    assert_eq!(
        (response.version, &response.body[..]),
        (HttpVersion::Http10, &b"old"[..])
    );
    let response = answer(
        "\r\nHTTP/1.1 299 Custom Reason\r\nContent-Length: 0\r\n\r\n",
        false,
    )
    .await
    .unwrap();
    assert_eq!(
        (response.status, response.reason.as_str()),
        (299, "Custom Reason")
    );
}

#[tokio::test]
async fn header_values_are_utf8_or_latin1() {
    let mut reply = format!("{H}X-Utf: chào\r\nX-Latin: ").into_bytes();
    reply.extend(b"caf\xe9\r\nX-Empty:\r\nx-UTF:   two  \r\nContent-Length: 0\r\n\r\n");
    let response = answer(&reply, false).await.unwrap();
    let got: Vec<_> = response
        .headers
        .iter()
        .map(|h| (h.name.as_str(), h.value.as_str()))
        .collect();
    let expected = [
        ("X-Utf", "chào"),
        ("X-Latin", "café"),
        ("X-Empty", ""),
        ("x-UTF", "two"),
        ("Content-Length", "0"),
    ];
    assert_eq!(got, expected);
    assert_eq!(response.header_bytes, reply.len() as u64);
}

#[tokio::test]
async fn sloppy_answers_need_the_lenient_option() {
    for (name, reply, code) in [
        (
            "space before colon",
            format!("{H}Content-Length : 2\r\n\r\nok"),
            "HPE_INVALID_HEADER_TOKEN",
        ),
        (
            "folded header",
            format!("{H}X-A: 1\r\n  2\r\nContent-Length: 2\r\n\r\nok"),
            "HPE_INVALID_HEADER_TOKEN",
        ),
        (
            "only LF",
            "HTTP/1.1 200 OK\nX-A: 1 2\nContent-Length: 2\n\nok".into(),
            "HPE_CR_EXPECTED",
        ),
        (
            "only LF in chunks",
            format!("{H}Transfer-Encoding: chunked\r\n\r\n2\nok\n0\n\n"),
            "HPE_CR_EXPECTED",
        ),
    ] {
        let error = answer(&reply, false).await.unwrap_err();
        assert!(matches!(error, HttpError::Protocol(_)), "{name}: {error:?}");
        assert_eq!(error.code(), code, "{name}");
        let response = answer(&reply, true).await.unwrap();
        assert_eq!(response.body, "ok", "{name}");
        if let Some(value) = response.headers.get("X-A") {
            assert_eq!(value, "1 2", "{name}");
        }
    }
}

#[tokio::test]
async fn broken_answers_are_protocol_errors() {
    for (name, reply) in [
        (
            "different lengths",
            format!("{H}Content-Length: 2\r\nContent-Length: 3\r\n\r\nok"),
        ),
        (
            "different lengths in a list",
            format!("{H}Content-Length: 2, 3\r\n\r\nok"),
        ),
        (
            "length is not a number",
            format!("{H}Content-Length: abc\r\n\r\nok"),
        ),
        ("signed length", format!("{H}Content-Length: +2\r\n\r\nok")),
        (
            "length too large",
            format!("{H}Content-Length: 99999999999999999999999\r\n\r\nok"),
        ),
        (
            "chunk size is not hex",
            format!("{H}Transfer-Encoding: chunked\r\n\r\nzz\r\nok\r\n0\r\n\r\n"),
        ),
        (
            "chunk size is empty",
            format!("{H}Transfer-Encoding: chunked\r\n\r\n\r\nok\r\n0\r\n\r\n"),
        ),
        (
            "chunk size overflows",
            format!("{H}Transfer-Encoding: chunked\r\n\r\n10000000000000002\r\nok\r\n0\r\n\r\n"),
        ),
        (
            "chunk longer than its size",
            format!("{H}Transfer-Encoding: chunked\r\n\r\n2\r\nokay\r\n0\r\n\r\n"),
        ),
        ("not HTTP", "SSH-2.0-OpenSSH_9.9\r\n".into()),
        ("bad status", "HTTP/1.1 2x0 OK\r\n\r\n".into()),
        ("header without colon", format!("{H}oops\r\n\r\n")),
    ] {
        let error = answer(reply, false).await.unwrap_err();
        assert!(matches!(error, HttpError::Protocol(_)), "{name}: {error:?}");
    }
}

/// A server that does not speak HTTP often waits silently, so report it at once instead of waiting for the headers.
#[tokio::test]
async fn foreign_greeting_fails_at_once_even_if_the_server_keeps_waiting() {
    let server = server(|mut conn| async move {
        conn.send("220 smtp ready\r\n").await;
        conn.closed().await;
    })
    .await;
    let error = fail(&client(), get(&server.url("/")), &options()).await;
    assert!(matches!(error, HttpError::Protocol(_)), "{error:?}");
}

#[tokio::test]
async fn cut_off_answers_report_closed_and_keep_what_arrived() {
    for (name, reply, partial) in [
        ("nothing", String::new(), None),
        ("half a header", format!("{H}Content-Le"), None),
        (
            "half a body",
            format!("{H}Content-Length: 10\r\n\r\nhalf"),
            Some("half"),
        ),
        (
            "half a chunk",
            format!("{H}Transfer-Encoding: chunked\r\n\r\na\r\nhalf"),
            Some("half"),
        ),
        (
            "no last chunk",
            format!("{H}Transfer-Encoding: chunked\r\n\r\n4\r\nhalf\r\n"),
            Some("half"),
        ),
    ] {
        let server = once(&reply).await;
        let error = send_with(&client(), get(&server.url("/")), &options())
            .await
            .unwrap_err();
        assert!(
            matches!(error.error, HttpError::Closed),
            "{name}: {error:?}"
        );
        assert_eq!(error.error.code(), "ECONNRESET");
        assert_eq!(error.hops.len(), 1, "{name}");
        let body = error.hops[0].response.as_ref().map(|r| r.body.clone());
        assert_eq!(body, partial.map(Bytes::from), "{name}");
    }
}

#[tokio::test]
async fn limits_on_headers_and_body() {
    let big = format!(
        "{H}X-Big: {}\r\nContent-Length: 2\r\n\r\nok",
        "a".repeat(100_000)
    );
    assert_eq!(answer(&big, false).await.unwrap().body, "ok");
    let many = format!("{H}{}Content-Length: 2\r\n\r\nok", "X-N: 1\r\n".repeat(500));
    assert_eq!(answer(&many, false).await.unwrap().headers.len(), 501);

    let small_headers = SendOptions {
        max_headers: Some(16_384),
        ..options()
    };
    let server = always(&big).await;
    let error = fail(&client(), get(&server.url("/")), &small_headers).await;
    assert!(
        matches!(error, HttpError::HeadersTooLarge { limit: 16_384 }),
        "{error:?}"
    );
    assert_eq!(error.code(), "HPE_HEADER_OVERFLOW");

    for (name, rest) in [
        ("length", "Content-Length: 5\r\n\r\nhello"),
        (
            "chunked",
            "Transfer-Encoding: chunked\r\n\r\n3\r\nhel\r\n2\r\nlo\r\n0\r\n\r\n",
        ),
    ] {
        let server = always(format!("{H}{rest}")).await;
        for (limit, fits) in [(5, true), (4, false)] {
            let options = SendOptions {
                max_body: Some(limit),
                ..options()
            };
            let result = send_with(&client(), get(&server.url("/")), &options).await;
            match result {
                Ok(exchange) => assert!(fits && exchange.response().body == "hello", "{name}"),
                Err(error) => assert!(
                    !fits && matches!(error.error, HttpError::BodyTooLarge { limit: 4 }),
                    "{name}: {error:?}"
                ),
            }
        }
    }
}

#[derive(Default)]
struct Watch(Mutex<Vec<String>>);

impl Observer for Watch {
    fn on_progress(&self, progress: Progress) {
        self.0.lock().unwrap().push(match progress {
            Progress::Connecting { to } => format!("to {to}"),
            Progress::Sending => "send".into(),
            Progress::Started { status, headers } => format!("{status} {}", headers.len()),
            Progress::Chunk(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        });
    }
}

/// An SSE stream never ends: each piece must arrive at once.
#[tokio::test]
async fn observer_sees_chunks_while_the_answer_is_still_open() {
    let (go, wait) = tokio::sync::oneshot::channel::<()>();
    let wait = Arc::new(Mutex::new(Some(wait)));
    let server = server(move |mut conn| {
        let wait = wait.lock().unwrap().take().unwrap();
        async move {
            conn.request().await;
            conn.send(format!(
                "{H}Content-Type: text/event-stream\r\n\r\ndata: 1\n\n"
            ))
            .await;
            wait.await.unwrap();
            conn.send("data: 2\n\n").await;
        }
    })
    .await;
    let watch = Arc::new(Watch::default());
    let options = SendOptions {
        observer: Some(watch.clone()),
        ..options()
    };
    let client = client();
    let url = server.url("/");
    let address = url
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    let sending = tokio::spawn(async move { send_with(&client, get(&url), &options).await });
    while watch.0.lock().unwrap().len() < 4 {
        tokio::task::yield_now().await;
    }
    assert!(!sending.is_finished());
    go.send(()).unwrap();
    let exchange = sending.await.unwrap().unwrap();
    assert_eq!(exchange.response().body, "data: 1\n\ndata: 2\n\n");
    assert_eq!(
        *watch.0.lock().unwrap(),
        [
            &format!("to {address}"),
            "send",
            "200 1",
            "data: 1\n\n",
            "data: 2\n\n"
        ]
    );
}

/// Cutting the same response at arbitrary places must not change the result.
#[tokio::test]
async fn any_split_into_tcp_segments_gives_the_same_answer() {
    let chunked = format!(
        "HTTP/1.1 100 Continue\r\n\r\n{H}X-A: 1\r\nTransfer-Encoding: chunked\r\n\r\n4;e\r\nWiki\r\n6\r\npedia \r\nE\r\nin \r\n\r\nchunks.\r\n0\r\nX-T: 1\r\n\r\n"
    );
    let length = format!(
        "{H}X-Long: {}\r\nContent-Length: 24\r\n\r\nWikipedia in \r\n\r\nchunks.",
        "y".repeat(50)
    );
    for (seed, reply, trailers) in [(1, chunked, 1), (2, length, 0)] {
        let mut rng = Rng(0x9E37_79B9 + seed);
        let plans: Vec<Vec<usize>> = (0..60)
            .map(|round| {
                let step = 1 + round % 40;
                let mut left = reply.len();
                std::iter::from_fn(|| {
                    let cut = (1 + rng.below(step)).min(left);
                    left -= cut;
                    (cut > 0).then_some(cut)
                })
                .collect()
            })
            .collect();
        let count = plans.len();
        let (bytes, plans) = (reply.clone(), Arc::new(plans));
        let server = server(move |mut conn| {
            let (bytes, plans) = (bytes.clone(), plans.clone());
            async move {
                for round in 0.. {
                    if conn.request().await.is_none() {
                        return;
                    }
                    let mut rest = bytes.as_bytes();
                    for &cut in &plans[round] {
                        conn.send(&rest[..cut]).await;
                        tokio::task::yield_now().await;
                        rest = &rest[cut..];
                    }
                }
            }
        })
        .await;
        let client = client();
        for round in 0..count {
            let response = send(&client, get(&server.url("/")))
                .await
                .response()
                .clone();
            assert_eq!(
                response.body, "Wikipedia in \r\n\r\nchunks.",
                "round {round}"
            );
            assert_eq!(response.trailers.len(), trailers);
        }
        assert_eq!(
            server.accepted(),
            1,
            "each response must be read completely to reuse the connection"
        );
    }
}

#[tokio::test]
async fn random_garbage_never_panics_or_hangs() {
    let seeds = [
        format!("{H}Content-Length: 5\r\n\r\nhello"),
        format!("{H}Transfer-Encoding: chunked\r\n\r\n5;a\r\nhello\r\n0\r\nX: 1\r\n\r\n"),
        format!(
            "{H}Content-Encoding: gzip\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n"
        ),
    ];
    let mut rng = Rng(0xDEAD_BEEF);
    let replies: Vec<Vec<u8>> = (0..400)
        .map(|round| {
            let mut bytes = seeds[round % seeds.len()].clone().into_bytes();
            for _ in 0..1 + rng.below(6) {
                if bytes.len() < 2 {
                    break;
                }
                let at = rng.below(bytes.len());
                match rng.below(4) {
                    0 => bytes[at] = rng.next() as u8,
                    1 => drop(bytes.remove(at)),
                    2 => bytes.insert(at, *b"\r\n:;0f \0\xff".get(rng.below(9)).unwrap()),
                    _ => bytes.truncate(at.max(1)),
                }
            }
            bytes
        })
        .collect();
    let replies = Arc::new(replies);
    let count = replies.len();
    let served = replies.clone();
    let server = server(move |mut conn| {
        let reply = served[conn.index % served.len()].clone();
        async move {
            conn.request().await;
            conn.send(reply).await;
        }
    })
    .await;
    let client = client();
    for round in 0..count {
        let options = SendOptions {
            lenient: round % 2 == 0,
            ..options()
        };
        let mut request = get(&server.url("/"));
        request.headers.push("Connection", "close");
        let _ = send_with(&client, request, &options).await;
    }
}

#[tokio::test]
async fn bytes_after_the_body_are_mentioned() {
    for (reply, body, warned) in [
        ("200 OK\r\nContent-Length: 1\r\n\r\nok", "o", true),
        ("200 OK\r\nContent-Length: 0\r\n\r\nok", "", true),
        ("204 No Content\r\n\r\nok", "", true),
        (
            "200 OK\r\nConnection: close\r\nContent-Length: 1\r\n\r\nok",
            "o",
            true,
        ),
        ("200 OK\r\nContent-Length: 2\r\n\r\nok\r\n", "ok", false),
        ("101 Switching Protocols\r\n\r\nok", "", false),
        ("200 OK\r\nContent-Length: 2\r\n\r\nok", "ok", false),
    ] {
        let server = always(format!("HTTP/1.1 {reply}")).await;
        let client = client();
        for _ in 0..2 {
            let exchange = send(&client, get(&server.url("/"))).await;
            assert_eq!(exchange.response().body, body, "{reply}");
            let warnings = &exchange.last().warnings;
            assert_eq!(!warnings.is_empty(), warned, "{reply}: {warnings:?}");
        }
    }
}
