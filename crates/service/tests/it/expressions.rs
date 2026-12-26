//! Hàm, câu hỏi và response của request khác trong `{{…}}`, nhìn từ phía giao diện.

use std::time::Duration;

use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::support::{Bench, request};

fn draft(url: String, header: &str) -> Value {
    json!({ "name": "Nháp", "method": "GET", "url": url, "headers": [{ "name": "X", "value": header }] })
}

async fn shop(bench: &Bench, name: &str, variables: Value) -> String {
    let doc = json!({ "kind": "collection", "name": name, "variables": variables });
    bench.add(None, doc).await
}

async fn secret(bench: &Bench, scope: &str, name: &str, value: &str) {
    let set = json!({ "scope": scope, "name": name, "value": value, "secret": true });
    bench.call("variables.set", set).await;
}

fn sent(server: &Server) -> Vec<String> {
    let all = server.requests();
    let header = all
        .iter()
        .map(|one| one.header("X").unwrap_or("").to_owned());
    header.collect()
}

/// Header `X` của lượt gửi cuối, như console sẽ hiện.
async fn shown(bench: &Bench) -> Value {
    let console = bench.call("console.list", json!({})).await;
    let lines = console.as_array().unwrap().clone();
    let hop = lines
        .iter()
        .rev()
        .find_map(|line| line["body"]["hops"].get(0).cloned());
    let headers = hop.unwrap()["headers"].as_array().unwrap().clone();
    headers.into_iter().find(|one| one["name"] == "X").unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_made_from_a_secret_is_a_secret_too() {
    let server = Server::start();
    server.reply("/a", Reply::json(&json!({ "ok": true })));
    let bench = Bench::new().await;
    let shop = shop(
        &bench,
        "Kho",
        json!([{ "name": "khoa", "secret": true }, { "name": "ten", "value": "an" }]),
    )
    .await;
    secret(&bench, &shop, "khoa", "rat-kin-day").await;
    let doc = draft(server.url("/a"), "{{khoa | base64}} {{ten | base64}}");
    let compose = json!({ "doc": doc, "parent": shop });

    let preview = bench.call("request.preview", compose.clone()).await;
    let headers = preview["headers"].as_array().unwrap();
    let header = headers.iter().find(|header| header["name"] == "X").unwrap();
    assert_eq!(
        (&header["value"], &header["secret"]),
        (&json!("cmF0LWtpbi1kYXk= YW4="), &json!(true))
    );

    let report = bench.send(compose).await;
    assert_eq!(sent(&server), ["cmF0LWtpbi1kYXk= YW4="]);
    assert_eq!(report["missingVariables"], json!([]));
    assert_eq!(shown(&bench).await["secret"], true);

    // Lịch sử che cả giá trị tính ra từ bí mật, dù nó nằm trong response.
    let database = std::fs::read(bench.data_dir().join("s1post.db")).unwrap();
    let mut waiting = vec![database];
    waiting.extend(std::fs::read(bench.data_dir().join("s1post.db-wal")));
    for bytes in waiting {
        assert!(!bytes.windows(16).any(|part| part == b"cmF0LWtpbi1kYXk="));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_trial_value_is_used_once_and_kept_nowhere() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = shop(
        &bench,
        "Kho",
        json!([{ "name": "co", "value": "khai báo" }]),
    )
    .await;
    let doc = draft(server.url("/a"), "{{thu}} {{co}}");
    let trials = json!({ "thu": "gia-tri-thu", "co": "không dùng" });
    let compose = json!({ "doc": doc, "parent": shop, "trials": trials });
    let report = bench.send(compose.clone()).await;
    assert_eq!(report["missingVariables"], json!([]));
    assert_eq!(sent(&server), ["gia-tri-thu khai báo"]);
    assert_eq!(
        bench
            .call("variables.visible", json!({ "item": shop }))
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(!bench.files().contains("gia-tri-thu"));

    let without = json!({ "doc": compose["doc"], "parent": shop });
    assert_eq!(
        bench.send(without).await["missingVariables"],
        json!(["thu"])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn answers_are_asked_first_and_never_written_down() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = shop(
        &bench,
        "Kho",
        json!([{ "name": "dau", "value": "{{?Mã OTP=000}}" }]),
    )
    .await;
    let doc = draft(
        server.url("/a"),
        "{{dau}} {{?Kho hàng|HN|SG}} {{?*Mật mã}} {{?Mã OTP}}",
    );
    let compose = json!({ "doc": doc, "parent": shop });
    let asked = bench.call("request.questions", compose.clone()).await;
    assert_eq!(
        asked,
        json!([
            { "name": "Kho hàng", "default": null, "options": ["HN", "SG"], "masked": false },
            { "name": "Mật mã", "default": null, "options": [], "masked": true },
            { "name": "Mã OTP", "default": null, "options": [], "masked": false },
        ])
    );
    let preview = bench.call("request.preview", compose.clone()).await;
    assert!(
        preview["warnings"][0]
            .as_str()
            .unwrap()
            .contains("chưa trả lời")
    );

    let mut answered = compose;
    answered["answers"] = json!({ "Mã OTP": "918273", "Kho hàng": "SG", "Mật mã": "kin-nhu-bung" });
    bench.send(answered).await;
    assert_eq!(sent(&server), ["918273 SG kin-nhu-bung 918273"]);
    assert_eq!(shown(&bench).await["secret"], true);
    let history = bench.call("history.list", json!({})).await;
    let id = &history[0]["id"];
    let kept = bench
        .call("history.request", json!({ "id": id }))
        .await
        .to_string();
    assert!(
        kept.contains("{{?Mã OTP}}") && !kept.contains("918273"),
        "{kept}"
    );
    assert!(!bench.files().contains("918273"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_asks_each_question_once_at_the_start() {
    let bench = Bench::new().await;
    let shop = shop(&bench, "Kho", json!([])).await;
    let folder = bench
        .add(Some(&shop), json!({ "kind": "folder", "name": "F" }))
        .await;
    bench
        .add(
            Some(&folder),
            request("A", "http://x.test/{{?Mã}}/{{?Trong}}"),
        )
        .await;
    let outside = bench
        .add(
            Some(&shop),
            request("B", "http://x.test/{{?Mã}}/{{?Ngoài}}"),
        )
        .await;
    let names = |list: Value| -> Vec<String> {
        let list = list.as_array().unwrap().clone();
        list.iter()
            .map(|one| one["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let ask = async |items: Value| {
        names(
            bench
                .call("request.runQuestions", json!({ "items": items }))
                .await,
        )
    };
    assert_eq!(ask(json!([shop])).await, ["Mã", "Trong", "Ngoài"]);
    assert_eq!(ask(json!([folder])).await, ["Mã", "Trong"]);
    assert_eq!(ask(json!([outside])).await, ["Mã", "Ngoài"]);
    assert_eq!(ask(json!([])).await, Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_comes_from_a_login_request_in_another_collection() {
    let server = Server::start();
    server.reply(
        "/login",
        Reply::json(&json!({ "token": "tok-abc-123", "n": 1 })),
    );
    let bench = Bench::new().await;
    let accounts = shop(
        &bench,
        "Tài khoản",
        json!([{ "name": "base", "value": server.url("") }]),
    )
    .await;
    let login = json!({
        "kind": "request", "name": "Đăng nhập", "method": "GET", "url": "{{base}}/login",
        "scripts": { "afterResponse": "pm.collectionVariables.set('lan', 'mot')" },
    });
    let login = bench.add(Some(&accounts), login).await;
    let shop = shop(&bench, "Kho", json!([])).await;
    let compose = |token: &str| json!({ "doc": draft(server.url("/a"), token), "parent": shop });

    let report = bench
        .send(compose("{{$response('Đăng nhập', '$.token')}}"))
        .await;
    assert_eq!(report["state"], "notSent");
    let message = report["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("chưa có response nào của Đăng nhập"),
        "{message}"
    );
    assert_eq!(server.trail(), "");

    let key = format!("Tên cũ #{}", &login[..13]);
    let report = bench
        .send(compose(&format!(
            "{{{{$response('{key}', '$.token', 'auto')}}}}"
        )))
        .await;
    assert_eq!(report["state"], "answered", "{report}");
    assert_eq!(server.trail(), "/login /a");
    assert_eq!(sent(&server)[1], "tok-abc-123");
    let console = bench.call("console.list", json!({})).await;
    let first = console
        .as_array()
        .unwrap()
        .iter()
        .find(|line| line["item"] == login)
        .unwrap();
    assert!(
        first["body"]["values"][0]
            .as_str()
            .unwrap()
            .contains("tự gửi")
    );
    let history = bench.call("history.list", json!({})).await;
    assert_eq!(
        history.as_array().unwrap().len(),
        1,
        "request được gửi kèm không vào lịch sử"
    );
    let kept = bench
        .call("variables.visible", json!({ "item": accounts }))
        .await;
    assert!(kept.to_string().contains("\"lan\""));

    // Đã có response thì dùng lại, không gửi nữa.
    bench
        .send(compose("{{$response('Đăng nhập', '$.token', '1h')}}"))
        .await;
    assert_eq!(server.trail(), "/login /a /a");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_old_response_is_read_back_from_history() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({ "token": "tu-lich-su" })));
    let bench = Bench::new().await;
    let shop = shop(&bench, "Kho", json!([])).await;
    let login = bench
        .add(Some(&shop), request("Đăng nhập", server.url("/login")))
        .await;
    let doc = json!({ "name": "Đăng nhập", "method": "GET", "url": server.url("/login") });
    bench.send(json!({ "doc": doc, "item": login })).await;
    let bench = bench.restart().await;
    let doc = draft(server.url("/a"), "{{$response('Đăng nhập', '$.token')}}");
    bench.send(json!({ "doc": doc, "parent": shop })).await;
    assert_eq!(sent(&server)[1], "tu-lich-su");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_never_crosses_to_another_environment() {
    let server = Server::start();
    for name in ["thu", "that"] {
        server.reply(
            &format!("/{name}/login"),
            Reply::json(&json!({ "token": format!("tok-{name}") })),
        );
    }
    let bench = Bench::new().await;
    let shop = shop(&bench, "Kho", json!([])).await;
    let mut environments = vec![];
    for name in ["thu", "that"] {
        let base = json!([{ "name": "base", "value": server.url(&format!("/{name}")) }]);
        let doc = json!({ "kind": "environment", "name": name, "variables": base });
        environments.push(bench.add(None, doc).await);
    }
    let login = json!({ "name": "Đăng nhập", "method": "GET", "url": "{{base}}/login" });
    let mut saved = login.clone();
    saved["kind"] = "request".into();
    let id = bench.add(Some(&shop), saved).await;
    let compose = |environment: &str, token: &str| {
        json!({
            "doc": draft(server.url("/a"), token), "parent": shop, "environment": environment,
        })
    };
    let [first, second] = &environments[..] else {
        unreachable!()
    };
    let plain = "{{$response('Đăng nhập', '$.token')}}";
    bench
        .send(json!({ "doc": login, "item": id, "environment": first }))
        .await;

    // Trong bộ nhớ rồi tới lịch sử, sau khi mở lại app.
    let restarted = async |bench: Bench, again: bool| {
        if again { bench.restart().await } else { bench }
    };
    let mut bench = bench;
    for again in [false, true] {
        bench = restarted(bench, again).await;
        let report = bench.send(compose(second, plain)).await;
        assert_eq!(report["state"], "notSent", "{report}");
        let report = bench.send(compose(first, plain)).await;
        assert_eq!(report["state"], "answered", "{report}");
        assert_eq!(sent(&server).last().unwrap(), "tok-thu");
    }
    let auto = "{{$response('Đăng nhập', '$.token', 'auto')}}";
    bench.send(compose(second, auto)).await;
    assert_eq!(sent(&server).last().unwrap(), "tok-that");
}

#[tokio::test(flavor = "multi_thread")]
async fn collections_waiting_for_each_other_stop() {
    let server = Server::start();
    let bench = Bench::new().await;
    let mut ids = vec![];
    for (name, other) in [("Một", "Hai"), ("Hai", "Một")] {
        let shop = shop(&bench, &format!("Kho {name}"), json!([])).await;
        let mut doc = draft(
            server.url("/a"),
            &format!("{{{{$response('{other}', '$.x', 'auto')}}}}"),
        );
        doc["kind"] = "request".into();
        doc["name"] = name.into();
        ids.push(bench.add(Some(&shop), doc).await);
    }
    let doc = draft(server.url("/a"), "{{$response('Hai', '$.x', 'auto')}}");
    let report = bench.send(json!({ "doc": doc, "item": ids[0] })).await;
    let message = report["error"]["message"].as_str().unwrap();
    assert!(message.contains("cần response của nhau"), "{message}");
    assert_eq!(server.trail(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_that_needs_the_request_waiting_for_it_stops() {
    let server = Server::start();
    let bench = Bench::new().await;
    let accounts = shop(&bench, "Tài khoản", json!([])).await;
    let orders = shop(&bench, "Đơn hàng", json!([])).await;
    let mut login = draft(
        server.url("/login"),
        "{{$response('Đặt hàng', '$.x', 'auto')}}",
    );
    login["kind"] = "request".into();
    login["name"] = "Đăng nhập".into();
    let login = bench.add(Some(&accounts), login).await;
    let order = json!({
        "kind": "request", "name": "Đặt hàng", "method": "GET", "url": server.url("/a"),
        "auth": { "type": "loginRequest", "request": login, "path": "$.token" },
    });
    let id = bench.add(Some(&orders), order.clone()).await;
    let send = bench.send(json!({ "doc": order, "item": id }));
    let report = timeout(Duration::from_secs(20), send).await;
    let report = report.expect("hai request chờ nhau mãi");
    let message = report["error"]["message"].as_str().unwrap();
    assert!(message.contains("cần response của nhau"), "{message}");
    assert_eq!(server.trail(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn functions_are_listed_for_suggestions() {
    let bench = Bench::new().await;
    let list = bench.call("variables.functions", json!({})).await;
    let hmac = list
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == "hmacSha256")
        .unwrap();
    assert_eq!(hmac["args"], "khóa");
}
