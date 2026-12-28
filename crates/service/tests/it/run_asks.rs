//! A request sent on behalf with a question asks the user right when needed.

use s1post_service::{AppEvent, Events};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{
    Bench, heard,
    leaks::{assert_not_on_disk, assert_nowhere},
    request,
    runs::{everything, item},
};

const TOKEN: &str = "bi-mat-rat-dai-9";

/// Request "Xem" takes a token from "Đăng nhập" in another collection, which asks `question`.
async fn shop(bench: &Bench, server: &Server, question: &str, resend: &str) -> String {
    server.reply("/vao", Reply::json(&json!({ "token": TOKEN })));
    let accounts = json!({ "kind": "collection", "name": "Tài khoản" });
    let accounts = bench.add(None, accounts).await;
    let mut login = request("Đăng nhập", server.url("/vao"));
    login["headers"] = json!([{ "name": "X", "value": question }]);
    bench.add(Some(&accounts), login).await;
    let orders = json!({ "kind": "collection", "name": "Đơn hàng" });
    let orders = bench.add(None, orders).await;
    let mut look = request("Xem", server.url("/xem"));
    let token = format!("{{{{$response('Đăng nhập', '$.token', '{resend}')}}}}");
    look["headers"] = json!([{ "name": "X", "value": token }]);
    bench.add(Some(&orders), look).await;
    orders
}

fn sent(server: &Server) -> Vec<String> {
    let all = server.requests();
    let own = all.iter().filter_map(|one| one.header("X"));
    own.map(str::to_owned).collect()
}

async fn asked(events: &mut Events) -> Value {
    let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
    let AppEvent::Asked { ask } = heard(events, asked).await else {
        unreachable!()
    };
    serde_json::to_value(ask).unwrap()
}

/// Runs three iterations, answers the first question and counts further asks.
async fn run_and_reply(bench: &Bench, orders: &str, reply: Value) -> (Value, usize) {
    let mut events = bench.app.events();
    let params = json!({ "targets": [orders], "config": { "iterations": 3 } });
    let entry = bench.call("run.start", params).await;
    let ask = asked(&mut events).await;
    assert_eq!(ask["run"], entry["id"]);
    assert_eq!(ask["about"]["type"], "questions");
    assert_eq!(ask["about"]["request"], "Đăng nhập");
    let answer = json!({ "id": ask["id"], "answer": reply });
    bench.call("asks.answer", answer).await;
    let mut more = 0;
    loop {
        let next =
            |event: &AppEvent| matches!(event, AppEvent::Asked { .. } | AppEvent::RunEnded { .. });
        if matches!(heard(&mut events, next).await, AppEvent::RunEnded { .. }) {
            break;
        }
        more += 1;
    }
    let opened = bench.call("run.open", json!({ "run": entry["id"] })).await;
    (opened, more)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_sent_along_asks_its_question_once_for_the_whole_run() {
    let server = Server::start();
    let bench = Bench::new().await;
    let orders = shop(&bench, &server, "{{?*Mã OTP}}", "always").await;
    let reply = json!({ "filled": { "Mã OTP": "kin-nhu-bung" } });
    let (opened, more) = run_and_reply(&bench, &orders, reply).await;
    assert_eq!(more, 0);
    assert_eq!(opened["entry"]["counts"]["passed"], 3);
    let bearer = TOKEN;
    let round = ["kin-nhu-bung", bearer];
    assert_eq!(sent(&server), [round, round, round].concat());
    let seen = everything(&bench, &opened).await;
    assert_nowhere(seen.as_bytes(), "kin-nhu-bung", "kết quả");
    assert_not_on_disk(bench.dir(), "kin-nhu-bung");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_the_user_refuses_is_not_asked_again() {
    let server = Server::start();
    let bench = Bench::new().await;
    let orders = shop(&bench, &server, "{{?Mã OTP}}", "auto").await;
    let (opened, more) = run_and_reply(&bench, &orders, json!("deny")).await;
    assert_eq!(more, 0);
    assert_eq!(opened["entry"]["counts"]["errors"], 3);
    let view = item(&bench, &opened, 2).await;
    let error = &view["report"]["error"];
    assert_eq!(error["kind"], "unanswered", "{error}");
    assert_eq!(server.trail(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn with_nobody_listening_the_login_still_has_to_be_sent_by_hand() {
    let server = Server::start();
    let bench = Bench::new().await;
    let orders = shop(&bench, &server, "{{?Mã OTP}} {{?Kho=HN}}", "auto").await;
    let params = json!({ "targets": [orders], "config": {} });
    let entry = bench.call("run.start", params).await;
    let opened = loop {
        let opened = bench.call("run.open", json!({ "run": entry["id"] })).await;
        if opened["entry"]["state"] != "running" {
            break opened;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    };
    let view = item(&bench, &opened, 0).await;
    let message = view["report"]["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("open it and send it once yourself"),
        "{message}"
    );
    // A question with a default is not what is missing.
    assert!(
        message.contains("Mã OTP") && !message.contains("Kho"),
        "{message}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_a_send_takes_the_question_of_its_login_away() {
    let server = Server::start();
    let bench = Bench::new().await;
    shop(&bench, &server, "{{?Mã OTP}}", "auto").await;
    let mut look = request("Nháp", server.url("/xem"));
    look["headers"] =
        json!([{ "name": "X", "value": "{{$response('Đăng nhập', '$.token', 'auto')}}" }]);
    look.as_object_mut().unwrap().remove("kind");
    let mut events = bench.app.events();
    let params = json!({ "send": "gui", "request": { "doc": look } });
    let sending = bench
        .app
        .call(Some(&bench.workspace), "request.send", params);
    let cancel = async {
        let ask = asked(&mut events).await;
        assert_eq!(ask["run"], Value::Null);
        bench.call("request.cancel", json!({ "send": "gui" })).await;
        let closed = |event: &AppEvent| matches!(event, AppEvent::AskClosed { .. });
        heard(&mut events, closed).await;
    };
    let (report, ()) = tokio::join!(sending, cancel);
    assert_eq!(report.unwrap()["state"], "cancelled");
    assert_eq!(bench.call("asks.list", json!({})).await, json!([]));
}

/// The engine itself sends a login request in the same collection, so its question must be asked up
/// front.
#[tokio::test(flavor = "multi_thread")]
async fn a_login_request_of_the_same_collection_has_its_question_asked_up_front() {
    let server = Server::start();
    server.reply("/vao", Reply::json(&json!({ "token": TOKEN })));
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Kho" });
    let shop = bench.add(None, shop).await;
    let mut login = request("Đăng nhập", server.url("/vao"));
    login["headers"] = json!([{ "name": "X", "value": "{{?Mã OTP}}" }]);
    let login = bench.add(Some(&shop), login).await;
    let mut look = request("Xem", server.url("/xem"));
    look["auth"] = json!({ "type": "loginRequest", "request": login, "path": "$.token" });
    let id = bench.add(Some(&shop), look.clone()).await;
    look.as_object_mut().unwrap().remove("kind");
    let compose = json!({ "doc": look, "item": id });
    let asked = bench.call("request.questions", compose.clone()).await;
    assert_eq!(asked[0]["name"], "Mã OTP", "{asked}");

    let params = json!({ "targets": [id], "config": {} });
    let asked = bench.call("run.questions", params).await;
    assert_eq!(asked[0]["name"], "Mã OTP", "{asked}");

    // With a usable token there is no login, so no more asking.
    let mut answered = compose.clone();
    answered["answers"] = json!({ "Mã OTP": "1" });
    bench.send(answered).await;
    let asked = bench.call("request.questions", compose).await;
    assert_eq!(asked, json!([]));
}

/// "Xem" needs the response of "Giữa", which must sign in first. All three are in one collection.
#[tokio::test]
async fn a_login_two_steps_away_has_its_question_asked_up_front() {
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Kho" });
    let shop = bench.add(None, shop).await;
    let mut login = request("Đăng nhập", "http://a.vn/vao");
    login["headers"] = json!([{ "name": "X", "value": "{{?Mã OTP}}" }]);
    let login = bench.add(Some(&shop), login).await;
    let mut middle = request("Giữa", "http://a.vn/giua");
    middle["auth"] = json!({ "type": "loginRequest", "request": login, "path": "$.token" });
    bench.add(Some(&shop), middle).await;
    let mut look = request("Xem", "http://a.vn/xem");
    look["headers"] = json!([{ "name": "X", "value": "{{$response('Giữa', '$.ma', 'auto')}}" }]);
    let look = bench.add(Some(&shop), look).await;
    let params = json!({ "targets": [look], "config": {} });
    let asked = bench.call("run.questions", params).await;
    assert_eq!(asked[0]["name"], "Mã OTP", "{asked}");
}

/// A masked answer to the login request that the server echoes in the response of the waiting
/// request.
#[tokio::test(flavor = "multi_thread")]
async fn a_masked_answer_the_server_repeats_elsewhere_is_still_hidden() {
    let server = Server::start();
    let bench = Bench::new().await;
    shop(&bench, &server, "{{?*Mã OTP}}", "auto").await;
    server.reply("/xem", Reply::text("mã của bạn là kin-nhu-bung"));
    let mut look = request("Nháp", server.url("/xem"));
    look["headers"] =
        json!([{ "name": "X", "value": "{{$response('Đăng nhập', '$.token', 'always')}}" }]);
    look["scripts"] = json!({ "afterResponse": "console.log(pm.response.text())" });
    look.as_object_mut().unwrap().remove("kind");
    let mut events = bench.app.events();
    let params = json!({ "send": "gui", "request": { "doc": look } });
    let sending = bench
        .app
        .call(Some(&bench.workspace), "request.send", params);
    let answer = async {
        let ask = asked(&mut events).await;
        let filled = json!({ "filled": { "Mã OTP": "kin-nhu-bung" } });
        let answer = json!({ "id": ask["id"], "answer": filled });
        bench.call("asks.answer", answer).await;
    };
    let (report, ()) = tokio::join!(sending, answer);
    assert_eq!(report.unwrap()["state"], "answered");
    assert_not_on_disk(bench.dir(), "kin-nhu-bung");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_masked_answer_the_server_repeats_in_a_run_is_still_hidden() {
    let server = Server::start();
    let bench = Bench::new().await;
    let orders = shop(&bench, &server, "{{?*Mã OTP}}", "auto").await;
    server.reply("/xem", Reply::text("mã của bạn là kin-nhu-bung"));
    let reply = json!({ "filled": { "Mã OTP": "kin-nhu-bung" } });
    let (opened, _) = run_and_reply(&bench, &orders, reply).await;
    let seen = everything(&bench, &opened).await;
    assert!(seen.contains("mã của bạn là"), "{seen}");
    assert_nowhere(seen.as_bytes(), "kin-nhu-bung", "kết quả");
    assert_not_on_disk(bench.dir(), "kin-nhu-bung");
}

#[tokio::test(flavor = "multi_thread")]
async fn answering_a_question_does_not_use_up_the_time_of_the_script_that_waits() {
    let server = Server::start();
    let bench = Bench::new().await;
    let orders = shop(&bench, &server, "{{?*Mã OTP}}", "always").await;
    let children = bench.node(&orders).await["children"].clone();
    let view = children[0].as_str().unwrap();
    let limit = json!({ "change": { "scriptTimeoutMs": 1500 } });
    bench.call("settings.change", limit).await;
    let mut outer = request("Gọi", server.url("/goi"));
    let script = format!(
        "const reply = await pm.execution.runRequest('{view}');\n\
         pm.variables.set('seen', String(reply.code));"
    );
    outer["scripts"] = json!({ "beforeRequest": script, "afterResponse": "" });
    outer["headers"] = json!([{ "name": "X", "value": "xong-{{seen}}" }]);
    let outer = bench.add(Some(&orders), outer).await;

    let mut events = bench.app.events();
    let doc = bench.call("item.read", json!({ "id": outer })).await["doc"].clone();
    let params = json!({ "send": "gui", "request": { "doc": doc, "item": outer } });
    let answering = async {
        let ask = asked(&mut events).await;
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        let reply = json!({ "filled": { "Mã OTP": "123456" } });
        let answer = json!({ "id": ask["id"], "answer": reply });
        bench.call("asks.answer", answer).await;
    };
    let (report, ()) = tokio::join!(bench.call("request.send", params), answering);
    assert_eq!(report["state"], "answered", "{report}");
    assert_eq!(report["scriptErrors"], json!([]), "{report}");
    assert_eq!(sent(&server).last().unwrap(), "xong-200");
}
