//! Két khi nhiều phần của lần chạy cùng chạy một lúc, và khi chỉ chạy lại test.

use s1post_core::Headers;
use s1post_model::{Collection, Encoding, UrlDef};
use s1post_runner::{Event, Listener, Parallel, Replay, Runner, Selection};
use s1post_script::ResponseView;

use super::*;
use support::{get, scripted};

fn threads(count: u32, together: &[&str]) -> Parallel {
    Parallel {
        threads: count,
        together: together.iter().map(ToString::to_string).collect(),
        ..Parallel::default()
    }
}

#[tokio::test]
async fn every_lap_takes_values_from_the_vault() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", "mật-khẩu-1", &["127.0.0.1"]));
    let mut options = options(&server);
    options.vault = Some(vault.clone());
    options.iterations = Some(4);
    options.parallel = threads(4, &[]);
    let request = json!({"method": "GET", "url": "{{base}}/a?k={{vault:token}}"});
    let ran = run_with(
        config(),
        collection(&[item("A", request, json!([]))]),
        options,
    )
    .await;
    assert_eq!(server.requests().len(), 4);
    for report in ran.reports() {
        assert!(!report.request.to_string().contains("mật-khẩu-1"));
    }
    let sent = &server.requests()[0];
    assert!(
        sent.target().starts_with("/a?k=m%E1%BA%ADt"),
        "{}",
        sent.target()
    );
}

/// Script đã chép giá trị sang một biến thường. Nhóm chạy cùng lúc nhận biến đó thì cũng phải nhận luôn
/// việc canh nó.
#[tokio::test]
async fn a_group_guards_what_was_read_before_it() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", "mật-khẩu-1", &["127.0.0.1"]));
    let read = "pm.environment.set('chép', await pm.vault.get('token'));";
    let leak = |name: &str| {
        let url = elsewhere(&server, "/leak?k={{chép}}");
        item(name, json!({"method": "GET", "url": url}), json!([]))
    };
    let items = [
        scripted("Đọc", "/read", &[before(read)]),
        leak("A"),
        leak("B"),
    ];
    let mut options = options(&server);
    options.vault = Some(vault);
    options.parallel = threads(2, &["A", "B"]);
    let ran = run_with(config(), collection(&items), options).await;
    assert_eq!(server.trail(), "/read");
    let host = "localhost";
    for report in &ran.reports()[1..] {
        let error = report.error().unwrap_or_default();
        assert!(
            error.contains(&format!("không được phép gửi tới {host}")),
            "{error}"
        );
    }
}

struct Deaf;

impl Listener for Deaf {
    fn on(&self, _: &Event) {}
}

/// Chạy lại test thì không gửi request, nên không có lý do gì mở két hay hỏi người dùng.
#[tokio::test]
async fn testing_again_leaves_the_vault_alone() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", "mật-khẩu-1", &[]));
    let request = json!({
        "method": "POST", "url": "{{base}}/a",
        "body": {"mode": "raw", "raw": "k={{vault:token}}&r={{$response('Khác', '', 'auto')}}"},
    });
    let show = after("pm.environment.set('body', pm.request.body.raw);");
    let items = [item("A", request, json!([show])), get("Khác", "/other")];
    let collection = Collection::from_value(&collection(&items)).unwrap();
    let replay = Replay {
        url: UrlDef::parse("http://cu.vn/a")
            .to_wire(Encoding::Standard)
            .unwrap(),
        headers: Headers::new(),
        response: ResponseView {
            status: 200,
            body: "ok".into(),
            reason: String::new(),
            headers: Headers::new(),
            time_ms: 5,
            size: 2,
        },
    };
    let options = RunOptions {
        selection: Selection::Only(vec!["A".into()]),
        vault: Some(vault.clone()),
        ..options(&server)
    };
    let runner = Runner::new(config()).unwrap();
    let done = runner
        .test_again(&collection, options, replay, Arc::new(Deaf))
        .await
        .unwrap();
    assert!(done.script_errors.is_empty(), "{:?}", done.script_errors);
    assert_eq!(
        done.scopes.environment.get("body").unwrap(),
        "k={{vault:token}}&r={{$response('Khác', '', 'auto')}}"
    );
    assert!(vault.asked.lock().unwrap().is_empty());
    assert!(server.requests().is_empty());
}
