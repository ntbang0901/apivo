mod support;

use s1post_service::AppEvent;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use support::{Bench, heard};

fn doc(url: String, before: &str, after: &str) -> Value {
    json!({
        "name": "Xem", "method": "GET", "url": url,
        "scripts": { "beforeRequest": before, "afterResponse": after },
    })
}

#[tokio::test]
async fn tests_run_again_on_the_answer_already_here() {
    let server = Server::start();
    server.reply(
        "/don",
        Reply::json(&json!({ "ma": "đơn 7", "tong": 9_007_199_254_740_993_i64 })).status(201),
    );
    let bench = Bench::new().await;
    let before = "pm.test('trước', () => {})";
    let wrong = "pm.test('mã', () => pm.response.to.have.status(200)); pm.globals.set('lần', 1)";
    let first = bench
        .send(json!({ "doc": doc(server.url("/don?x=1"), before, wrong) }))
        .await;
    assert_eq!(first["tests"][1]["state"], "failed");

    let right = format!(
        "pm.test('mã', () => pm.response.to.have.status(201));
         pm.test('thân', () => pm.expect(pm.response.json().ma).to.eql('đơn 7'));
         pm.test('biến', () => pm.expect(pm.globals.get('lần')).to.eql(1));
         pm.globals.set('lần', 2);
         console.log('chạy lại', pm.request.url.toString());
         pm.sendRequest('{}', () => {{}});",
        server.url("/phu")
    );
    let mut events = bench.app.events();
    let params = json!({ "request": { "doc": doc(server.url("/don?x=1"), before, &right) }, "report": first });
    let again = bench.call("request.retest", params).await;
    let states: Vec<_> = again["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| {
            (
                test["name"].as_str().unwrap(),
                test["state"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        states,
        [
            ("trước", "passed"),
            ("mã", "passed"),
            ("thân", "passed"),
            ("biến", "passed")
        ]
    );
    assert_eq!(again["response"], first["response"]);
    assert_eq!(server.trail(), "/don?x=1 /phu");
    heard(&mut events, |event| {
        matches!(event, AppEvent::ValuesChanged { .. })
    })
    .await;
    let lines = bench.call("console.list", json!({})).await.to_string();
    assert!(lines.contains("chạy lại"), "{lines}");
}

#[tokio::test]
async fn an_answer_that_is_gone_cannot_be_tested() {
    let bench = Bench::new().await;
    let request = json!({ "doc": doc("http://a.vn".into(), "", "") });
    let error = bench
        .fails(
            "request.retest",
            json!({ "request": request, "report": {} }),
        )
        .await;
    assert!(
        error.message.contains("không có response"),
        "{}",
        error.message
    );
    let report = json!({ "id": "đã-mất", "response": { "status": 200 } });
    let error = bench
        .fails(
            "request.retest",
            json!({ "request": request, "report": report }),
        )
        .await;
    assert!(
        error.message.contains("không còn trong bộ nhớ"),
        "{}",
        error.message
    );
}
