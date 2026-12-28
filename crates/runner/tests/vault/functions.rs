//! Functions only change how a secret is written, so their result is guarded like the secret itself.

use std::sync::{Arc, Mutex};

use s1post_model::Collection;
use s1post_runner::{Event, Listener, Reveal, RunOptions, Runner};
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::{
    FakeVault, VALUE, failure, run,
    support::{after, before, collection, config, item, options},
};

/// Each part of the request has one place holding `text`.
fn holding(text: &str) -> [Value; 5] {
    [
        json!({"header": [{"key": "X-Key", "value": text}]}),
        json!({"url": format!("{{{{base}}}}/a?k={text}")}),
        json!({"method": "POST", "body": {"mode": "raw", "raw": text}}),
        json!({"auth": {"type": "bearer", "bearer": [{"key": "token", "value": text}]}}),
        json!({"auth": {"type": "awsv4", "awsv4": [
            {"key": "accessKey", "value": "a"}, {"key": "secretKey", "value": text},
            {"key": "region", "value": "r"}, {"key": "service", "value": "s"},
        ]}}),
    ]
}

#[tokio::test]
async fn the_result_reaches_only_the_listed_hosts() {
    let server = Server::start();
    let refused = format!(
        "\"token\" from the vault may not be sent to {}, so the request was not sent",
        server.host()
    );
    for text in [
        "{{vault:token | base64}}",
        "{{base | hmacSha256(vault:token) | hex}}",
        "{{gói}}",
        "{{gói | upper}}",
    ] {
        for part in holding(text) {
            let mut request = json!({"method": "GET", "url": "{{base}}/a"});
            for (key, value) in part.as_object().unwrap() {
                request[key] = value.clone();
            }
            let vault = Arc::new(FakeVault::with("token", VALUE, &["api.vi-du.vn"]));
            let wrap = before("pm.variables.set('gói', '{{vault:token | hex}}')");
            let ran = run(&server, &vault, &[item("A", request, json!([wrap]))]).await;
            assert_eq!(failure(&ran), refused, "{text} {part}");
        }
    }
    assert_eq!(server.trail(), "");
}

#[tokio::test]
async fn the_result_is_sent_to_a_listed_host_and_hidden_from_scripts() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", "khóa-ký", &["127.0.0.1"]));
    let request = json!({"method": "GET", "url": "{{base}}/a", "header": [
        {"key": "X-Key", "value": "{{vault:token | base64}}"},
        {"key": "X-Sign", "value": "{{tên | hmacSha256(vault:token) | hex}}"},
    ]});
    let read = "console.log(pm.request.headers.get('X-Key'), pm.request.headers.get('X-Sign'))";
    let events = json!([before("pm.variables.set('tên', 'an')"), after(read)]);
    let ran = run(&server, &vault, &[item("A", request, events)]).await;
    let sent = &server.requests()[0];
    assert_eq!(sent.header("X-Key"), Some("a2jDs2Eta8O9"));
    assert_eq!(
        sent.header("X-Sign"),
        Some("d1cd3e72ffade90f0febaec6ce1f79aa4b1c428eeb5d0629dffc1c0f6e4c5a61")
    );
    assert_eq!(ran.console(), ["**** ****"]);
}

#[derive(Default)]
struct Told(Mutex<Vec<String>>);

impl Listener for Told {
    fn on(&self, _: &Event) {}

    fn reveal(&self, what: Reveal<'_>) {
        if let Reveal::Secret(value) = what {
            self.0.lock().unwrap().push(value.to_owned());
        }
    }
}

#[tokio::test]
async fn whoever_listens_is_told_to_hide_the_result_too() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", "khóa-ký", &[]));
    let request = json!({"method": "GET", "url": "{{base}}/a?k={{vault:token | hex | upper}}"});
    let all = Collection::from_value(&collection(&[item("A", request, json!([]))])).unwrap();
    let options = RunOptions {
        vault: Some(vault),
        ..options(&server)
    };
    let told = Arc::new(Told::default());
    let runner = Runner::new(config()).unwrap();
    runner.run(&all, options, told.clone()).await.unwrap();
    let told = told.0.lock().unwrap().clone();
    assert_eq!(told, ["khóa-ký", "6B68C3B3612D6BC3BD"]);
}

#[tokio::test]
async fn a_value_is_never_read_as_a_template() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", "a{{base}}b", &[]));
    let request = json!({"method": "POST", "url": "{{base}}/a", "header": [
        {"key": "X-Key", "value": "{{vault:token}}"},
        {"key": "X-Hex", "value": "{{vault:token | hex}}"},
    ], "body": {"mode": "raw", "raw": "{{gián tiếp}}"}});
    let events = json!([before("pm.variables.set('gián tiếp', '{{vault:token}}')")]);
    let ran = run(&server, &vault, &[item("A", request, events)]).await;
    assert_eq!(ran.warnings(), Vec::<&str>::new());
    let sent = &server.requests()[0];
    assert_eq!(sent.header("X-Key"), Some("a{{base}}b"));
    assert_eq!(sent.header("X-Hex"), Some("617b7b626173657d7d62"));
    assert_eq!(sent.text(), "a{{base}}b");
}
