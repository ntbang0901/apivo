//! Knowing beforehand which requests a send will bring along.

use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn along(bench: &Bench, doc: &Value, parent: &str) -> Value {
    let params = json!({ "doc": doc, "parent": parent });
    bench.call("request.sentAlong", params).await["requests"].clone()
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

    // The response is still fresh, so it is not sent again this time.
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

/// Collection "Shop" with a POST "Sign in" that asks for a code, and a request whose script runs it.
async fn calling_script(bench: &Bench, server: &Server, script: &str) -> (String, Value) {
    let shop = json!({ "kind": "collection", "name": "Shop" });
    let shop = bench.add(None, shop).await;
    let login = request("Sign in", server.url("/login"));
    let mut login = with_header(login, "{{?One-time code}}");
    login["method"] = "POST".into();
    bench.add(Some(&shop), login).await;
    let mut look = request("Look", server.url("/look"));
    look["scripts"] = json!({ "beforeRequest": script, "afterResponse": "" });
    (shop, look)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_a_script_runs_by_name_is_listed_and_asks_before_the_send() {
    let server = Server::start();
    let bench = Bench::new().await;
    let script =
        "if (!pm.environment.get('token')) {\n  await pm.execution.runRequest('Sign in');\n}";
    let (shop, look) = calling_script(&bench, &server, script).await;

    let found = along(&bench, &look, &shop).await;
    assert_eq!(found, json!([{ "name": "Sign in", "method": "POST" }]));
    let params = json!({ "doc": look, "parent": shop });
    let asked = bench.call("request.questions", params).await;
    assert_eq!(asked[0]["name"], "One-time code", "{asked}");

    let answers = json!({ "One-time code": "424242" });
    bench
        .send(json!({ "doc": look, "parent": shop, "answers": answers }))
        .await;
    let codes: Vec<_> = server
        .requests()
        .iter()
        .filter_map(|one| one.header("X").map(str::to_owned))
        .collect();
    assert_eq!(codes, ["424242"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_is_commented_out_or_only_quoted_sends_nothing_along() {
    let server = Server::start();
    let bench = Bench::new().await;
    let script = "// await pm.execution.runRequest('Sign in');\n\
        /* pm.execution.runRequest('Sign in') */\n\
        console.log(\"pm.execution.runRequest('Sign in')\");";
    let (shop, look) = calling_script(&bench, &server, script).await;
    assert_eq!(along(&bench, &look, &shop).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_that_chooses_a_request_while_it_runs_is_reported() {
    let server = Server::start();
    let bench = Bench::new().await;
    let script = "const name = 'Sign in';\nawait pm.execution.runRequest(name);";
    let (shop, look) = calling_script(&bench, &server, script).await;
    let params = json!({ "doc": look, "parent": shop });
    let found = bench.call("request.sentAlong", params).await;
    assert_eq!(found, json!({ "requests": [], "chosenLater": true }));

    let written = with_header(request("Look", server.url("/look")), "x");
    let params = json!({ "doc": written, "parent": shop });
    let found = bench.call("request.sentAlong", params).await;
    assert_eq!(found, json!({ "requests": [], "chosenLater": false }));
}

fn socket(header: &str, message: &str) -> Value {
    json!({
        "kind": "websocket",
        "name": "Feed",
        "url": "ws://feed.test",
        "headers": [{ "name": "X", "value": header }],
        "message": { "type": "text", "text": message },
    })
}

/// A message only brings along what it needs itself: headers and scripts only run on connect.
#[tokio::test(flavor = "multi_thread")]
async fn a_websocket_message_lists_only_what_the_message_itself_sends() {
    let bench = Bench::new().await;
    let script = "await pm.execution.runRequest('Sign in');";
    let shop = json!({
        "kind": "collection", "name": "Shop",
        "scripts": { "beforeRequest": script, "afterResponse": "" },
    });
    let shop = bench.add(None, shop).await;
    for (name, method) in [("Sign in", "POST"), ("Open", "POST"), ("Send", "PUT")] {
        let mut doc = request(name, "http://api.test");
        doc["method"] = method.into();
        bench.add(Some(&shop), doc).await;
    }
    let header = "{{$response('Open', '$.t', 'always')}}";

    let connecting = along(&bench, &socket(header, ""), &shop).await;
    let names: Vec<&str> = connecting
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 2, "{connecting}");
    assert!(
        names.contains(&"Open") && names.contains(&"Sign in"),
        "{names:?}"
    );

    let message = "{{$response('Send', '$.t', 'always')}}";
    let sending = along(&bench, &socket(header, message), &shop).await;
    assert_eq!(sending, json!([{ "name": "Send", "method": "PUT" }]));
    assert_eq!(
        along(&bench, &socket(header, "ping"), &shop).await,
        json!([])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_websocket_does_not_ask_for_scripts_it_never_runs() {
    let bench = Bench::new().await;
    let script = "await pm.execution.runRequest('Sign in');";
    let shop = json!({
        "kind": "collection", "name": "Shop",
        "scripts": { "beforeRequest": "", "afterResponse": script },
    });
    let shop = bench.add(None, shop).await;
    let login = with_header(request("Sign in", "http://api.test"), "{{?One-time code}}");
    bench.add(Some(&shop), login).await;
    let params = json!({ "doc": socket("x", "ping"), "parent": shop });
    assert_eq!(bench.call("request.questions", params).await, json!([]));
}
