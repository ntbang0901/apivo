//! A mock answering with code, listening for real on a port.

mod support;

use std::{
    fs,
    time::{Duration, Instant},
};

use s1post_mock::{CallKind, Live, PortChoice};
use s1post_store::{BodyDoc, BodyKind, Field, MockAnswers, MockFaults, MockScenario, RequestDoc};
use support::{Shop, example, request, send, start};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

fn coded(requests: Vec<RequestDoc>, code: &str) -> Shop {
    let mut shop = Shop::new(requests);
    shop.set(|mock| {
        mock.answers = MockAnswers::Code;
        mock.scenarios[0].code = Some(code.into());
    });
    shop
}

fn status(answer: &str) -> &str {
    answer.split(' ').nth(1).unwrap_or("")
}

fn body(answer: &str) -> &str {
    answer.split_once("\r\n\r\n").map_or("", |(_, body)| body)
}

async fn get(live: &Live, line: &str) -> String {
    body(&send(live.port(), line, &[], "").await).to_owned()
}

/// Waits until `check` is true, so the test does not depend on the machine's speed.
async fn until(mut check: impl FnMut() -> bool) {
    let started = Instant::now();
    while !check() {
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "waited too long"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

const COUNTER: &str = "require('http').createServer(async (req, res) => {
  if (req.url === '/boom') null.x;
  console.log('gọi', req.url);
  res.end(String(await pm.state.increment('n')));
}).listen(process.env.PORT);";

#[tokio::test(flavor = "multi_thread")]
async fn code_answers_keeps_state_and_logs_what_it_prints() {
    let (live, heard) = start(coded(vec![], COUNTER).plan(), PortChoice::Any).await;
    assert_eq!(get(&live, "GET /a").await, "1");
    assert_eq!(get(&live, "GET /a").await, "2");
    let failed = send(live.port(), "GET /boom", &[], "").await;
    assert_eq!(status(&failed), "500", "{failed}");
    assert!(body(&failed).contains(r#""at":"default.js:2:"#), "{failed}");
    let calls = heard.0.lock().unwrap().clone();
    let printed: Vec<_> = calls
        .iter()
        .filter(|row| row.kind == CallKind::Script && row.method == "log")
        .collect();
    let answered: Vec<_> = calls
        .iter()
        .filter(|row| row.kind == CallKind::Call)
        .collect();
    assert_eq!(printed[0].note.as_deref(), Some("gọi /a"));
    assert_eq!(printed[0].call, Some(answered[0].seq));
    assert_eq!(answered[2].status, 500);
    assert!(
        answered[2]
            .note
            .as_deref()
            .unwrap()
            .contains("default.js:2:")
    );
    let state = live.state().unwrap().snapshot();
    assert_eq!(state[""]["n"], 2);
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sessions_keep_their_own_state() {
    let mut shop = coded(vec![], COUNTER);
    shop.set(|mock| mock.sessions = true);
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    let first = send(live.port(), "GET /a", &[], "").await;
    let cookie = first
        .lines()
        .find_map(|line| line.strip_prefix("set-cookie: "))
        .unwrap();
    assert!(cookie.starts_with("pm_mock_session=") && cookie.ends_with("; Path=/; HttpOnly"));
    let cookie = cookie.split(';').next().unwrap();
    let again = send(live.port(), "GET /a", &[("Cookie", cookie)], "").await;
    assert_eq!(body(&again), "2");
    assert!(!again.contains("set-cookie"), "{again}");
    let other = send(live.port(), "GET /a", &[("x-mock-session", "khác")], "").await;
    assert_eq!(body(&other), "1");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn scenarios_pick_their_own_file_and_faults_skip_the_code() {
    let mut shop = coded(vec![], "module.exports = () => ({ body: 'thường' });");
    shop.set(|mock| {
        mock.scenarios.push(MockScenario {
            name: "het-hang".into(),
            code: Some("module.exports = () => ({ status: 409, body: 'hết' });".into()),
            ..MockScenario::default()
        });
        mock.scenarios.push(MockScenario {
            name: "loi".into(),
            code: Some("throw new Error('không chạy tới')".into()),
            faults: MockFaults {
                status: Some(503),
                ..MockFaults::default()
            },
            ..MockScenario::default()
        });
    });
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    assert_eq!(get(&live, "GET /").await, "thường");
    let other = send(live.port(), "GET /", &[("x-mock-scenario", "het-hang")], "").await;
    assert_eq!((status(&other), body(&other)), ("409", "hết"));
    let fault = send(live.port(), "GET /", &[("x-mock-scenario", "loi")], "").await;
    assert_eq!(status(&fault), "503", "{fault}");
    assert!(body(&fault).contains("mockFaultError"), "{fault}");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_code_replaces_the_running_one_only_when_it_starts() {
    let mut shop = coded(vec![], COUNTER);
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    assert_eq!(get(&live, "GET /a").await, "1");
    shop.set(|mock| mock.scenarios[0].code = Some("module.exports = (".into()));
    live.swap(shop.plan());
    until(|| live.code_problem().is_some()).await;
    let problem = live.code_problem().unwrap();
    assert_eq!(problem.scenario, "default");
    assert!(
        problem
            .at
            .as_deref()
            .is_some_and(|at| at.starts_with("default.js:")),
        "{problem:?}"
    );
    assert_eq!(
        get(&live, "GET /a").await,
        "2",
        "the old version still answers"
    );

    // Editing the file outside the app is picked up too.
    let root = shop.workspace.root().join("mocks/cua-hang");
    fs::write(
        root.join("default.js"),
        "const more = require('./lib/more'); module.exports = async () => ({ body: more(await pm.state.get('n')) });",
    )
    .unwrap();
    fs::create_dir_all(root.join("lib")).unwrap();
    fs::write(
        root.join("lib/more.js"),
        "module.exports = (n) => 'n=' + n;",
    )
    .unwrap();
    shop.workspace.reload().unwrap();
    live.swap(shop.plan());
    until(|| live.code_problem().is_none()).await;
    until(|| true).await;
    let started = Instant::now();
    while get(&live, "GET /a").await != "n=2" {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the new version did not arrive"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn endless_code_is_cut_off_and_state_stays() {
    let code = "module.exports = async (req) => {
      if (req.url === '/loop') for (;;);
      return { body: String(await pm.state.increment('n')) };
    };";
    let (live, heard) = start(coded(vec![], code).plan(), PortChoice::Any).await;
    assert_eq!(get(&live, "GET /").await, "1");
    let started = Instant::now();
    let stuck = send(live.port(), "GET /loop", &[], "").await;
    assert_eq!(status(&stuck), "503", "{stuck}");
    assert!(
        body(&stuck)
            .contains("the code ran for more than 10 seconds without stopping in default.js")
    );
    assert!(
        started.elapsed() < Duration::from_secs(14),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(get(&live, "GET /").await, "2");
    assert!(heard.0.lock().unwrap().iter().any(|row| {
        row.kind == CallKind::Script
            && row
                .note
                .as_deref()
                .is_some_and(|note| note.contains("10 seconds"))
    }));
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn many_calls_can_wait_at_once_and_writes_stream() {
    let code = "module.exports = (req, res) => {
      if (req.url === '/events') {
        res.writeHead(200, { 'Content-Type': 'text/event-stream' });
        let n = 0;
        const timer = setInterval(() => {
          res.write(`data: ${++n}\\n\\n`);
          if (n === 3) { clearInterval(timer); res.end(); }
        }, 10);
        return;
      }
      setTimeout(() => res.end(req.query.i), 500);
    };";
    let (live, _) = start(coded(vec![], code).plan(), PortChoice::Any).await;
    let port = live.port();
    let started = Instant::now();
    let waiting: Vec<_> = (0..100)
        .map(|i| {
            tokio::spawn(async move {
                let answer = send(port, &format!("GET /?i={i}"), &[], "").await;
                assert_eq!(body(&answer), i.to_string(), "{answer}");
            })
        })
        .collect();
    for one in waiting {
        one.await.unwrap();
    }
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    let events = send(port, "GET /events", &[], "").await;
    assert!(events.contains("text/event-stream"), "{events}");
    for n in 1..=3 {
        assert!(events.contains(&format!("data: {n}")), "{events}");
    }
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_large_body_is_only_read_on_request() {
    let code = "module.exports = (req, res) => {
      let size = 0;
      req.on('data', (chunk) => { size += chunk.length; });
      req.on('end', () => res.end(`${typeof req.body} ${size}`));
    };";
    let mut shop = coded(vec![], code);
    shop.set(|mock| mock.max_body = Some("1kb".into()));
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    let small = send(live.port(), "POST /", &[], "abc").await;
    assert_eq!(body(&small), "string 3");
    let large = send(live.port(), "POST /", &[], &"x".repeat(3000)).await;
    assert_eq!(body(&large), "undefined 3000");
    live.stop().await;
}

fn saved(method: &str, url: &str, json: &str, id_name: &str) -> RequestDoc {
    let mut one = request(method, url, vec![]);
    one.name = id_name.into();
    if !json.is_empty() {
        one.body = BodyDoc {
            kind: BodyKind::Json,
            text: json.into(),
            ..BodyDoc::default()
        };
    }
    one
}

/// Each row is one rule of `matchRequest`: the saved request, the incoming call, whether they match.
#[tokio::test(flavor = "multi_thread")]
async fn match_request_follows_each_rule() {
    let cases: &[(RequestDoc, &str, &str, bool)] = &[
        // Method and path.
        (saved("GET", "/a/b", "", "c0"), "GET /a/b", "", true),
        (saved("GET", "/a/b", "", "c1"), "POST /a/b", "", false),
        (saved("GET", "/a/b", "", "c2"), "GET /a/B", "", false),
        (saved("GET", "/a/b/", "", "c3"), "GET /a/b", "", true),
        (saved("GET", "/a/b", "", "c4"), "GET /a/b/", "", true),
        (
            saved("GET", "/a/:id", "", "c5"),
            "GET /a/anything",
            "",
            true,
        ),
        (saved("GET", "/a/:id", "", "c6"), "GET /a/1/2", "", false),
        (
            saved("GET", "/a/{{unknown}}", "", "c7"),
            "GET /a/x",
            "",
            true,
        ),
        (saved("GET", "/a/{{known}}", "", "c8"), "GET /a/7", "", true),
        (
            saved("GET", "/a/{{known}}", "", "c9"),
            "GET /a/8",
            "",
            false,
        ),
        (saved("GET", "/v{{n}}", "", "c10"), "GET /v2", "", true),
        (saved("GET", "/v{{n}}", "", "c11"), "GET /v", "", false),
        (
            saved("GET", "{{baseUrl}}/users", "", "c12"),
            "GET /users",
            "",
            true,
        ),
        (
            saved("GET", "{{baseUrl}}/users", "", "c13"),
            "GET /v2/users",
            "",
            true,
        ),
        (
            saved("GET", "https://api.test/users", "", "c14"),
            "GET /users",
            "",
            true,
        ),
        // Query.
        (saved("GET", "/q", "", "q0"), "GET /q?x=1", "", true),
        (
            saved("GET", "/q?a=1", "", "q1"),
            "GET /q?a=1&extra=2",
            "",
            true,
        ),
        (saved("GET", "/q?a=1", "", "q2"), "GET /q", "", false),
        (saved("GET", "/q?a=1", "", "q3"), "GET /q?A=1", "", false),
        (
            saved("GET", "/q?a=hai+chữ", "", "q4"),
            "GET /q?a=hai%20ch%E1%BB%AF",
            "",
            true,
        ),
        (
            saved("GET", "/q?a={{unknown}}", "", "q5"),
            "GET /q?a=z",
            "",
            true,
        ),
        (
            saved("GET", "/q?a={{unknown}}", "", "q6"),
            "GET /q?a=",
            "",
            false,
        ),
        (
            saved("GET", "/q?a=v{{unknown}}", "", "q7"),
            "GET /q?a=v",
            "",
            false,
        ),
        (saved("GET", "/q?a=2", "", "q8"), "GET /q?a=1&a=2", "", true),
        // Body.
        (saved("POST", "/j", "", "b0"), "POST /j", "bất kỳ", true),
        (
            saved("POST", "/j", r#"{"a":1}"#, "b1"),
            "POST /j",
            r#"{"a":1}"#,
            true,
        ),
        (
            saved("POST", "/j", r#"{"a":1}"#, "b2"),
            "POST /j",
            r#"{"a":"1"}"#,
            false,
        ),
        (
            saved("POST", "/j", r#"{"a":1}"#, "b3"),
            "POST /j",
            r#"{"a":1,"b":2}"#,
            false,
        ),
        (
            saved("POST", "/j", r#"{"a":[1,2]}"#, "b4"),
            "POST /j",
            r#"{"a":[2,1]}"#,
            false,
        ),
        (
            saved("POST", "/j", r#"{"a":"{{unknown}}"}"#, "b5"),
            "POST /j",
            r#"{"a":""}"#,
            true,
        ),
        (
            saved("POST", "/j", r#"{"a":"{{unknown}}"}"#, "b6"),
            "POST /j",
            r#"{"a":null}"#,
            true,
        ),
        (
            saved("POST", "/j", r#"{"a":{{unknown}}}"#, "b7"),
            "POST /j",
            r#"{"a":[1]}"#,
            true,
        ),
        (
            saved("POST", "/j", r#"{"a":"{{known}}"}"#, "b8"),
            "POST /j",
            r#"{"a":"8"}"#,
            false,
        ),
        (
            saved("POST", "/j", r#"{"a":"{{unknown}}"}"#, "b9"),
            "POST /j",
            "",
            true,
        ),
        (
            saved("POST", "/j", r#"{"a":1}"#, "b10"),
            "POST /j",
            "",
            false,
        ),
        (saved("POST", "/j", "{}", "b11"), "POST /j", "{}", true),
        (
            saved("POST", "/j", "{}", "b12"),
            "POST /j",
            r#"{"a":1}"#,
            false,
        ),
    ];
    let requests = cases.iter().map(|case| case.0.clone()).collect();
    let code = "module.exports = (req) => ({ body: String(pm.mock.matchRequest('Cửa hàng/' + req.headers['x-ref'], req)) });";
    let shop = coded(requests, code).variables(&[("known", "7"), ("baseUrl", "http://x.test/v2")]);
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    for (saved, line, sent, wanted) in cases {
        let answer = send(live.port(), line, &[("x-ref", &saved.name)], sent).await;
        assert_eq!(
            body(&answer),
            wanted.to_string(),
            "{}: {line} {sent} -> {answer}",
            saved.name
        );
    }
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_example_is_sent_and_a_wrong_name_fails() {
    let mut ok = example("ok", 201, "{\"id\":\"{{$body 'id'}}\"}");
    ok.response.headers = vec![Field::new("X-A", "1"), Field::new("X-B", "2")];
    let mut third = example("thu-ba-va-id-dai", 418, "");
    third.name = "ca #2/3".into();
    let saved = vec![ok, example("het", 409, "hết"), third];
    let requests = vec![request("POST", "/d", saved)];
    let code = "module.exports = (req, res) => {
      res.setHeader('X-B', 'code');
      const ref = req.headers['x-ref'];
      pm.mock.sendExample(ref.startsWith('%') ? decodeURIComponent(ref) : ref, res);
    };";
    let shop = coded(requests, code);
    let root = shop.workspace.get(&shop.collection).unwrap();
    let request_id = root.children[0].clone();
    let (live, heard) = start(shop.plan(), PortChoice::Any).await;
    let port = live.port();
    let named = send(
        port,
        "POST /d",
        &[("x-ref", "Cửa hàng/POST /d/ok")],
        r#"{"id":"9"}"#,
    )
    .await;
    assert_eq!(
        (status(&named), body(&named)),
        ("201", r#"{"id":"9"}"#),
        "{named}"
    );
    let lower = named.to_lowercase();
    assert!(lower.contains("x-a: 1") && lower.contains("x-b: code") && !lower.contains("x-b: 2"));
    let by_id = send(port, "POST /d", &[("x-ref", "het")], "").await;
    assert_eq!(status(&by_id), "409", "{by_id}");
    // The form the "Insert" button writes. Renaming the request later keeps working, and names with # or / are fine.
    let id: String = request_id.chars().take(8).collect();
    for (name, wanted) in [
        (format!("POST /d #{id}/ok"), "201"),
        (format!("POST /d #{id}/het"), "409"),
        (format!("tên cũ #{id}/het"), "409"),
        (format!("tên cũ #2 #{id}/ca #2/3"), "418"),
        (format!("tên cũ #{id}/không có"), "500"),
        (format!("tên cũ #{id}"), "500"),
        ("ca #2/3 #thu-ba-v".to_owned(), "418"),
    ] {
        let encoded: String = name.bytes().map(|one| format!("%{one:02X}")).collect();
        let answer = send(port, "POST /d", &[("x-ref", &encoded)], "").await;
        assert_eq!(status(&answer), wanted, "{name}: {answer}");
    }
    let wrong = send(port, "POST /d", &[("x-ref", "Cửa hàng/không có")], "").await;
    assert_eq!(status(&wrong), "500", "{wrong}");
    assert!(
        body(&wrong).contains("there is no request or example"),
        "{wrong}"
    );
    let many = send(port, "POST /d", &[("x-ref", "Cửa hàng/POST /d")], "").await;
    assert!(body(&many).contains("several examples"), "{many}");
    assert!(
        heard
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|row| row.example.is_some())
    );
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_status_or_header_http_cannot_send_is_an_error_not_a_quiet_200() {
    let code = r"module.exports = (req, res) => {
      const by = {
        '/so': () => { res.statusCode = 99; res.end('x'); },
        '/chu': () => { res.statusCode = 'abc'; res.end('x'); },
        '/lon': () => ({ status: 1000, body: 'x' }),
        '/ten': () => { res.setHeader('X Tên', '1'); res.end('x'); },
        '/dong': () => { res.setHeader('X-A', 'a\r\nSet-Cookie: b=1'); res.end('x'); },
        '/trong': () => { res.setHeader('X-A', undefined); res.end('x'); },
        '/duoc': () => { res.setHeader('X-A', 'Trà đá'); return { status: '201', body: 'x' }; },
      };
      return by[req.url]();
    };";
    let (live, _) = start(coded(vec![], code).plan(), PortChoice::Any).await;
    for (path, wanted) in [
        ("/so", "res.statusCode is 99"),
        ("/chu", "res.statusCode is abc"),
        ("/lon", "res.statusCode is 1000"),
        ("/ten", "X Tên"),
        ("/dong", "X-A"),
        ("/trong", "X-A"),
    ] {
        let answer = send(live.port(), &format!("GET {path}"), &[], "").await;
        assert_eq!(status(&answer), "500", "{path}: {answer}");
        assert!(body(&answer).contains(wanted), "{path}: {answer}");
        // The returned value is checked after the function finished, so there is no line to point at.
        let has_place = body(&answer).contains("default.js:");
        assert_eq!(has_place, path != "/lon", "{path}: {answer}");
        assert!(!answer.to_lowercase().contains("set-cookie"), "{answer}");
    }
    let fine = send(live.port(), "GET /duoc", &[], "").await;
    assert_eq!(status(&fine), "201", "{fine}");
    assert!(fine.contains("Trà đá"), "{fine}");
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_returned_value_that_is_not_an_answer_is_explained_in_the_log() {
    let code = "module.exports = (req, res) => {
      if (req.url === '/hen') return setTimeout(() => res.end('đủ'), 1);
      setTimeout(() => res.end('muộn'), 50);
      return { ten: 'Trà' };
    };";
    let (live, heard) = start(coded(vec![], code).plan(), PortChoice::Any).await;
    let warned = || {
        let rows = heard.0.lock().unwrap();
        rows.iter().filter(|row| row.method == "warn").count()
    };
    assert_eq!(get(&live, "GET /hen").await, "đủ");
    assert_eq!(warned(), 0);
    assert_eq!(get(&live, "GET /").await, "muộn");
    assert_eq!(warned(), 1);
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn every_file_beside_the_mock_reloads_the_running_code() {
    let code = "module.exports = () => ({ body: [
      require('./data/con/x.json').n, require('./lib/gia.tien'), require('../_lib/con/z'), require('./khac.json').n,
    ].join() });";
    let mut shop = coded(vec![], code);
    let root = shop.workspace.root().join("mocks");
    let put = |path: &str, content: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    };
    put("cua-hang/data/con/x.json", r#"{"n":1}"#);
    put("cua-hang/lib/gia.tien.js", "module.exports = 1;");
    put("_lib/con/z.js", "module.exports = 1;");
    put("cua-hang/khac.json", r#"{"n":1}"#);
    shop.workspace.reload().unwrap();
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    assert_eq!(get(&live, "GET /").await, "1,1,1,1");
    for (path, content, wanted) in [
        ("cua-hang/data/con/x.json", r#"{"n":22}"#, "22,1,1,1"),
        (
            "cua-hang/lib/gia.tien.js",
            "module.exports = 22;",
            "22,22,1,1",
        ),
        ("_lib/con/z.js", "module.exports = 22;", "22,22,22,1"),
        ("cua-hang/khac.json", r#"{"n":22}"#, "22,22,22,22"),
    ] {
        put(path, content);
        let changed = shop.workspace.reload().unwrap().changed;
        assert_eq!(changed, [shop.mock.clone()], "{path}");
        live.swap(shop.plan());
        let started = Instant::now();
        while get(&live, "GET /").await != wanted {
            assert!(started.elapsed() < Duration::from_secs(10), "{path}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_working_scenario_does_not_hide_the_broken_one() {
    let mut shop = coded(vec![], "module.exports = () => ({ body: 'thường' });");
    shop.set(|mock| {
        mock.scenarios.push(MockScenario {
            name: "khac".into(),
            code: Some("module.exports = () => ({ body: 'khác' });".into()),
            ..MockScenario::default()
        });
    });
    let (live, _) = start(shop.plan(), PortChoice::Any).await;
    for scenario in ["default", "khac"] {
        send(live.port(), "GET /", &[("x-mock-scenario", scenario)], "").await;
    }
    // The healthy scenario finishes after the broken one.
    shop.set(|mock| {
        mock.scenarios[0].code = Some("module.exports = (".into());
        mock.scenarios[1].code = Some(
            "const until = Date.now() + 300; while (Date.now() < until); module.exports = () => ({ body: 'mới' });".into(),
        );
    });
    live.swap(shop.plan());
    let started = Instant::now();
    loop {
        let answer = send(live.port(), "GET /", &[("x-mock-scenario", "khac")], "").await;
        if body(&answer) == "mới" {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "{answer}");
    }
    let problem = live.code_problem().expect("the default scenario is broken");
    assert_eq!(problem.scenario, "default");
    shop.set(|mock| mock.scenarios[0].code = Some("module.exports = () => ({});".into()));
    live.swap(shop.plan());
    until(|| live.code_problem().is_none()).await;
    live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stream_is_only_cut_when_the_reader_falls_behind() {
    let code = "module.exports = (req, res) => {
      const part = 'x'.repeat(1 << 20);
      let left = 80;
      const next = () => {
        res.write(part);
        if (--left) setTimeout(next, 5);
        else res.end('xong');
      };
      next();
    };";
    let (live, _) = start(coded(vec![], code).plan(), PortChoice::Any).await;
    let answer = send(live.port(), "GET /", &[], "").await;
    assert!(answer.len() > 80 << 20, "{}", answer.len());
    assert!(answer.contains("xong"));
    live.stop().await;
}

/// Memory in use by the test process, in MB.
fn resident() -> u64 {
    let pid = std::process::id().to_string();
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u64>()
        .unwrap()
        / 1024
}

/// Reads one answer on a connection kept open.
async fn exchange(stream: &mut TcpStream, buffer: &mut Vec<u8>) {
    stream
        .write_all(b"POST /a HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: 9\r\n\r\n{\"n\":123}")
        .await
        .unwrap();
    buffer.clear();
    let mut part = [0; 1024];
    loop {
        let read = stream.read(&mut part).await.unwrap();
        assert!(read > 0, "the server closed the connection");
        buffer.extend_from_slice(&part[..read]);
        if buffer.ends_with(b"123") {
            return;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn fifty_thousand_calls_do_not_pile_up_memory() {
    // The memory measured is of the whole process, so this test has to be alone.
    if std::env::var_os("ALONE").is_none() {
        let name = "fifty_thousand_calls_do_not_pile_up_memory";
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("ALONE", "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        return;
    }
    let code = "module.exports = async (req) => { await pm.state.set('last', req.body); return { body: String(req.body.n) }; };";
    let (live, heard) = start(coded(vec![], code).plan(), PortChoice::Any).await;
    let mut stream = TcpStream::connect(("127.0.0.1", live.port()))
        .await
        .unwrap();
    let mut buffer = vec![];
    exchange(&mut stream, &mut buffer).await;
    let before = resident();
    for at in 0..50_000 {
        exchange(&mut stream, &mut buffer).await;
        // The test's log keeps every line, so drop it to measure only the mock's part.
        if at % 500 == 0 {
            heard.0.lock().unwrap().clear();
        }
    }
    let grown = resident().saturating_sub(before);
    assert!(grown <= 60, "grew by {grown} MB");
    live.stop().await;
}
