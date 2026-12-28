use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

const JSON: [[&str; 2]; 1] = [["Content-Type", "application/json"]];

struct Shop {
    bench: Bench,
    collection: String,
    request: String,
}

impl Shop {
    async fn new(url: String, extra: Value) -> Self {
        let bench = Bench::new().await;
        let shop = json!({ "kind": "collection", "name": "Cửa hàng",
            "variables": [{ "name": "token", "secret": true }] });
        let collection = bench.add(None, shop).await;
        let set = json!({ "scope": collection, "name": "token", "value": "chuoi-rat-kin-1", "secret": true });
        bench.call("variables.set", set).await;
        let mut doc = request("Xem đơn", url);
        let fields = extra.as_object().unwrap().clone();
        doc.as_object_mut().unwrap().extend(fields);
        let request = bench.add(Some(&collection), doc).await;
        Self {
            bench,
            collection,
            request,
        }
    }

    async fn compose(&self) -> Value {
        let view = self
            .bench
            .call("item.read", json!({ "id": self.request }))
            .await;
        let mut doc = view["doc"].clone();
        doc.as_object_mut().unwrap().remove("kind");
        json!({ "item": self.request, "doc": doc })
    }

    async fn make(&self, report: &Value, more: Value) -> Value {
        let mut params = json!({ "report": report["id"], "response": report["response"],
            "request": self.compose().await, "name": "200 OK" });
        let more = more.as_object().unwrap().clone();
        params.as_object_mut().unwrap().extend(more);
        self.bench.call("example.make", params).await
    }

    /// Writes an example into the request file, then reads every file back.
    async fn save(&self, example: &Value) -> String {
        let view = self
            .bench
            .call("item.read", json!({ "id": self.request }))
            .await;
        let mut doc = view["doc"].clone();
        doc["examples"] = json!([example]);
        let params = json!({ "id": self.request, "doc": doc, "expected": view["revision"] });
        self.bench.call("item.save", params).await;
        self.bench.files()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_example_keeps_variables_and_loses_every_secret() {
    let replies = json!({ "/vao": {
        "body": r#"{"access_token":"tok-9f8e7d6c5b","ten":"An 🐸","ma":9007199254740993,"lai":"chuoi-rat-kin-1","phien":"phien-abcdef123"}"#,
        "headers": [
            ["Content-Type", "application/json"],
            ["Set-Cookie", "sid=phien-abcdef123; Path=/"],
            ["X-Api-Key", "khoa-server-77"],
            ["X-Ban", "3"],
        ]
    } });
    let server = Server::with_replies(&replies);
    let shop = Shop::new(
        server.url("/vao?khoa={{token}}"),
        json!({ "headers": [
            { "name": "Authorization", "value": "Bearer {{token}}" },
            { "name": "X-Mat-Khau", "value": "chuoi-rat-kin-1" },
        ] }),
    )
    .await;
    let report = shop.bench.send(shop.compose().await).await;
    let made = shop.make(&report, json!({})).await;
    let example = &made["example"];
    assert_eq!(made["masked"], 6, "{example:#}");
    assert_eq!(example["name"], "200 OK");
    assert_eq!(example["request"]["url"], server.url("/vao?khoa={{token}}"));
    assert_eq!(
        example["request"]["headers"][0]["value"],
        "Bearer {{token}}"
    );
    assert_eq!(example["request"]["headers"][1]["value"], "****");
    let body: Value = serde_json::from_str(example["response"]["body"].as_str().unwrap()).unwrap();
    assert_eq!(body["ten"], "An 🐸");
    let text = example["response"]["body"].as_str().unwrap();
    assert!(text.starts_with("{\n  \"access_token\""), "{text}");
    assert_eq!(body["access_token"], "****");
    assert_eq!(body["phien"], "****");
    assert!(
        example["response"]["body"]
            .as_str()
            .unwrap()
            .contains("9007199254740993")
    );

    let mut kept = example.clone();
    // The request part of the document was typed by the user and does not belong to the example.
    kept["id"] = json!("vi-du");
    let files = shop.save(&kept).await;
    for secret in ["tok-9f8e7d6c5b", "phien-abcdef123", "khoa-server-77"] {
        assert!(!files.contains(secret), "{files}");
    }
    let node = shop.bench.node(&shop.request).await;
    assert_eq!(node["examples"][0]["status"], 200);
    assert_eq!(node["examples"][0]["baseline"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn secrets_of_other_environments_are_known_too() {
    let replies = json!({ "/": { "body": "xin chào mat-khau-moi-truong-2", "headers": [["Content-Type", "text/plain"]] } });
    let server = Server::with_replies(&replies);
    let shop = Shop::new(server.url("/"), json!({})).await;
    let doc = json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "pw", "secret": true }] });
    let environment = shop.bench.add(None, doc).await;
    let set = json!({ "scope": environment, "name": "pw", "value": "mat-khau-moi-truong-2", "secret": true });
    shop.bench.call("variables.set", set).await;
    let report = shop.bench.send(shop.compose().await).await;
    let made = shop.make(&report, json!({})).await;
    assert_eq!(made["example"]["response"]["body"], "xin chào ****");
}

#[tokio::test(flavor = "multi_thread")]
async fn binary_bodies_are_kept_as_base64() {
    let bytes = b"\x89PNG\r\n\x1a\n\x00\x01\x02";
    let server = Server::with_replies(&json!({}));
    let reply =
        json!({ "bodyBase64": super_encode(bytes), "headers": [["Content-Type", "image/png"]] });
    server.reply("/anh", Reply::from_json(&reply));
    let shop = Shop::new(server.url("/anh"), json!({})).await;
    let report = shop.bench.send(shop.compose().await).await;
    let made = shop.make(&report, json!({})).await;
    let example = &made["example"];
    assert_eq!(example["response"]["base64"], true);
    let shown = shop
        .bench
        .call("example.show", json!({ "example": example }))
        .await;
    assert_eq!(shown["response"]["language"], "image");
    assert_eq!(shown["response"]["size"], bytes.len());
    let sides = json!({ "left": { "type": "example", "example": example }, "right": { "type": "history", "id": report["history"] } });
    let result = shop.bench.call("example.compare", sides).await;
    assert_eq!(
        (&result["count"], &result["form"]),
        (&json!(0), &json!("bytes"))
    );
}

fn super_encode(bytes: &[u8]) -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    STANDARD.encode(bytes)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_large_body_asks_first() {
    let long = format!(
        r#"{{"access_token":"tok-9f8e7d6c5b","a":"{}"}}"#,
        "ấ".repeat(2_000_000)
    );
    let server = Server::with_replies(&json!({ "/to": { "body": long, "headers": JSON } }));
    let shop = Shop::new(server.url("/to"), json!({})).await;
    let report = shop.bench.send(shop.compose().await).await;
    let made = shop.make(&report, json!({})).await;
    assert_eq!(made["example"], Value::Null);
    assert_eq!(made["large"]["size"], long.len());
    let head = shop.make(&report, json!({ "keep": "head" })).await;
    let response = &head["example"]["response"];
    assert_eq!(response["cut"], true);
    let body = response["body"].as_str().unwrap();
    assert!(body.len() <= 1024 * 1024 && !body.contains("tok-9f8e7d6c5b"));
    let whole = shop.make(&report, json!({ "keep": "whole" })).await;
    assert!(whole["example"]["response"]["body"].as_str().unwrap().len() > 5_000_000);
    let sides = json!({ "left": { "type": "example", "example": head["example"] },
        "right": { "type": "report", "id": report["id"], "response": report["response"] } });
    let result = shop.bench.call("example.compare", sides).await;
    assert_eq!(
        (&result["count"], &result["form"]),
        (&json!(0), &json!("cut"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_is_compared_with_an_example_and_with_an_old_send() {
    let first =
        r#"{"token":"tok-9f8e7d6c5b","time":1,"items":[{"id":1,"gia":10},{"id":2,"gia":20}]}"#;
    let second =
        r#"{"token":"tok-khac-hoan-toan","time":2,"items":[{"id":1,"gia":10},{"id":2,"gia":25}]}"#;
    let server = Server::with_replies(&json!({ "/don": { "body": first, "headers": JSON } }));
    let shop = Shop::new(server.url("/don"), json!({})).await;
    let old = shop.bench.send(shop.compose().await).await;
    let mut example = shop.make(&old, json!({})).await["example"].clone();
    server.reply(
        "/don",
        Reply::from_json(&json!({ "body": second, "headers": JSON, "status": 201 })),
    );
    let new = shop.bench.send(shop.compose().await).await;
    let live = json!({ "type": "report", "id": new["id"], "response": new["response"] });

    let against = async |left: Value, more: Value| {
        let mut params = json!({ "left": left, "right": live });
        params
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        shop.bench.call("example.compare", params).await
    };
    let result = against(
        json!({ "type": "example", "example": example }),
        json!({ "texts": true }),
    )
    .await;
    assert_eq!(result["count"], 3, "{result:#}");
    assert_eq!(result["masked"], true);
    assert_eq!(result["status"], json!([200, 201]));
    assert_eq!(result["changes"][1]["path"], "$.items[1].gia");
    assert_eq!(result["changes"][1]["pattern"], "$.items[*].gia");
    assert!(
        result["texts"]["left"]
            .as_str()
            .unwrap()
            .contains("\n  \"time\": 1")
    );

    let rules = json!({ "ignored": ["$.time", "status"], "anyOrder": false, "key": "id", "keyOrder": false });
    let result = against(
        json!({ "type": "example", "example": example }),
        json!({ "rules": rules }),
    )
    .await;
    assert_eq!(result["count"], 1);
    assert_eq!(result["texts"], Value::Null);

    let result = against(
        json!({ "type": "history", "id": old["history"] }),
        json!({}),
    )
    .await;
    assert_eq!(result["count"], 4, "the token really changed: {result:#}");

    example["response"]["status"] = json!(0);
    example["response"]["headers"] = json!([]);
    let result = against(json!({ "type": "example", "example": example }), json!({})).await;
    assert_eq!(result["count"], 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_can_have_examples_and_a_lost_response_says_so() {
    let server = Server::with_replies(&json!({ "/": { "body": "", "status": 204 } }));
    let shop = Shop::new(server.url("/"), json!({})).await;
    let doc = json!({ "name": "Nháp", "method": "GET", "url": server.url("/") });
    let compose = json!({ "doc": doc, "parent": shop.collection });
    let report = shop.bench.send(compose.clone()).await;
    let mut params = json!({ "report": report["id"], "response": report["response"], "request": compose, "name": "204" });
    let made = shop.bench.call("example.make", params.clone()).await;
    assert_eq!(made["example"]["response"]["status"], 204);
    assert_eq!(made["example"]["response"]["body"], "");
    params["report"] = json!("khong-co");
    let error = shop.bench.fails("example.make", params).await;
    assert!(error.message.contains("memory"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_matches_the_example_made_from_it() {
    for body in [
        r#"{"pin":123456,"access_token":9007199254740993,"password":true,"token":null}"#,
        r#"[{"key":"api_key","value":"kv-9988aa"},{"name":"token","value":"kv-77"}]"#,
        r#"{"tokens":["abc-def-12345"],"password":{"hash":"h4sh-1"},"data":"chuoi-rat-kin-1"}"#,
    ] {
        let server = Server::with_replies(&json!({ "/": { "body": body, "headers": JSON } }));
        let shop = Shop::new(server.url("/"), json!({})).await;
        let report = shop.bench.send(shop.compose().await).await;
        let made = shop.make(&report, json!({})).await;
        let text = made["example"]["response"]["body"].as_str().unwrap();
        assert!(text.contains("****"), "{text}");
        for secret in ["123456", "9007199254740993", "kv-", "12345", "h4sh"] {
            assert!(!text.contains(secret), "{text}");
        }
        let sides = json!({ "left": { "type": "example", "example": made["example"] },
            "right": { "type": "report", "id": report["id"], "response": report["response"] } });
        let result = shop.bench.call("example.compare", sides).await;
        assert_eq!(result["count"], 0, "{text} {:#}", result["changes"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_example_is_shown_right_when_the_server_used_an_old_charset() {
    let server = Server::with_replies(&json!({}));
    let kind = "text/plain; charset=windows-1258";
    let reply =
        json!({ "bodyBase64": super_encode(b"Vi\xea\xf2t"), "headers": [["Content-Type", kind]] });
    server.reply("/", Reply::from_json(&reply));
    let shop = Shop::new(server.url("/"), json!({})).await;
    let report = shop.bench.send(shop.compose().await).await;
    let made = shop.make(&report, json!({})).await;
    assert_eq!(made["example"]["response"]["body"], "Việt");
    let shown = shop
        .bench
        .call("example.show", json!({ "example": made["example"] }))
        .await;
    let view = json!({ "view": { "id": shown["id"], "contentType": kind }, "index": 0 });
    assert_eq!(shop.bench.call("response.part", view).await, "Việt");
}
