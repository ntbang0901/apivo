use std::fs;

use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn shop(bench: &Bench, extra: Value) -> String {
    let mut doc = json!({ "kind": "collection", "name": "Cửa hàng" });
    merge(&mut doc, extra);
    bench.add(None, doc).await
}

/// Request ở dạng chưa lưu, không có `kind`.
fn draft(url: impl Into<String>, extra: Value) -> Value {
    let mut doc = json!({ "name": "Nháp", "method": "GET", "url": url.into() });
    merge(&mut doc, extra);
    doc
}

fn merge(doc: &mut Value, extra: Value) {
    let Value::Object(extra) = extra else {
        unreachable!()
    };
    doc.as_object_mut().unwrap().extend(extra);
}

/// Mọi byte của cơ sở dữ liệu, kể cả phần còn nằm trong file WAL.
fn on_disk(bench: &Bench) -> Vec<u8> {
    fs::read_dir(bench.data_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().contains("s1post.db"))
        .flat_map(|path| fs::read(path).unwrap())
        .collect()
}

fn holds(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|part| part == text.as_bytes())
}

async fn opened(bench: &Bench, report: &Value) -> Value {
    bench
        .call("history.open", json!({ "id": report["history"] }))
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn history_can_be_opened_again_without_keeping_secrets() {
    let replies = json!({ "/don": { "body": "{\"ma\": 7}", "headers": [["Content-Type", "application/json"]] } });
    let server = Server::with_replies(&replies);
    let bench = Bench::new().await;
    let shop = shop(
        &bench,
        json!({ "auth": { "type": "bearer", "token": "{{token}}" }, "variables": [{ "name": "token", "secret": true }] }),
    )
    .await;
    let set = json!({ "scope": shop, "name": "token", "value": "chuoi-rat-kin", "secret": true });
    bench.call("variables.set", set).await;
    let doc = draft(server.url("/don?khoa={{token}}"), json!({}));
    let report = bench.send(json!({ "doc": doc, "parent": shop })).await;
    assert!(
        report["hops"][0]["url"]
            .as_str()
            .unwrap()
            .contains("chuoi-rat-kin")
    );

    let bench = bench.restart().await;
    let list = bench.call("history.list", json!({})).await;
    assert_eq!(list[0]["id"], report["history"]);
    assert_eq!(list[0]["status"], 200);
    assert!(
        list[0]["url"]
            .as_str()
            .unwrap()
            .starts_with(&server.url("/don?khoa="))
    );
    let opened = bench
        .call("history.open", json!({ "id": report["history"] }))
        .await;
    assert_eq!(
        opened["request"]["doc"]["url"],
        server.url("/don?khoa={{token}}")
    );
    assert_eq!(opened["report"]["response"]["status"], 200);
    let text = bench
        .call("response.text", json!({ "id": opened["report"]["id"] }))
        .await;
    assert_eq!(
        text,
        json!({ "text": "{\"ma\": 7}", "kind": "json", "pretty": false })
    );
    assert!(!list.to_string().contains("rat-kin"));
    assert!(!opened.to_string().contains("rat-kin"));
}

#[tokio::test(flavor = "multi_thread")]
async fn history_can_be_turned_off_pinned_and_cleared() {
    let server = Server::start();
    let bench = Bench::new().await;
    let compose = json!({ "doc": draft(server.url("/"), json!({})) });
    let first = bench.send(compose.clone()).await["history"].clone();
    bench.send(compose.clone()).await;
    bench
        .call("history.keep", json!({ "ids": [first], "kept": true }))
        .await;
    bench.call("history.clear", json!({})).await;
    let list = bench.call("history.list", json!({})).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], first);
    bench
        .call("history.remove", json!({ "ids": [first] }))
        .await;

    let mut settings = bench.call("settings.get", json!({})).await;
    settings["history"]["enabled"] = json!(false);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    assert_eq!(bench.send(compose).await["history"], Value::Null);
    assert_eq!(bench.call("history.list", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_typed_password_is_never_readable_on_disk() {
    let headers = json!([
        ["Set-Cookie", "phien=cookie-kin-1; Path=/"],
        ["X-Vong", "Zx9!kin"]
    ]);
    let server = Server::with_replies(&json!({ "/vao": { "headers": headers, "body": "{}" } }));
    let bench = Bench::new().await;
    // Có dấu chấm than và ngắn, để chắc rằng không chỉ những mật khẩu "nhìn giống mật khẩu" bị che.
    let script = "pm.test('mật khẩu là ' + pm.request.auth.get('password'), () => { throw new Error('Zx9!kin') }); \
                  console.log('Zx9!kin'); throw new Error('sai Zx9!kin')";
    let doc = draft(
        server.url("/vao?ma=Zx9!kin"),
        json!({
            "method": "POST",
            "auth": { "type": "basic", "username": "an", "password": "Zx9!kin" },
            "headers": [{ "name": "X-Api-Key", "value": "header-kin-2" }, { "name": "X-La", "value": "a Zx9!kin" }],
            "params": [{ "name": "access_token", "value": "param-kin-3" }],
            "body": { "type": "json", "text": "{\"password\": \"body-kin-4\", \"b\": \"Zx9!kin\"}" },
            "scripts": { "afterResponse": script },
            // Kho cookie nằm ở bảng khác và phải giữ nguyên giá trị để còn gửi lại.
            "settings": { "useCookies": false },
        }),
    );
    let report = bench.send(json!({ "doc": doc })).await;
    assert_eq!(report["state"], "answered");
    let sent = server.requests().pop().unwrap();
    assert!(sent.header("authorization").is_some());

    let bytes = on_disk(&bench);
    assert!(holds(&bytes, "Nháp"));
    let typed = [
        "Zx9!kin",
        "Zx9%21kin",
        "header-kin-2",
        "param-kin-3",
        "body-kin-4",
    ];
    for secret in typed.into_iter().chain(["cookie-kin-1", "YW46Wng5IWtpbg"]) {
        assert!(!holds(&bytes, secret), "{secret} is on disk");
    }

    // Người dùng mở lại thì vẫn có đủ những gì đã gõ, kể cả sau khi tắt app.
    let bench = bench.restart().await;
    let opened = opened(&bench, &report).await;
    assert_eq!(opened["request"]["exact"], true);
    assert_eq!(opened["request"]["doc"]["auth"]["password"], "Zx9!kin");
    assert_eq!(
        opened["request"]["doc"]["params"][0]["value"],
        "param-kin-3"
    );
    assert_eq!(opened["request"]["doc"]["scripts"]["afterResponse"], script);
    assert!(!opened["report"].to_string().contains("kin"));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_check_row_expects_of_a_secret_is_not_readable_on_disk() {
    let bench = Bench::new().await;
    let server = Server::with_replies(&json!({}));
    let row = |path: &str, op: &str, value: Value| json!({ "check": "json", "path": path, "is": op, "value": value });
    let doc = draft(
        server.url("/"),
        json!({ "checks": [
            row("$.access_token", "equals", json!("phien-rat-kin-7c1d9e")),
            row("$.user['password']", "equals", json!(48213377)),
            row("$.thuong", "equals", json!("ai-cung-xem")),
            row("$.token", "type", json!("string")),
        ] }),
    );
    bench.send(json!({ "doc": doc })).await;
    let bytes = on_disk(&bench);
    assert!(!holds(&bytes, "phien-rat-kin-7c1d9e"));
    assert!(!holds(&bytes, "48213377"));
    assert!(holds(&bytes, "ai-cung-xem"));
    assert!(holds(&bytes, "$.token là chuỗi"));
}

#[tokio::test(flavor = "multi_thread")]
async fn passwords_typed_into_any_kind_of_body_or_script_are_not_readable_on_disk() {
    let server = Server::with_replies(&json!({ "/": { "body": "" } }));
    let bench = Bench::new().await;
    let script = "pm.environment.set('token', 'trong-script-1'); \
                  pm.test('gửi', () => pm.expect(pm.request.body.raw || '').to.eql('x'));";
    let xml = "<Login><Password>trong-xml-22</Password><Pin>1</Pin></Login>";
    let graphql = "mutation { login(password: \"trong-gql-33\") { id } }";
    let form = json!([{ "name": "password", "value": "trong-form-44" }]);
    let mut reports = vec![];
    for body in [
        json!({ "type": "xml", "text": xml }),
        json!({ "type": "graphql", "query": graphql, "variables": "{\"token\": \"trong-bien-55\"}" }),
        json!({ "type": "form", "form": form }),
        json!({ "type": "text", "text": "matkhau: trong-yaml-66" }),
    ] {
        let extra = json!({
            "method": "POST", "body": body, "scripts": { "afterResponse": script },
        });
        let doc = draft(server.url("/"), extra);
        let report = bench.send(json!({ "doc": doc })).await;
        assert_eq!(report["state"], "answered");
        assert_eq!(report["tests"][0]["state"], "failed");
        reports.push(report);
    }
    let bytes = on_disk(&bench);
    for secret in [
        "trong-script-1",
        "trong-xml-22",
        "trong-gql-33",
        "trong-form-44",
        "trong-bien-55",
        "trong-yaml-66",
    ] {
        assert!(!holds(&bytes, secret), "{secret} is on disk");
    }
    let opened = opened(&bench, &reports[0]).await;
    assert_eq!(opened["request"]["doc"]["body"]["text"], xml);
    assert_eq!(opened["request"]["doc"]["scripts"]["afterResponse"], script);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_response_bodies_nothing_built_from_them_is_kept() {
    let server = Server::with_replies(&json!({ "/": { "body": "chu-cua-server" } }));
    let bench = Bench::new().await;
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["history"]["saveResponses"] = json!(false);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    let script = "pm.visualizer.set('<b>{{a}}</b>', { a: pm.response.text() })";
    let doc = draft(
        server.url("/"),
        json!({ "scripts": { "afterResponse": script } }),
    );
    let report = bench.send(json!({ "doc": doc })).await;
    assert_eq!(report["visualizer"]["data"]["a"], "chu-cua-server");
    assert!(!holds(&on_disk(&bench), "chu-cua-server"));
    let opened = opened(&bench, &report).await;
    assert_eq!(opened["bodySaved"], false);
    assert_eq!(opened["report"]["visualizer"], Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_key_the_hidden_parts_are_said_to_be_missing() {
    let server = Server::start();
    let bench = Bench::new().await;
    let doc = draft(
        server.url("/"),
        json!({ "auth": { "type": "bearer", "token": "go-thang-1" } }),
    );
    let report = bench.send(json!({ "doc": doc })).await;
    fs::write(bench.data_dir().join("key"), [7; 32]).unwrap();
    let bench = bench.restart().await;
    let opened = opened(&bench, &report).await;
    assert_eq!(opened["request"]["exact"], false);
    assert_eq!(opened["request"]["doc"]["auth"]["token"], "****");
    assert_eq!(opened["report"]["response"]["status"], 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_send_that_never_left_is_listed_with_its_query() {
    let bench = Bench::new().await;
    let params = json!([
        { "name": "page", "value": "2" },
        { "name": "off", "value": "1", "enabled": false },
        { "name": "debug" },
        { "name": "api_key", "value": "typed-by-hand-1" },
    ]);
    let doc = draft("http://127.0.0.1:1/x", json!({ "params": params }));
    bench.send(json!({ "doc": doc })).await;
    let list = bench.call("history.list", json!({})).await;
    let url = list[0]["url"].as_str().unwrap();
    assert!(
        url.starts_with("http://127.0.0.1:1/x?page=2&debug&api_key="),
        "{url}"
    );
    assert!(!url.contains("typed-by-hand-1"));
    assert!(!holds(&on_disk(&bench), "typed-by-hand-1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_send_is_kept_without_the_password_in_its_address() {
    let bench = Bench::new().await;
    let doc = draft("http://an:mat-khau-1@127.0.0.1:1/x", json!({}));
    let report = bench.send(json!({ "doc": doc })).await;
    let list = bench.call("history.list", json!({})).await;
    assert_eq!(list[0]["id"], report["history"]);
    assert_eq!(list[0]["status"], Value::Null);
    assert!(!list[0]["error"].as_str().unwrap().is_empty());
    assert!(!holds(&on_disk(&bench), "mat-khau-1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_history_of_a_collection_and_of_a_request() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let folder = json!({ "kind": "folder", "name": "Đơn" });
    let folder = bench.add(Some(&shop), folder).await;
    let id = bench
        .add(Some(&folder), request("Xem đơn", server.url("/don")))
        .await;
    let doc = draft(
        server.url("/don"),
        json!({ "name": "Xem đơn", "examples": [{ "name": "cũ" }] }),
    );
    bench.send(json!({ "doc": doc, "item": id })).await;
    let loose = json!({ "doc": draft(server.url("/le"), json!({})), "parent": folder });
    let loose = bench.send(loose).await;
    let count = async |filter: Value| {
        let list = bench.call("history.list", filter).await;
        list.as_array().unwrap().len()
    };
    assert_eq!(count(json!({})).await, 2);
    assert_eq!(count(json!({ "within": shop })).await, 1);
    assert_eq!(count(json!({ "within": "khong-con" })).await, 0);
    assert_eq!(count(json!({ "item": id })).await, 1);
    assert_eq!(count(json!({ "text": "XEM DON" })).await, 1);
    assert_eq!(count(json!({ "outcome": "clientError" })).await, 0);
    assert_eq!(opened(&bench, &loose).await["request"]["parent"], folder);
    let list = bench.call("history.list", json!({ "item": id })).await;
    let saved = bench
        .call("history.open", json!({ "id": list[0]["id"] }))
        .await;
    assert_eq!(saved["request"]["doc"]["examples"], json!([]));
    assert_eq!(saved["request"]["parent"], folder);
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_can_be_undone() {
    let server = Server::start();
    let bench = Bench::new().await;
    let report = bench
        .send(json!({ "doc": draft(server.url("/"), json!({})) }))
        .await;
    let ids = json!({ "ids": [report["history"]] });
    bench.call("history.remove", ids.clone()).await;
    assert_eq!(bench.call("history.list", json!({})).await, json!([]));
    bench
        .fails("history.open", json!({ "id": report["history"] }))
        .await;
    bench.call("history.restore", ids.clone()).await;
    assert_eq!(
        opened(&bench, &report).await["report"]["response"]["status"],
        200
    );
    bench.call("history.remove", ids.clone()).await;
    let bench = bench.restart().await;
    let error = bench.fails("history.restore", ids).await;
    assert!(
        error.message.contains("permanently deleted"),
        "{}",
        error.message
    );
    assert_eq!(bench.call("history.list", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn responses_over_the_limit_are_not_kept_and_that_is_said() {
    let server = Server::start();
    let reply = |body: String| Reply::from_json(&json!({ "body": body }));
    server.reply("/lon", reply("đ".repeat(700_000)));
    server.reply("/nho", reply("nhỏ".into()));
    server.reply("/trong", reply(String::new()));
    let bench = Bench::new().await;
    let mut settings = bench.call("settings.get", json!({})).await;
    assert_eq!(settings["history"]["maxResponseMb"], 5);
    settings["history"]["maxResponseMb"] = json!(1);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    let mut saved = vec![];
    for path in ["/lon", "/nho", "/trong"] {
        let compose = json!({ "doc": draft(server.url(path), json!({})) });
        let report = bench.send(compose).await;
        saved.push(opened(&bench, &report).await["bodySaved"].clone());
    }
    assert_eq!(saved, [false, true, true]);
    let usage = bench.call("history.usage", json!({})).await;
    assert_eq!(usage["count"], 3);
    assert!(usage["bytes"].as_i64().unwrap() < 100_000);
}

#[tokio::test(flavor = "multi_thread")]
async fn sends_of_an_unsaved_request_follow_it_once_it_is_saved() {
    let server = Server::start();
    let bench = Bench::new().await;
    let compose = json!({ "doc": draft(server.url("/"), json!({})), "draft": "ban-nhap" });
    let report = bench.send(compose).await;
    let of = async |item: &str| {
        let list = bench.call("history.list", json!({ "item": item })).await;
        list[0]["id"].clone()
    };
    assert_eq!(of("ban-nhap").await, report["history"]);
    bench
        .call(
            "history.adopt",
            json!({ "from": "ban-nhap", "to": "da-luu" }),
        )
        .await;
    assert_eq!(of("ban-nhap").await, Value::Null);
    assert_eq!(of("da-luu").await, report["history"]);
    let request = bench
        .call("history.request", json!({ "id": report["history"] }))
        .await;
    assert_eq!(request["doc"]["url"], server.url("/"));
}

async fn peek(bench: &Bench, report: &Value) -> Value {
    bench
        .call("history.peek", json!({ "id": report["history"] }))
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_send_can_be_peeked_without_loading_it() {
    let server = Server::start();
    let reply = Reply::new(201)
        .body("{\"tên\":\"Mắt biếc\",\"giá\":[1,2]}")
        .header("Content-Type", "application/json");
    server.reply("/sach", reply);
    let bench = Bench::new().await;
    let report = bench
        .send(json!({ "doc": draft(server.url("/sach"), json!({})) }))
        .await;

    let peeked = peek(&bench, &report).await;
    assert_eq!(
        peeked["text"],
        "{\n    \"tên\": \"Mắt biếc\",\n    \"giá\": [\n        1,\n        2\n    ]\n}"
    );
    assert_eq!(
        (
            &peeked["status"],
            &peeked["reason"],
            &peeked["more"],
            &peeked["saved"]
        ),
        (&json!(201), &json!("Created"), &json!(false), &json!(true))
    );
    let response = &report["response"];
    let received =
        response["headerBytes"].as_u64().unwrap() + response["bodyBytes"].as_u64().unwrap();
    assert_eq!(peeked["received"], received);
    let list = bench.call("history.list", json!({})).await;
    assert_eq!(list[0]["size"], received);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_peek_reads_only_the_first_lines_of_a_long_body() {
    let server = Server::start();
    // Phần đầu bị cắt giữa một chuỗi, và giữa một chữ nhiều byte.
    let body = format!("[{}0]", "\"Dế Mèn 🦗\",".repeat(20_000));
    let reply = Reply::new(200)
        .body(body)
        .header("Content-Type", "application/json");
    server.reply("/dai", reply);
    let lines = "dòng\n".repeat(5_000);
    let reply = Reply::new(200)
        .body(lines)
        .header("Content-Type", "text/plain; charset=utf-8");
    server.reply("/chu", reply);
    let bench = Bench::new().await;

    let report = bench
        .send(json!({ "doc": draft(server.url("/dai"), json!({})) }))
        .await;
    let peeked = peek(&bench, &report).await;
    let text = peeked["text"].as_str().unwrap();
    assert_eq!(peeked["more"], true);
    assert_eq!(text.lines().count(), 200);
    assert!(text.starts_with("[\n    \"Dế Mèn 🦗\",\n"));
    assert!(!text.contains('\u{fffd}'));

    let report = bench
        .send(json!({ "doc": draft(server.url("/chu"), json!({})) }))
        .await;
    let peeked = peek(&bench, &report).await;
    assert_eq!(peeked["text"].as_str().unwrap().lines().count(), 200);
    assert_eq!(peeked["more"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_peek_says_why_there_is_nothing_to_read() {
    let server = Server::start();
    let reply = Reply::new(200)
        .body(vec![0_u8, 1, 2, 255])
        .header("Content-Type", "application/octet-stream");
    server.reply("/byte", reply);
    server.reply("/trong", Reply::new(204));
    let bench = Bench::new().await;
    let send = |path: &str| {
        let doc = draft(server.url(path), json!({}));
        bench.send(json!({ "doc": doc }))
    };

    let peeked = peek(&bench, &send("/byte").await).await;
    assert_eq!(
        (&peeked["text"], &peeked["saved"]),
        (&json!(null), &json!(true))
    );
    let peeked = peek(&bench, &send("/trong").await).await;
    assert_eq!(
        (&peeked["text"], &peeked["saved"]),
        (&json!(""), &json!(true))
    );

    let refused = draft("http://127.0.0.1:1/x", json!({}));
    let report = bench.send(json!({ "doc": refused })).await;
    let peeked = peek(&bench, &report).await;
    assert_eq!(peeked["status"], json!(null));
    assert!(peeked["error"].as_str().unwrap().contains("127.0.0.1:1"));

    let change = json!({ "change": { "history": { "saveResponses": false } } });
    bench.call("settings.change", change).await;
    let peeked = peek(&bench, &send("/byte").await).await;
    assert_eq!(
        (&peeked["text"], &peeked["saved"]),
        (&json!(null), &json!(false))
    );
}
