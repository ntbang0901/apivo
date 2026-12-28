//! Biết trước một lần gửi sẽ kéo theo những request nào.

use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn along(bench: &Bench, doc: &Value, parent: &str) -> Value {
    let params = json!({ "doc": doc, "parent": parent });
    bench.call("request.sentAlong", params).await
}

fn with_header(mut doc: Value, value: &str) -> Value {
    doc["headers"] = json!([{ "name": "X", "value": value }]);
    doc
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_that_will_be_sent_first_are_listed_with_their_method() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({ "token": "t" })));
    let bench = Bench::new().await;
    let accounts = json!({ "kind": "collection", "name": "Accounts" });
    let accounts = bench.add(None, accounts).await;
    let mut login = request("Sign in", server.url("/login"));
    login["method"] = "post".into();
    bench.add(Some(&accounts), login).await;
    let shop = json!({ "kind": "collection", "name": "Shop" });
    let shop = bench.add(None, shop).await;
    bench
        .add(Some(&shop), request("List", server.url("/list")))
        .await;
    let token = "{{$response('Sign in', '$.token', '15m')}} {{$response('List', '', 'always')}}";
    let look = with_header(request("Look", server.url("/look")), token);

    let found = along(&bench, &look, &shop).await;
    let expected = json!([
        { "name": "List", "method": "GET" },
        { "name": "Sign in", "method": "POST" },
    ]);
    assert_eq!(found, expected);

    // Response còn mới thì lần này không gửi lại.
    bench.send(json!({ "doc": look, "parent": shop })).await;
    let found = along(&bench, &look, &shop).await;
    assert_eq!(found, json!([{ "name": "List", "method": "GET" }]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_that_is_only_read_sends_nothing() {
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Shop" });
    let shop = bench.add(None, shop).await;
    let mut login = request("Sign in", "http://login.test");
    login["method"] = "POST".into();
    bench.add(Some(&shop), login).await;
    let look = with_header(
        request("Look", "http://look.test"),
        "{{$response('Sign in', '$.token')}}",
    );
    assert_eq!(along(&bench, &look, &shop).await, json!([]));
}
