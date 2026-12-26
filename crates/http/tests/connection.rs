//! Dùng lại kết nối, tìm địa chỉ, quá giờ và hủy giữa chừng.

mod common;

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::Arc,
    time::{Duration, Instant},
};

use common::{pki::*, *};
use s1post_http::{Client, ClientConfig, ConnectionUse, HttpError, ResolveOverride, SendOptions};
use tokio::sync::{Barrier, Notify, mpsc};

fn with(options: impl FnOnce(&mut SendOptions)) -> SendOptions {
    let mut built = SendOptions::default();
    options(&mut built);
    built
}

#[tokio::test]
async fn second_request_reuses_the_connection_and_says_so() {
    let server =
        always("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n").await;
    let client = client();
    let first = send(&client, get(&server.url("/1"))).await;
    // Bản clone dùng chung kho kết nối.
    let second = send(&client.clone(), post(&server.url("/2"), "body")).await;
    assert_eq!(server.accepted(), 1);

    let (first, second) = (first.last(), second.last());
    let (old, new) = (
        first.connection.as_ref().unwrap(),
        second.connection.as_ref().unwrap(),
    );
    assert!(!old.reused && new.reused);
    assert_eq!((old.local, old.remote), (new.local, new.remote));
    assert_eq!(new.remote, Some(server.addr));
    assert!(first.timings.tcp.is_some());
    assert_eq!(
        (second.timings.dns, second.timings.tcp, second.timings.tls),
        (None, None, None)
    );
}

#[tokio::test]
async fn either_side_can_ask_to_close() {
    for (reply, header, connections) in [
        (
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n",
            ("X", "y"),
            1,
        ),
        (
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n",
            ("connection", "Close"),
            2,
        ),
        (
            "HTTP/1.1 200 OK\r\nConnection: x, CLOSE\r\nContent-Length: 0\r\n\r\n",
            ("X", "y"),
            2,
        ),
        (
            "HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n",
            ("X", "y"),
            2,
        ),
        (
            "HTTP/1.0 200 OK\r\nConnection: keep-alive\r\nContent-Length: 0\r\n\r\n",
            ("X", "y"),
            1,
        ),
        // Server nói sẽ đóng ngay sau một giây, nên không kịp dùng lại an toàn.
        (
            "HTTP/1.1 200 OK\r\nKeep-Alive: timeout=1, max=9\r\nContent-Length: 0\r\n\r\n",
            ("X", "y"),
            2,
        ),
        (
            "HTTP/1.1 200 OK\r\nKeep-Alive: timeout=30\r\nContent-Length: 0\r\n\r\n",
            ("X", "y"),
            1,
        ),
        // Dư byte sau response: không biết chúng thuộc về ai.
        (
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\njunk",
            ("X", "y"),
            2,
        ),
    ] {
        let server = always(reply).await;
        let client = client();
        for _ in 0..2 {
            let mut request = get(&server.url("/"));
            request.headers.push(header.0, header.1);
            send(&client, request).await;
        }
        assert_eq!(server.accepted(), connections, "{reply:?} {header:?}");
    }
}

#[tokio::test]
async fn idle_connection_closed_by_the_server_is_replaced() {
    let (closing, mut closed) = mpsc::unbounded_channel();
    let server = server(move |mut conn| {
        let closing = closing.clone();
        async move {
            conn.request().await;
            conn.send(OK).await;
            drop(conn);
            closing.send(()).unwrap();
        }
    })
    .await;
    let client = client();
    for round in 1..=3 {
        let exchange = send(&client, post(&server.url("/"), "body")).await;
        assert!(!exchange.last().connection.as_ref().unwrap().reused);
        closed.recv().await.unwrap();
        assert_eq!(server.requests().len(), round);
    }
}

/// Nhiều server và proxy gửi 408 rồi mới đóng kết nối rảnh. Nó không phải là câu trả lời cho
/// request kế tiếp.
#[tokio::test]
async fn notice_sent_to_an_idle_connection_is_not_an_answer() {
    let (idle, noticed) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let (is_idle, has_noticed) = (idle.clone(), noticed.clone());
    let handler = move |mut conn: Conn| {
        let (idle, noticed) = (is_idle.clone(), has_noticed.clone());
        async move {
            conn.request().await;
            conn.send(OK).await;
            idle.notified().await;
            conn.send("HTTP/1.1 408 Request Timeout\r\nContent-Length: 0\r\n\r\n")
                .await;
            noticed.notify_one();
            conn.closed().await;
        }
    };
    let identity = issue(Spec::default(), None);
    let plain = server(handler.clone()).await;
    let tls = tls_server(acceptor(&identity, &[]), handler).await;
    let client = client();
    let unverified = with(|o| o.verify_tls = false);
    for url in [plain.url("/"), tls.https("localhost", "/")] {
        for _ in 0..3 {
            let exchange = send_with(&client, get(&url), &unverified).await.unwrap();
            assert_eq!(exchange.response().status, 200, "{url}");
            idle.notify_one();
            noticed.notified().await;
            // Phía client không có sự kiện nào cho biết gói tin đã tới nơi.
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

/// Kết nối đầu trả lời một lần, tới request thứ hai thì gửi last rồi đóng.
async fn dies_on_second_request(last: &'static str) -> Server {
    server(move |mut conn| async move {
        conn.request().await;
        conn.send(OK).await;
        if conn.request().await.is_some() {
            conn.send(if conn.index == 0 { last } else { OK }).await;
        }
    })
    .await
}

#[tokio::test]
async fn one_dead_connection_means_the_others_are_not_tried() {
    // Server khởi động lại thì mọi kết nối rảnh cùng chết. Thử lần lượt từng cái sẽ hết lượt.
    let barrier = Arc::new(Barrier::new(6));
    let server = server(move |mut conn| {
        let barrier = barrier.clone();
        async move {
            conn.request().await;
            if conn.index < 6 {
                barrier.wait().await;
            }
            conn.send(OK).await;
            conn.request().await;
        }
    })
    .await;
    let client = client();
    let sends = (0..6).map(|_| {
        let (client, request) = (client.clone(), get(&server.url("/")));
        tokio::spawn(async move { send(&client, request).await })
    });
    for handle in sends.collect::<Vec<_>>() {
        handle.await.unwrap();
    }
    send(&client, get(&server.url("/"))).await;
    assert_eq!((server.accepted(), server.requests().len()), (7, 8));
}

#[tokio::test]
async fn request_is_never_repeated_once_the_server_has_spoken() {
    for last in [
        "HTTP/1.1 2",
        "HTTP/1.1 100 Continue\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nab",
    ] {
        for method in ["POST", "GET"] {
            let server = dies_on_second_request(last).await;
            let client = client();
            send(&client, get(&server.url("/1"))).await;
            let second = request(method, &server.url("/2"));
            let error = fail(&client, second, &options()).await;
            assert!(matches!(error, HttpError::Closed), "{last:?}: {error:?}");
            assert_eq!(server.requests().len(), 2, "{method} {last:?}");
        }
    }
    // Kết nối mới tinh mà server đóng thì có thể nó đã xử lý rồi: cũng không gửi lại.
    let server = once("").await;
    let error = fail(&client(), post(&server.url("/"), "pay"), &options()).await;
    assert_eq!(error.code(), "ECONNRESET");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn simultaneous_requests_get_their_own_connections() {
    // Không request nào được trả lời cho tới khi cả tám cùng tới nơi.
    let barrier = Arc::new(Barrier::new(8));
    let server = server(move |mut conn| {
        let barrier = barrier.clone();
        async move {
            while conn.request().await.is_some() {
                barrier.wait().await;
                conn.send(OK).await;
            }
        }
    })
    .await;
    let client = client();
    for _ in 0..2 {
        let sends = (0..8).map(|_| {
            let (client, request) = (client.clone(), get(&server.url("/")));
            tokio::spawn(async move { send(&client, request).await })
        });
        for handle in sends.collect::<Vec<_>>() {
            handle.await.unwrap();
        }
        assert_eq!(server.accepted(), 8);
    }
}

#[tokio::test]
async fn pinned_requests_share_one_private_connection() {
    let server = always(OK).await;
    let client = client();
    let pinned = |number| with(|o| o.connection = ConnectionUse::Pinned(number));
    let mut local = vec![];
    for options in [
        pinned(1),
        pinned(1),
        options(),
        pinned(2),
        pinned(1),
        options(),
    ] {
        let exchange = send_with(&client, get(&server.url("/")), &options)
            .await
            .unwrap();
        let first_use =
            !local.contains(&exchange.last().connection.as_ref().unwrap().local.unwrap());
        assert_eq!(
            exchange.last().connection.as_ref().unwrap().reused,
            !first_use
        );
        local.push(exchange.last().connection.as_ref().unwrap().local.unwrap());
    }
    assert_eq!(server.accepted(), 3);
    assert!(local[0] == local[1] && local[0] == local[4]);
    assert_eq!(local[2], local[5]);
    assert!(local[0] != local[2] && local[0] != local[3] && local[2] != local[3]);

    // Gửi cùng lúc thì xếp hàng trên kết nối ghim, không mở thêm.
    let sends = (0..5).map(|_| {
        let (client, request) = (client.clone(), get(&server.url("/")));
        let options = pinned(1);
        tokio::spawn(async move { send_with(&client, request, &options).await.unwrap() })
    });
    for handle in sends.collect::<Vec<_>>() {
        let exchange = handle.await.unwrap();
        assert_eq!(
            exchange.last().connection.as_ref().unwrap().local,
            Some(local[0])
        );
    }
    assert_eq!(server.accepted(), 3);
}

/// Server im lặng, báo khi nhận xong request và khi client đóng kết nối.
async fn silent() -> (Server, Arc<Notify>, Arc<Notify>) {
    let (got, gone) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let (tell_got, tell_gone) = (got.clone(), gone.clone());
    let server = server(move |mut conn| {
        let (got, gone) = (tell_got.clone(), tell_gone.clone());
        async move {
            conn.request().await;
            got.notify_one();
            conn.closed().await;
            gone.notify_one();
        }
    })
    .await;
    (server, got, gone)
}

async fn soon(notify: &Notify) {
    tokio::time::timeout(Duration::from_secs(5), notify.notified())
        .await
        .expect("kết nối không được đóng");
}

#[tokio::test]
async fn dropping_the_future_closes_the_connection() {
    let (server, got, gone) = silent().await;
    let client = client();
    let alive = tokio::runtime::Handle::current()
        .metrics()
        .num_alive_tasks();
    let options = options();
    tokio::select! {
        _ = client.send(get(&server.url("/")), &options) => panic!("server có trả lời đâu"),
        _ = got.notified() => {}
    }
    soon(&gone).await;
    assert!(
        tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks()
            <= alive + 1
    );
}

#[tokio::test]
async fn silence_ends_the_send_and_keeps_what_happened() {
    let (silent, _, gone) = silent().await;
    let target = silent.url("/slow");
    let first = always(format!(
        "HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\n\r\n"
    ))
    .await;
    let limit = Duration::from_millis(200);
    let started = Instant::now();
    let error = send_with(
        &client(),
        get(&first.url("/")),
        &with(|o| o.timeout = Some(limit)),
    )
    .await
    .unwrap_err();
    assert!(started.elapsed() >= limit);
    assert!(matches!(error.error, HttpError::Timeout { limit: l, .. } if l == limit));
    assert_eq!(error.error.code(), "ESOCKETTIMEDOUT");
    assert_eq!(error.to_string(), "server im lặng quá 200 mili giây");
    assert_eq!(error.hops.len(), 2);
    assert_eq!(error.hops[0].response.as_ref().unwrap().status, 302);
    let last = &error.hops[1];
    assert_eq!(last.request.url.path, "/slow");
    assert!(last.response.is_none());
    assert!(last.connection.is_some());
    assert!(
        last.timings.wait > Duration::from_millis(100),
        "{:?}",
        last.timings
    );
    soon(&gone).await;
}

#[tokio::test]
async fn silence_in_the_middle_of_a_body_keeps_the_part_received() {
    let server = server(|mut conn| async move {
        conn.request().await;
        conn.send("HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\npart")
            .await;
        conn.closed().await;
    })
    .await;
    let options = with(|o| o.timeout = Some(Duration::from_millis(150)));
    let error = send_with(&client(), get(&server.url("/")), &options)
        .await
        .unwrap_err();
    assert!(matches!(error.error, HttpError::Timeout { .. }));
    assert_eq!(error.hops[0].response.as_ref().unwrap().body, "part");
}

/// Mỗi khoảng lặng đều ngắn hơn giới hạn, còn cả lần gửi thì lâu hơn nhiều.
#[tokio::test]
async fn a_slow_but_steady_server_is_not_cut_off() {
    const PAUSE: Duration = Duration::from_millis(120);
    let server = server(|mut conn| async move {
        while let Some(request) = conn.request().await {
            tokio::time::sleep(PAUSE).await;
            let hop = match request.line().split(' ').nth(1).unwrap() {
                "/a" => "/b",
                "/b" => "/c",
                _ => {
                    conn.send("HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\n")
                        .await;
                    for _ in 0..4 {
                        tokio::time::sleep(PAUSE).await;
                        conn.send("x").await;
                    }
                    continue;
                }
            };
            conn.send(format!(
                "HTTP/1.1 302 Found\r\nLocation: {hop}\r\nContent-Length: 0\r\n\r\n"
            ))
            .await;
        }
    })
    .await;
    let options = with(|o| o.timeout = Some(Duration::from_millis(400)));
    let started = Instant::now();
    let exchange = send_with(&client(), get(&server.url("/a")), &options)
        .await
        .unwrap();
    assert_eq!(exchange.response().body, "xxxx");
    assert!(started.elapsed() > Duration::from_millis(600));
}

#[tokio::test]
async fn a_long_upload_is_not_silence() {
    let server = server(|mut conn| async move {
        conn.head().await;
        for _ in 0..8 {
            tokio::time::sleep(Duration::from_millis(80)).await;
            conn.take(2 << 20).await;
        }
        conn.send(OK).await;
        conn.closed().await;
    })
    .await;
    let options = with(|o| o.timeout = Some(Duration::from_millis(400)));
    let request = post(&server.url("/"), vec![7; 16 << 20]);
    let started = Instant::now();
    send_with(&client(), request, &options).await.unwrap();
    assert!(started.elapsed() > Duration::from_millis(600));
}

#[tokio::test]
async fn timeout_before_anything_was_sent_says_so() {
    let (mute, _, _) = silent().await;
    let options = with(|o| o.timeout = Some(Duration::from_millis(150)));
    // Nối được TCP nhưng server không bắt tay TLS, nên request chưa hề đi.
    let url = mute.url("/").replace("http:", "https:");
    let error = fail(&client(), get(&url), &options).await;
    assert_eq!(error.code(), "ETIMEDOUT");
    assert_eq!(error.to_string(), "quá 150 mili giây mà chưa kết nối được");
}

#[tokio::test]
async fn phases_add_up_to_less_than_the_total() {
    let server = server(|mut conn| async move {
        conn.request().await;
        tokio::time::sleep(Duration::from_millis(60)).await;
        conn.send("HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nab")
            .await;
        tokio::time::sleep(Duration::from_millis(40)).await;
        conn.send("cd").await;
        conn.closed().await;
    })
    .await;
    let exchange = send(&client(), get(&server.url("/"))).await;
    let t = exchange.last().timings;
    assert!(t.wait >= Duration::from_millis(50), "{t:?}");
    assert!(t.download >= Duration::from_millis(30), "{t:?}");
    assert_eq!((t.dns, t.tls), (None, None));
    let parts = t.tcp.unwrap() + t.send + t.wait + t.download;
    assert!(parts <= t.total, "{t:?}");
    assert!(t.total - parts < Duration::from_millis(30), "{t:?}");
}

#[tokio::test]
async fn refused_connection_names_the_address() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let mut request = get(&format!("http://{addr}/"));
    request.headers.push("Authorization", "s3cret");
    let error = send_with(&client(), request, &options()).await.unwrap_err();
    assert_eq!(error.error.code(), "ECONNREFUSED");
    assert!(!format!("{error} {error:?}").contains("s3cret"));
    assert!(error.to_string().contains(&addr.to_string()), "{error}");
    assert_eq!(
        error.hops.len(),
        1,
        "console vẫn phải thấy request đã định gửi"
    );
    assert!(error.hops[0].response.is_none());
}

#[tokio::test]
async fn unknown_name_is_a_dns_error() {
    // Nhãn dài quá 63 ký tự: hệ điều hành từ chối ngay, không hỏi ra mạng.
    let host = "a".repeat(70) + ".test";
    let error = fail(&client(), get(&format!("http://{host}/")), &options()).await;
    assert!(
        matches!(&error, HttpError::Dns { host: h, .. } if *h == host),
        "{error:?}"
    );
    assert_eq!(error.code(), "ENOTFOUND");
}

#[tokio::test]
async fn localhost_tries_both_families() {
    let v4 = server_on("127.0.0.1:0", |mut conn| async move {
        conn.request().await;
        conn.send("HTTP/1.1 200 OK\r\n\r\nv4").await;
    })
    .await;
    let v6 = server_on("[::1]:0", |mut conn| async move {
        conn.request().await;
        conn.send("HTTP/1.1 200 OK\r\n\r\nv6").await;
    })
    .await;
    for (server, host, body) in [
        (&v4, "localhost", "v4"),
        (&v4, "app.LOCALHOST", "v4"),
        (&v6, "localhost", "v6"),
        (&v6, "[::1]", "v6"),
    ] {
        let url = format!("http://{host}:{}/", server.addr.port());
        let exchange = send(&client(), get(&url)).await;
        assert_eq!(exchange.response().body, body, "{url}");
        assert_eq!(exchange.last().timings.dns, None);
        let sent = server.requests().pop().unwrap();
        assert_eq!(
            sent.header("host").unwrap(),
            format!("{host}:{}", server.addr.port())
        );
    }
}

#[tokio::test]
async fn overrides_replace_dns_and_are_tried_in_order() {
    let server = always(OK).await;
    let rule = |address: IpAddr| ResolveOverride {
        host: "api.test".into(),
        port: None,
        address,
    };
    let client = Client::new(ClientConfig {
        // Không ai nghe ở ::1 trên cổng này nên phải chuyển sang địa chỉ sau.
        resolve: vec![
            rule(Ipv6Addr::LOCALHOST.into()),
            rule(Ipv4Addr::LOCALHOST.into()),
        ],
        ..ClientConfig::default()
    })
    .unwrap();
    let port = server.addr.port();
    let exchange = send(&client, get(&format!("http://API.test:{port}/"))).await;
    assert_eq!(
        exchange.last().connection.as_ref().unwrap().remote,
        Some(server.addr)
    );
    assert_eq!(
        server.requests()[0].header("host").unwrap(),
        format!("API.test:{port}")
    );
    // Khác chữ hoa thường vẫn là cùng một server.
    send(&client, get(&format!("http://api.test:{port}/"))).await;
    assert_eq!(server.accepted(), 1);
}

#[tokio::test]
async fn unread_body_costs_the_connection() {
    let server = always("HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n0123456789").await;
    let client = client();
    let small = with(|o| o.max_body = Some(3));
    let error = fail(&client, get(&server.url("/")), &small).await;
    assert!(matches!(error, HttpError::BodyTooLarge { limit: 3 }));
    let exchange = send(&client, get(&server.url("/"))).await;
    assert_eq!(exchange.response().body, "0123456789");
    assert_eq!(server.accepted(), 2);
}
