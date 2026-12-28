use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, request};

/// The server answers like the API the template describes, in the template's request order.
fn replies(id: &str) -> Value {
    let json = |status: u16, body: Value| json!({ "status": status, "headers": [["Content-Type", "application/json"]], "body": body });
    let fine = json(200, json!({}));
    let refused = json(401, json!({}));
    match id {
        "crud-rest" => json!({
            "/items": [json(200, json!([{ "id": 1 }])), json(201, json!({ "id": 7 }))],
            "/items/7": [fine, fine, fine, { "status": 204 }, json(404, json!({}))],
        }),
        "login-token" => json!({
            "/auth/login": json(200, json!({ "accessToken": "mot", "refreshToken": "hai" })),
            "/auth/refresh": json(200, json!({ "data": { "token": "ba" } })),
            "/me": [fine, refused],
            "/auth/logout": fine,
        }),
        "api-key" => json!({ "/items": [fine, refused, fine] }),
        "pagination" => json!({
            "/items": json(200, json!({ "items": [{ "id": 1 }], "nextCursor": "c2" })),
        }),
        "files" => json!({
            "/files": json(201, json!({ "id": "f1" })),
            "/files/f1": [{ "status": 200, "body": "id,name" }, { "status": 206, "body": "id,name" }],
        }),
        "webhook" => json!({ "/webhook": [fine, fine, refused] }),
        "graphql" => json!({ "/graphql": json(200, json!({ "data": { "__typename": "Query" } })) }),
        "health-check" => {
            json!({ "/health": fine, "/ready": fine, "/khong-co": json(404, json!({})) })
        }
        other => panic!("mẫu {other} chưa có server giả"),
    }
}

/// The address the user will fill into the template.
fn address(name: &str, server: &Server) -> Option<String> {
    match name {
        "base" => Some(server.url("")),
        "target" => Some(server.url("/webhook")),
        "endpoint" => Some(server.url("/graphql")),
        _ => None,
    }
}

async fn send_all(bench: &Bench, id: &str) -> Vec<Value> {
    let node = bench.node(id).await;
    if node["kind"] == "request" {
        let view = bench.call("item.read", json!({ "id": id })).await;
        let report = bench.send(json!({ "item": id, "doc": view["doc"] })).await;
        return vec![report];
    }
    let mut reports = vec![];
    for child in node["children"].as_array().unwrap() {
        reports.extend(Box::pin(send_all(bench, child.as_str().unwrap())).await);
    }
    reports
}

#[tokio::test(flavor = "multi_thread")]
async fn every_template_works_once_the_address_is_filled_in() {
    let bench = Bench::new().await;
    let vi = json!({ "language": "vi" });
    let list = bench.call("template.list", vi).await;
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 8);
    for info in list {
        assert_eq!(info["problem"], Value::Null, "{info}");
        let id = info["id"].as_str().unwrap();
        let server = Server::with_replies(&replies(id));
        let params = json!({ "id": id, "language": "vi" });
        let view = bench.call("template.read", params).await;
        let mut values = json!({});
        for blank in view["ask"].as_array().unwrap() {
            let name = blank["name"].as_str().unwrap();
            assert!(!blank["label"].as_str().unwrap().is_empty(), "{id}: {name}");
            let filled = address(name, &server);
            let secret = || Some("mat-khau-thu".to_owned()).filter(|_| blank["secret"] == true);
            if let Some(value) = filled.or_else(secret) {
                values[name] = json!(value);
            }
        }
        let params = json!({ "id": id, "name": "Thử", "values": values, "language": "vi" });
        let created = bench.call("template.use", params).await;
        let reports = send_all(&bench, created["id"].as_str().unwrap()).await;
        assert_eq!(json!(reports.len()), info["requests"], "{id}");
        for report in &reports {
            assert_eq!(report["state"], "answered", "{id}: {report}");
            assert_eq!(report["scriptErrors"], json!([]), "{id}");
            assert_eq!(report["warnings"], json!([]), "{id}");
            let tests = report["tests"].as_array().unwrap();
            assert!(
                tests.iter().all(|test| test["state"] == "passed"),
                "{id}: {tests:?}"
            );
        }
        for sent in server.requests() {
            let whole = format!("{} {:?} {}", sent.line, sent.headers, sent.text());
            assert!(!whole.contains("{{"), "{id}: {whole}");
        }
        if id == "webhook" {
            let sent = server.requests();
            assert_eq!(sent[0].header("x-event-id"), sent[1].header("x-event-id"));
            assert_eq!(sent[0].header("x-signature").unwrap().len(), 7 + 64);
        }
        if id == "pagination" {
            assert_eq!(sent_targets(&server)[2], "/items?limit=20");
        }
    }
    assert!(!bench.files().contains("mat-khau-thu"));
}

fn sent_targets(server: &Server) -> Vec<String> {
    let requests = server.requests();
    requests.iter().map(|one| one.target().to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn templates_speak_the_language_of_the_app() {
    let bench = Bench::new().await;
    let texts = async |language: &str| {
        let params = json!({ "language": language });
        let list = bench.call("template.list", params).await;
        let mut all = list.to_string();
        for info in list.as_array().unwrap() {
            let params = json!({ "id": info["id"], "language": language });
            all += &bench.call("template.read", params).await.to_string();
        }
        all
    };
    let vi = texts("vi").await;
    assert!(vi.contains("Đăng nhập") && !vi.contains("||The"), "{vi}");
    let en = texts("en").await;
    let has_vietnamese = |c: char| "ạảãấầẩậắằặẻẽếềểệỉịọỏốồổộớờởợụủứừửữựỳỷỹđ".contains(c);
    let left: String = en.chars().filter(|c| has_vietnamese(*c)).collect();
    assert_eq!(left, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_saved_as_a_template_leaves_its_secrets_behind() {
    let bench = Bench::new().await;
    let shop = json!({
        "kind": "collection", "name": "Cửa hàng",
        "auth": { "type": "apikey", "key": "X-Khoa", "value": "bi-mat-mot", "in": "header" },
        "variables": [
            { "name": "base", "value": "http://a.test", "description": "Địa chỉ" },
            { "name": "apiToken", "value": "bi-mat-hai" },
            { "name": "khoa", "secret": true },
        ],
    });
    let shop = bench.add(None, shop).await;
    let set = json!({ "scope": shop, "name": "khoa", "value": "bi-mat-ba", "secret": true });
    bench.call("variables.set", set).await;
    let origin = bench
        .add(
            Some(&shop),
            request("Gốc", "http://ten:bi-mat-bon@a.test/x"),
        )
        .await;
    let doc = json!({
        "kind": "request", "name": "Gửi", "method": "POST", "url": "{{base}}/don",
        "params": [{ "name": "access_token", "value": "bi-mat-nam" }, { "name": "keyword", "value": "áo" }],
        "headers": [{ "name": "Authorization", "value": "Bearer bi-mat-sau" }, { "name": "X-Loai", "value": "a" }],
        "auth": { "type": "oauth2", "clientSecret": "bi-mat-chin",
            "tokenRequestParams": [{ "key": "client_secret", "value": "bi-mat-muoi" }] },
        "body": { "type": "json", "text": "{\"password\": \"bi-mat-bay\", \"ten\": \"An\"}" },
        "scripts": { "beforeRequest": "const k = 'bi-mat-ba';" },
        "examples": [{ "id": "e", "name": "Tốt", "response": { "status": 200, "body": "{\"token\":\"bi-mat-tam\"}" } }],
    });
    bench.add(Some(&shop), doc).await;
    let params = json!({ "ids": [origin], "place": { "parent": shop } });
    bench.call("item.link", params).await;

    let params = json!({ "item": shop, "name": "Mẫu của tôi", "about": "" });
    let saved = bench.call("template.save", params).await;
    let file = bench.data_dir().join("templates");
    let file = file.join(format!("{}.json", saved["id"].as_str().unwrap()));
    let text = std::fs::read_to_string(file).unwrap();
    assert!(!text.contains("bi-mat"), "{text}");
    assert!(text.contains("áo") && text.contains("An") && text.contains("X-Khoa"));
    assert!(!saved["blanked"].as_array().unwrap().is_empty());

    let vi = json!({ "language": "vi" });
    let list = bench.call("template.list", vi).await;
    assert_eq!(list[0]["name"], "Mẫu của tôi");
    assert_eq!(list[0]["mine"], true);
    let mine = json!({ "id": saved["id"], "language": "vi" });
    let view = bench.call("template.read", mine.clone()).await;
    assert_eq!(view["ask"][0]["label"], "Địa chỉ");
    assert_eq!(view["ask"][1]["secret"], true);
    assert_eq!(view["tree"]["children"][2]["doc"]["link"], Value::Null);

    // Usable after the next launch, then deleted.
    let bench = bench.restart().await;
    let values = json!({ "base": "http://b.test" });
    let params = json!({ "id": saved["id"], "name": "Từ mẫu", "values": values, "language": "vi" });
    let created = bench.call("template.use", params).await;
    let id = created["id"].as_str().unwrap();
    let doc = bench.call("item.read", json!({ "id": id })).await;
    assert_eq!(doc["doc"]["variables"][0]["value"], "http://b.test");
    let params = json!({ "id": saved["id"] });
    bench.call("template.remove", params).await;
    bench.fails("template.read", mine).await;
    let params = json!({ "id": "../s1post" });
    bench.fails("template.remove", params).await;
}
