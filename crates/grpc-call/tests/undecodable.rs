//! Local definitions older than the server's: unreadable messages still show and the stream keeps running.

mod support;

use std::sync::Arc;

use s1post_grpc::{Schema, Sources};
use s1post_runner::call::Say;
use s1post_testkit::grpc::GrpcServer;
use serde_json::{Value, json};
use support::{Shop, answer, config, grpc, start, view};

/// The same method name, but field 2 of the reply is a number while the server sends a string.
struct Outdated;

impl Sources for Outdated {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let text = "syntax = \"proto3\";\npackage shop.v1;\n\
             message Sent { string customer_name = 2; }\n\
             message Back { int32 customer_name = 2; }\n\
             service Orders { rpc Chat(stream Sent) returns (stream Back); }\n";
        (path == "old.proto").then(|| text.into())
    }
}

#[tokio::test]
async fn a_message_that_does_not_fit_the_definition_is_shown_raw_and_the_stream_goes_on() {
    let server = GrpcServer::start();
    let schema = Schema::compile(&Outdated, &["old.proto".to_owned()], &[]).unwrap();
    let call = grpc(&server.url(), "shop.v1.Orders/Chat", &[]);
    let mut open = start(config(), Arc::new(Shop::with(schema)), call);
    open.wait_for("opened").await;
    open.say(Say::Message(r#"{"customer_name": "a"}"#.into()));
    open.wait_for("in ").await;
    open.say(Say::Message(r#"{"customer_name": "b"}"#.into()));
    open.say(Say::Finish);
    let outcome = open.outcome().await;

    assert_eq!(view(&outcome)["code"], 0, "{:?}", view(&outcome));
    assert_eq!(view(&outcome)["received"], 2);
    let body: Value = serde_json::from_slice(&answer(&outcome).body).unwrap();
    // `12 01 61` is field 2, the string "a".
    assert_eq!(body[0]["@bytes"], json!("EgFh"), "{body}");
    let reason = body[0]["@error"].as_str().unwrap();
    assert!(reason.contains("shop.v1.Back"), "{reason}");
    let notes = &answer(&outcome).notes;
    assert!(
        notes
            .iter()
            .any(|note| note.starts_with("2 messages do not match")),
        "{notes:?}"
    );
}
