use std::sync::Arc;

use s1post_core::WireUrl;
use s1post_model::{Collection, Encoding, UrlDef};
use s1post_runner::{Event, FilledDoc, Listener, RunOptions, Runner};
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::{
    FakeVault, VALUE, elsewhere,
    support::{collection, config, item, options},
};

struct Silent;

impl Listener for Silent {
    fn on(&self, _: &Event) {}
}

async fn fill(server: &Server, vault: &Arc<FakeVault>, doc: Value) -> Result<FilledDoc, String> {
    let chat = item("Chat", json!({ "url": "{{base}}/chat" }), json!([]));
    let collection = Collection::from_value(&collection(&[chat])).unwrap();
    let options = RunOptions {
        vault: Some(vault.clone()),
        ..options(server)
    };
    let runner = Runner::new(config()).unwrap();
    runner
        .fill(&collection, options, doc, Arc::new(Silent))
        .await
}

fn wire(url: &str) -> WireUrl {
    UrlDef::parse(url).to_wire(Encoding::Standard).unwrap()
}

#[tokio::test]
async fn every_string_is_filled_while_keys_and_other_values_stay() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", VALUE, &["127.0.0.1"]));
    let doc = json!({
        "{{base}}": "khóa giữ nguyên",
        "url": "{{base}}/phòng",
        "message": { "type": "json", "text": "{ // chú thích\n \"k\": \"{{vault:token}}\" }" },
        "list": ["{{chưa có}}", 7, true, null, ""],
        "auth": { "type": "bearer", "token": "{{vault:token}}" },
    });
    let filled = fill(&server, &vault, doc).await.unwrap();
    let text = format!("{{ // chú thích\n \"k\": \"{VALUE}\" }}");
    assert_eq!(
        filled.doc,
        json!({
            "{{base}}": "khóa giữ nguyên",
            "url": server.url("/phòng"),
            "message": { "type": "json", "text": text },
            "list": ["{{chưa có}}", 7, true, null, ""],
            "auth": { "type": "bearer", "token": VALUE },
        })
    );
    assert_eq!(filled.missing, ["chưa có"]);
    assert!(filled.items.check(&wire(&server.url("/"))).is_ok());
    let barred = filled
        .items
        .check(&wire(&elsewhere(&server, "/")))
        .unwrap_err();
    assert_eq!(barred.secret, "token");
    assert!(barred.host.starts_with("localhost"));
}

#[tokio::test]
async fn a_value_that_comes_back_through_another_response_is_still_guarded() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("khóa", "abc123XYZ", &["127.0.0.1"]));
    let login = item(
        "Đăng nhập",
        json!({ "method": "POST", "url": "{{base}}/login", "body": { "mode": "raw", "raw": "{{vault:khóa}}" } }),
        json!([]),
    );
    let chat = item("Chat", json!({ "url": "{{base}}/chat" }), json!([]));
    let collection = Collection::from_value(&collection(&[chat, login])).unwrap();
    let options = RunOptions {
        vault: Some(vault.clone()),
        ..options(&server)
    };
    let doc = json!({ "text": "{{$response('Đăng nhập', '$.body', 'auto')}}" });
    let filled = Runner::new(config())
        .unwrap()
        .fill(&collection, options, doc, Arc::new(Silent))
        .await
        .unwrap();
    assert_eq!(filled.doc["text"], "abc123XYZ");
    assert!(filled.items.check(&wire(&elsewhere(&server, "/"))).is_err());
}

#[tokio::test]
async fn an_item_the_document_does_not_use_bars_nothing() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", VALUE, &["127.0.0.1"]));
    let filled = fill(&server, &vault, json!({ "text": "chào {{base}}" }))
        .await
        .unwrap();
    assert!(vault.asked.lock().unwrap().is_empty());
    assert!(filled.items.check(&wire(&elsewhere(&server, "/"))).is_ok());
}

#[tokio::test]
async fn a_locked_vault_says_why_nothing_was_filled() {
    let server = Server::start();
    let vault = Arc::new(FakeVault {
        locked: true,
        ..FakeVault::default()
    });
    let error = fill(&server, &vault, json!({ "text": "{{vault:token}}" }))
        .await
        .err();
    assert_eq!(error.as_deref(), Some("the vault is locked"));
}
