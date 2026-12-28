//! Non-HTTP items: the engine substitutes variables and inherited auth, then hands over to the caller.

mod support;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use s1post_model::{CallDef, Collection, Node};
use s1post_runner::{
    Event, Listener, Runner,
    call::{Answer, Call, CallError, Caller},
};
use s1post_testkit::Server;
use serde_json::{Value, json};
use support::{collection, config, get, options};

#[derive(Debug, Default)]
struct Echo(Mutex<Vec<String>>);

#[async_trait]
impl Caller for Echo {
    fn kind(&self) -> &'static str {
        "grpc"
    }

    async fn call(&self, call: Call) -> Result<Answer, CallError> {
        let auth = call.auth.map(|auth| auth.kind);
        let first = call.fill.text(&call.raw[0]).await.unwrap().text;
        let second = call.fill.text(&call.raw[0]).await.unwrap().text;
        let seen = json!({
            "url": call.url,
            "headers": call.headers,
            "doc": call.doc,
            "auth": auth,
        });
        let mut all = self.0.lock().unwrap();
        all.extend([seen.to_string(), first, second]);
        Err(CallError::NotSent("enough".into()))
    }
}

#[derive(Default)]
struct Warnings(Mutex<Vec<String>>);

impl Listener for Warnings {
    fn on(&self, event: &Event) {
        if let Event::Warning { text, .. } = event {
            self.0.lock().unwrap().push(text.clone());
        }
    }
}

/// A one-item collection with that item turned into a gRPC call.
fn calling(raw: &str) -> Collection {
    let mut root = collection(&[get("A", "/shop.v1.Orders")]);
    root["auth"] = json!({"type": "bearer", "bearer": [{"key": "token", "value": "{{who}}"}]});
    root["item"][0]["request"]["header"] = json!([{"key": "x-shop", "value": "{{who}}"}]);
    let mut collection = Collection::from_value(&root).unwrap();
    let Node::Item(item) = &mut collection.nodes[0] else {
        panic!("expected a request");
    };
    item.call = Some(CallDef {
        kind: "grpc".into(),
        doc: json!({"method": "shop.v1.Orders/Echo", "options": {"serverName": "{{who}}.test"}}),
        raw: vec![raw.into()],
    });
    collection
}

async fn run(callers: Vec<Arc<dyn Caller>>, server: &Server) -> Vec<String> {
    let warnings = Arc::new(Warnings::default());
    let mut options = options(server);
    options.callers = callers;
    options.environment.set("who", json!("an"));
    let runner = Runner::new(config()).unwrap();
    let collection = calling(r#"{"id": "{{$guid}}", "who": "{{who}}"}"#);
    runner
        .run(&collection, options, warnings.clone())
        .await
        .unwrap();
    std::mem::take(&mut warnings.0.lock().unwrap())
}

#[tokio::test]
async fn call_gets_substituted_strings_inherited_auth_and_fills_each_message_again() {
    let server = Server::start();
    let echo = Arc::new(Echo::default());
    run(vec![echo.clone()], &server).await;

    let seen = echo.0.lock().unwrap().clone();
    let head: Value = serde_json::from_str(&seen[0]).unwrap();
    assert_eq!(head["url"], format!("{}/shop.v1.Orders", server.url("")));
    assert_eq!(head["headers"], json!([["x-shop", "an"]]));
    assert_eq!(head["auth"], "bearer");
    assert_eq!(head["doc"]["method"], "shop.v1.Orders/Echo");
    assert_eq!(head["doc"]["options"]["serverName"], "an.test");
    assert!(seen[1].contains(r#""who": "an""#), "{}", seen[1]);
    assert_ne!(seen[1], seen[2], "each message is substituted on its own");
}

#[tokio::test]
async fn kind_without_a_caller_is_skipped_with_a_note() {
    let server = Server::start();
    let warnings = run(vec![], &server).await;
    assert!(
        warnings[0].starts_with("skipped request gRPC"),
        "{warnings:?}"
    );
}
