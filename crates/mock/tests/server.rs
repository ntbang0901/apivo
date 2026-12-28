//! A mock listening for real on a port.

mod support;

use std::time::{Duration, Instant};

use s1post_mock::{CallKind, PortChoice, running};
use s1post_store::{FaultEnd, MockFaults, MockScenario};
use support::{Shop, example, header, request, send, start};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

fn shop() -> Shop {
    let mut saved = example("ok", 200, "xin chào");
    saved.response.headers = vec![header("X-Name", "Đơn hàng")];
    Shop::new(vec![
        request("GET", "/a", vec![saved, example("het", 409, "hết hàng")]),
        request("POST", "/b", vec![example("tao", 201, "{{$body 'x'}}")]),
    ])
}

fn scenario(name: &str, faults: MockFaults) -> MockScenario {
    MockScenario {
        name: name.into(),
        faults,
        ..MockScenario::default()
    }
}

fn with_faults(faults: MockFaults) -> Shop {
    let mut shop = shop();
    shop.set(|mock| mock.scenarios.push(scenario("loi", faults)));
    shop
}

fn status(answer: &str) -> &str {
    answer.split(' ').nth(1).unwrap_or("")
}

#[tokio::test(flavor = "multi_thread")]
async fn answers_over_http_with_cors_and_a_header_naming_the_call() {
    let (live, heard) = start(shop().plan(), PortChoice::Any).await;
    let port = live.port();
    let answer = send(port, "GET /a", &[("Origin", "http://localhost:3000")], "").await;
    assert_eq!(status(&answer), "200", "{answer}");
    assert!(answer.ends_with("xin chào"), "{answer}");
    let lower = answer.to_lowercase();
    assert!(
        lower.contains("access-control-allow-origin: http://localhost:3000"),
        "{answer}"
    );
    assert!(
        answer.to_lowercase().contains("x-s1post-mock: 7-1"),
        "{answer}"
    );
    assert!(answer.contains("Đơn hàng"), "{answer}");

    let preflight = send(
        port,
        "OPTIONS /a",
        &[
            ("Origin", "http://x.test"),
            ("Access-Control-Request-Method", "PUT"),
            ("Access-Control-Request-Headers", "authorization"),
        ],
        "",
    )
    .await;
    assert_eq!(status(&preflight), "204", "{preflight}");
    assert!(
        preflight
            .to_lowercase()
            .contains("access-control-allow-headers: authorization")
    );

    let kinds: Vec<_> = heard
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|call| call.kind)
        .collect();
    assert_eq!(kinds, [CallKind::Call, CallKind::System]);
    live.stop().await;
    assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_log_hides_what_the_mask_hides() {
    let (live, heard) = start(shop().plan(), PortChoice::Any).await;
    send(
        live.port(),
        "POST /b?k=kín",
        &[("Authorization", "Bearer abc")],
        r#"{"x":"số kín"}"#,
    )
    .await;
    let call = heard.0.lock().unwrap()[0].clone();
    let all = serde_json::to_string(&call).unwrap();
    assert!(!all.contains("kín") && !all.contains("Bearer abc"), "{all}");
    assert_eq!(call.status, 201);
    assert_eq!(call.detail.unwrap().response.body, "số ••••");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_busy_port_moves_the_mock_and_names_the_holder() {
    let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let wanted = taken.local_addr().unwrap().port();
    let (live, _) = start(shop().plan(), PortChoice::Wanted(wanted)).await;
    assert_ne!(live.port(), wanted);
    let busy = live.busy().unwrap();
    assert_eq!(busy.port, wanted);
    if cfg!(target_os = "macos") {
        let holder = busy.holder.clone().unwrap();
        assert!(holder.contains(&std::process::id().to_string()), "{holder}");
    }
    live.stop().await;
}

/// A server under development often listens on every address. If the mock could open the same port on `127.0.0.1`
/// alone, calls to that server would silently go to the mock.
#[tokio::test(flavor = "multi_thread")]
async fn a_port_held_on_every_address_is_busy_too() {
    for everywhere in ["0.0.0.0:0", "[::]:0"] {
        let taken = std::net::TcpListener::bind(everywhere).unwrap();
        let wanted = taken.local_addr().unwrap().port();
        let (live, _) = start(shop().plan(), PortChoice::Wanted(wanted)).await;
        assert_ne!(live.port(), wanted, "{everywhere}");
        assert_eq!(live.busy().unwrap().port, wanted, "{everywhere}");
        live.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_just_released_by_a_mock_can_be_used_again() {
    let (live, _) = start(shop().plan(), PortChoice::Any).await;
    let port = live.port();
    send(port, "GET /a", &[], "").await;
    live.stop().await;
    let (again, _) = start(shop().plan(), PortChoice::Wanted(port)).await;
    assert_eq!(again.port(), port, "{:?}", again.busy());
    again.stop().await;
}

/// A form with an attached file cannot be read as text, but its text fields may still be secrets.
#[tokio::test(flavor = "multi_thread")]
async fn secrets_beside_a_file_are_hidden_too() {
    let (live, heard) = start(shop().plan(), PortChoice::Any).await;
    let mut body = b"--XX\r\nmat-khau=k\xc3\xadn\r\n".to_vec();
    body.extend([0xff, 0xd8, 0xff, 0x00, 0x10]);
    let mut stream = TcpStream::connect(("127.0.0.1", live.port()))
        .await
        .unwrap();
    let head = format!(
        "POST /b HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(&body).await.unwrap();
    stream.read_to_end(&mut vec![]).await.unwrap();
    let request = heard.0.lock().unwrap()[0].clone().detail.unwrap().request;
    assert!(request.base64);
    let kept = {
        use base64::{Engine, engine::general_purpose::STANDARD};
        STANDARD.decode(&request.body).unwrap()
    };
    let shown = String::from_utf8_lossy(&kept);
    assert!(
        shown.contains("mat-khau=••••") && !shown.contains("kín"),
        "{shown}"
    );
    assert!(kept.ends_with(&[0xff, 0xd8, 0xff, 0x00, 0x10]));
    live.stop().await;
}

/// Reading a whole body of tens of MB to find secrets would make the caller wait for the logging.
#[tokio::test(flavor = "multi_thread")]
async fn a_long_body_is_masked_only_as_far_as_it_is_kept() {
    let long = format!("{}kín{}", "ă".repeat(100_000), "b".repeat(3 << 20));
    let shop = Shop::new(vec![request(
        "GET",
        "/dai",
        vec![example("dai", 200, &long)],
    )]);
    let (live, heard) = start(shop.plan(), PortChoice::Any).await;
    let answer = send(live.port(), "GET /dai", &[], "").await;
    assert!(answer.ends_with(&"b".repeat(3 << 20)));
    let detail = heard.0.lock().unwrap()[0].clone().detail.unwrap();
    let kept = detail.response.body;
    assert!(detail.response.cut && kept.contains("••••") && !kept.contains("kín"));
    assert_eq!(kept.len(), s1post_mock::KEPT_BODY);
    assert!(heard.1.load(std::sync::atomic::Ordering::Relaxed) < 1 << 20);
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_plan_takes_over_without_closing_the_port() {
    let mut shop = shop();
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    assert_eq!(status(&send(live.port(), "GET /c", &[], "").await), "404");
    let inside = s1post_store::Place {
        parent: Some(shop.collection.clone()),
        index: None,
    };
    let added = request("GET", "/c", vec![example("moi", 202, "mới")]);
    shop.workspace
        .add(s1post_store::Doc::Request(Box::new(added)), &inside)
        .unwrap();
    live.swap(shop.plan());
    assert_eq!(status(&send(live.port(), "GET /c", &[], "").await), "202");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_calls_fail_then_answer_normally() {
    let shop = with_faults(MockFaults {
        fail_first: Some(2),
        ..MockFaults::default()
    });
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    let port = live.port();
    live.use_scenario("loi", None);
    let mut seen = vec![];
    for _ in 0..3 {
        seen.push(status(&send(port, "GET /a", &[], "").await).to_owned());
    }
    assert_eq!(seen, ["503", "503", "200"]);
    // Switching scenario restarts the counts, and a header picks the scenario for one call.
    live.use_scenario("default", None);
    assert_eq!(status(&send(port, "GET /a", &[], "").await), "200");
    let one = send(port, "GET /a", &[("x-mock-scenario", "loi")], "").await;
    assert_eq!(status(&one), "503");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_example_with_the_fault_status_is_used() {
    let shop = with_faults(MockFaults {
        status: Some(409),
        ..MockFaults::default()
    });
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    live.use_scenario("loi", None);
    let answer = send(live.port(), "GET /a", &[], "").await;
    assert!(
        status(&answer) == "409" && answer.ends_with("hết hàng"),
        "{answer}"
    );
    let made_up = send(live.port(), "POST /b", &[], "").await;
    assert!(made_up.contains("mockFaultError"), "{made_up}");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn too_many_calls_are_refused_and_delays_apply_to_the_rest() {
    let shop = with_faults(MockFaults {
        per_minute: Some(2),
        delay_ms: Some(150),
        only: vec!["GET /*".into()],
        ..MockFaults::default()
    });
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    live.use_scenario("loi", None);
    let port = live.port();
    let started = Instant::now();
    send(port, "GET /a", &[], "").await;
    assert!(started.elapsed() >= Duration::from_millis(150));
    send(port, "GET /a", &[], "").await;
    let refused = send(port, "GET /a", &[], "").await;
    assert_eq!(status(&refused), "429", "{refused}");
    assert!(refused.to_lowercase().contains("retry-after:"), "{refused}");
    // `only` does not include POST.
    let started = Instant::now();
    assert_eq!(status(&send(port, "POST /b", &[], "").await), "201");
    assert!(started.elapsed() < Duration::from_millis(150));
    let started = Instant::now();
    send(port, "POST /b", &[("x-mock-response-delay", "200")], "").await;
    assert!(started.elapsed() >= Duration::from_millis(200));
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connections_can_be_closed_cut_or_left_hanging() {
    for end in [FaultEnd::Close, FaultEnd::Cut] {
        let shop = with_faults(MockFaults {
            end: Some(end),
            ..MockFaults::default()
        });
        let (live, _) = start(shop.plan(), PortChoice::Any).await;
        live.use_scenario("loi", None);
        let answer = send(live.port(), "GET /a", &[], "").await;
        match end {
            FaultEnd::Close => assert_eq!(answer, ""),
            _ => {
                assert!(
                    answer.to_lowercase().contains("content-length: 9"),
                    "{answer}"
                );
                let body = answer.split("\r\n\r\n").nth(1).unwrap();
                assert!(!body.is_empty() && !"xin chào".eq(body), "{body:?}");
            }
        }
        live.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_does_not_wait_for_calls_left_hanging() {
    let shop = with_faults(MockFaults {
        end: Some(FaultEnd::Hang),
        ..MockFaults::default()
    });
    let (live, heard) = start(shop.plan(), PortChoice::Any).await;
    live.use_scenario("loi", None);
    let mut stream = TcpStream::connect(("127.0.0.1", live.port()))
        .await
        .unwrap();
    stream
        .write_all(b"GET /a HTTP/1.1\r\nHost: x\r\n\r\n")
        .await
        .unwrap();
    let mut byte = [0];
    let waiting = tokio::time::timeout(Duration::from_millis(200), stream.read(&mut byte)).await;
    assert!(waiting.is_err(), "there must be no answer");
    assert_eq!(heard.0.lock().unwrap()[0].status, 0);
    let started = Instant::now();
    live.stop().await;
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(stream.read(&mut byte).await.unwrap_or(0), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_caller_who_gives_up_on_a_hanging_call_is_let_go() {
    let shop = with_faults(MockFaults {
        end: Some(FaultEnd::Hang),
        ..MockFaults::default()
    });
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    live.use_scenario("loi", None);
    let mut stream = TcpStream::connect(("127.0.0.1", live.port()))
        .await
        .unwrap();
    stream
        .write_all(b"GET /a HTTP/1.1\r\nHost: x\r\n\r\n")
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    // The caller timed out and closed its sending side: the mock must drop the connection, not keep it until stopping.
    stream.shutdown().await.unwrap();
    let mut answer = vec![];
    let closed = stream.read_to_end(&mut answer);
    let closed = tokio::time::timeout(Duration::from_secs(5), closed).await;
    assert!(
        closed.is_ok(),
        "the mock still holds an abandoned connection"
    );
    assert!(answer.is_empty(), "{answer:?}");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_too_large_to_read_is_mentioned_in_the_log() {
    let (live, heard) = start(shop().plan(), PortChoice::Any).await;
    let large = "a".repeat((32 << 20) + 1);
    send(live.port(), "POST /b", &[], &large).await;
    let call = heard.0.lock().unwrap()[0].clone();
    let notes = call.detail.unwrap().notes;
    assert!(notes.iter().any(|note| note.contains("32 MB")), "{notes:?}");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mock_too_busy_to_answer_a_ping_stays_listed() {
    // A port that accepts connections but has not answered, like a mock on an overloaded machine.
    let slow = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let entry = running::Running {
        mock: "m".into(),
        name: "Chậm".into(),
        workspace: data.path().to_owned(),
        port: slow.local_addr().unwrap().port(),
        token: "chia-khoa-thu".into(),
        pid: std::process::id(),
        command: false,
        started: None,
    };
    let listed = running::list_in(data.path(), &entry).unwrap();
    assert!(running::all(data.path()).await.is_empty());
    let file = data.path().join(format!("running/{}.json", entry.port));
    assert!(
        file.exists(),
        "a live mock must not be removed from the register"
    );
    drop(listed);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hundred_callers_at_once_are_all_answered() {
    let (live, _) = start(shop().plan(), PortChoice::Any).await;
    let port = live.port();
    let calls: Vec<_> = (0..100)
        .map(|_| tokio::spawn(async move { send(port, "GET /a", &[], "").await }))
        .collect();
    for call in calls {
        assert_eq!(status(&call.await.unwrap()), "200");
    }
    assert_eq!(live.calls(), 100);
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn other_programs_find_running_mocks_and_dead_entries_are_dropped() {
    let shop = shop();
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    let data = tempfile::tempdir().unwrap();
    let entry = running::Running {
        mock: shop.mock.clone(),
        name: "Cửa hàng".into(),
        workspace: shop.workspace.root().to_owned(),
        port: live.port(),
        token: "chia-khoa-thu".into(),
        pid: std::process::id(),
        command: false,
        started: None,
    };
    let listed = running::list_in(data.path(), &entry).unwrap();
    let dead = running::Running {
        port: 1,
        ..entry.clone()
    };
    std::mem::forget(running::list_in(data.path(), &dead).unwrap());
    assert_eq!(
        running::all(data.path()).await,
        std::slice::from_ref(&entry)
    );
    assert!(!data.path().join("running/1.json").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = data.path().join(format!("running/{}.json", entry.port));
        let mode = std::fs::metadata(file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    // Without the token a reserved address is like an unknown one.
    assert_eq!(
        status(&send(live.port(), "GET /__s1post/ping", &[], "").await),
        "404"
    );
    assert!(running::ask_to_stop(&entry).await);
    drop(listed);
    assert!(running::all(data.path()).await.is_empty());
    live.stop().await;
}

/// The values of every header with this name.
fn values<'a>(answer: &'a str, wanted: &str) -> Vec<&'a str> {
    let head = answer.split("\r\n\r\n").next().unwrap_or("");
    head.lines()
        .filter_map(|line| line.split_once(": "))
        .filter(|(name, _)| name.eq_ignore_ascii_case(wanted))
        .map(|(_, value)| value)
        .collect()
}

/// Examples saved from a real server carry that server's CORS headers. A browser refuses an answer with two
/// allowed origins, and for a call with cookies `*` exposes no header.
#[tokio::test(flavor = "multi_thread")]
async fn recorded_cors_headers_do_not_fight_with_the_mocks_own() {
    let mut saved = example("ok", 200, "{}");
    saved.response.headers = vec![
        header("Access-Control-Allow-Origin", "https://that.example"),
        header("access-control-allow-credentials", "false"),
        header("Access-Control-Expose-Headers", "ETag"),
        header("X-Total", "3"),
    ];
    let mut shop = Shop::new(vec![request("GET", "/a", vec![saved])]);
    let origin = [("Origin", "http://toi.test")];

    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    let answer = send(live.port(), "GET /a", &origin, "").await;
    assert_eq!(
        values(&answer, "Access-Control-Allow-Origin"),
        ["http://toi.test"]
    );
    assert_eq!(
        values(&answer, "Access-Control-Allow-Credentials"),
        ["true"]
    );
    let exposed = values(&answer, "Access-Control-Expose-Headers").join(", ");
    for name in ["x-total", "x-s1post-mock", "content-type"] {
        assert!(exposed.to_lowercase().contains(name), "{exposed}");
    }
    live.stop().await;

    // With CORS off the mock returns whatever the example says.
    shop.set(|mock| mock.cors = false);
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    let answer = send(live.port(), "GET /a", &origin, "").await;
    assert_eq!(
        values(&answer, "Access-Control-Allow-Origin"),
        ["https://that.example"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn faults_are_limited_by_the_address_as_it_is_written() {
    let mut shop = Shop::new(vec![request(
        "GET",
        "/đơn hàng/:id",
        vec![example("ok", 200, "x")],
    )]);
    shop.set(|mock| {
        let faults = MockFaults {
            status: Some(503),
            only: vec!["GET /đơn hàng/*".into()],
            ..MockFaults::default()
        };
        mock.scenarios.push(scenario("loi", faults));
    });
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    live.use_scenario("loi", None);
    let answer = send(live.port(), "GET /%C4%91%C6%A1n%20h%C3%A0ng/1", &[], "").await;
    assert_eq!(status(&answer), "503", "{answer}");
}

/// A hand-edited file may hold any number, and statuses under 200 cannot be returned.
#[tokio::test(flavor = "multi_thread")]
async fn a_fault_status_that_cannot_be_sent_is_explained() {
    let shop = with_faults(MockFaults {
        status: Some(42),
        ..MockFaults::default()
    });
    let (live, heard) = start(shop.plan(), PortChoice::Any).await;
    live.use_scenario("loi", None);
    let answer = send(live.port(), "GET /a", &[], "").await;
    assert_eq!(status(&answer), "500", "{answer}");
    assert!(answer.contains("status 42"), "{answer}");
    assert_eq!(heard.0.lock().unwrap()[0].status, 500);
}
