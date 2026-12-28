//! Một lần chạy cần tới thứ nằm ngoài collection: mục trong két, câu trả lời của người dùng, response của
//! request khác.

use s1post_service::{AppEvent, Events};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{
    Bench, heard,
    leaks::{assert_not_on_disk, assert_nowhere},
    request,
    runs::{ended, everything, item, rows, run},
};

const VALUE: &str = "gia-tri+rat/kin 9f3a";
const PASSWORD: &str = "mật khẩu dài";

async fn shop(bench: &Bench, name: &str) -> String {
    let doc = json!({ "kind": "collection", "name": name });
    bench.add(None, doc).await
}

async fn store(bench: &Bench, domains: Value) {
    let item = json!({ "name": "khóa", "value": VALUE, "domains": domains });
    bench.call("vault.add", item).await;
}

async fn lock(bench: &Bench) {
    let password = json!({ "password": PASSWORD });
    bench.call("vault.setPassword", password).await;
    bench.call("vault.lock", json!({})).await;
}

/// Request gửi `value` trong header `X`.
fn with_header(name: &str, url: String, value: &str) -> Value {
    let mut doc = request(name, url);
    doc["headers"] = json!([{ "name": "X", "value": value }]);
    doc
}

fn sent(server: &Server) -> Vec<String> {
    let all = server.requests();
    let own = all.iter().filter_map(|one| one.header("X"));
    own.map(str::to_owned).collect()
}

/// Bắt đầu chạy, trả lời câu hỏi đầu tiên về két, rồi đếm xem còn bị hỏi thêm mấy lần.
async fn run_and_reply(bench: &Bench, params: Value, reply: Value) -> (Value, usize) {
    let mut events = bench.app.events();
    let entry = bench.call("run.start", params).await;
    let id = asked(&mut events).await;
    let waiting = bench.call("asks.list", json!({})).await;
    assert_eq!(
        waiting[0]["run"], entry["id"],
        "the question says which run is waiting"
    );
    match reply.as_str() {
        Some(answer) => {
            let answer = json!({ "id": id, "answer": answer });
            bench.call("asks.answer", answer).await;
        }
        None => {
            bench.call("vault.unlock", reply).await;
        }
    }
    let mut more = 0;
    loop {
        let next =
            |event: &AppEvent| matches!(event, AppEvent::Asked { .. } | AppEvent::RunEnded { .. });
        let AppEvent::Asked { ask } = heard(&mut events, next).await else {
            break;
        };
        more += 1;
        let answer = json!({ "id": ask.id, "answer": "deny" });
        bench.call("asks.answer", answer).await;
    }
    let opened = bench.call("run.open", json!({ "run": entry["id"] })).await;
    (opened, more)
}

/// ID của câu hỏi về két vừa hiện ra.
async fn asked(events: &mut Events) -> u64 {
    let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
    let AppEvent::Asked { ask } = heard(events, asked).await else {
        unreachable!()
    };
    ask.id
}

fn unlock() -> Value {
    json!({ "words": PASSWORD, "recovery": false })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vault_value_reaches_the_server_and_no_result() {
    let server = Server::start();
    // Mục này chỉ nằm ở chỗ không có dấu hiệu nào của bí mật, nên chỉ két mới biết là phải che.
    let quiet = "khach-hang-so-77";
    let echo = Reply::text(format!("nhận {VALUE} của {quiet}")).header("X-Lai", quiet);
    server.reply("/lap-lai", echo);
    let bench = Bench::new().await;
    store(&bench, json!([])).await;
    let item = json!({ "name": "mã khách", "value": quiet });
    bench.call("vault.add", item).await;
    let shop = shop(&bench, "Kho").await;
    let script = "console.log(pm.request.headers.get('X'), pm.response.text());
        pm.visualizer.set('<b>{{x}}</b>', { x: pm.response.text() });
        pm.test(pm.response.text(), () => { throw new Error(pm.response.text()) });";
    let doc = json!({
        "kind": "request", "name": "Xem", "method": "POST",
        "url": server.url("/lap-lai?khoa={{vault:khóa}}&khach={{vault:mã khách}}"),
        "headers": [{ "name": "X", "value": "{{vault:mã khách}}" }],
        "auth": { "type": "basic", "username": "an", "password": "{{vault:khóa}}" },
        "body": { "type": "text", "text": "gửi {{vault:khóa}}" },
        "scripts": { "afterResponse": script },
    });
    bench.add(Some(&shop), doc).await;
    let config = json!({ "iterations": 3, "threads": 2 });
    let opened = run(&bench, json!({ "targets": [shop], "config": config })).await;
    assert_eq!(sent(&server), [quiet; 3]);
    let seen = everything(&bench, &opened).await;
    assert!(seen.contains("nhận **** của ****"), "{seen}");
    for value in [VALUE, quiet] {
        assert_nowhere(seen.as_bytes(), value, "kết quả");
        assert_not_on_disk(bench.dir(), value);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_names_the_host_the_vault_refused() {
    let server = Server::start();
    let bench = Bench::new().await;
    store(&bench, json!(["api.vi-du.vn"])).await;
    let shop = shop(&bench, "Kho").await;
    let direct = with_header("Thẳng", server.url("/"), "{{vault:khóa}}");
    bench.add(Some(&shop), direct).await;
    let mut login = request("Qua token", server.url("/"));
    login["auth"] = json!({
        "type": "oauth2", "grant_type": "client_credentials", "client_authentication": "body",
        "accessTokenUrl": server.url("/token"), "clientId": "app", "clientSecret": "{{vault:khóa}}",
    });
    bench.add(Some(&shop), login).await;
    let opened = run(&bench, json!({ "targets": [shop], "config": {} })).await;
    assert_eq!(server.trail(), "");
    assert_eq!(opened["entry"]["counts"]["errors"], 2);
    for seq in 0..2 {
        let view = item(&bench, &opened, seq).await;
        let error = &view["report"]["error"];
        assert_eq!(error["kind"], "vaultHost", "{error}");
        let barred = json!({ "name": "khóa", "host": server.host(), "redirected": false });
        assert_eq!(error["barred"], barred);
        assert_eq!(view["report"]["barred"], json!([barred]));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_vault_is_asked_about_once_in_a_run() {
    let server = Server::start();
    let bench = Bench::new().await;
    store(&bench, json!([])).await;
    lock(&bench).await;
    let mut shops = vec![];
    for name in ["A", "B"] {
        let shop = shop(&bench, name).await;
        let doc = with_header("Xem", server.url("/"), "{{vault:khóa}}");
        bench.add(Some(&shop), doc).await;
        shops.push(shop);
    }
    let config = json!({ "iterations": 4, "threads": 2 });
    let params = json!({ "targets": shops, "config": config });
    let (opened, more) = run_and_reply(&bench, params.clone(), json!("deny")).await;
    assert_eq!(more, 0, "once refused it does not ask again");
    assert_eq!(opened["entry"]["counts"]["errors"], 8);
    let view = item(&bench, &opened, 7).await;
    assert_eq!(view["report"]["error"]["kind"], "vaultLocked");
    assert_eq!(server.trail(), "");

    let (opened, more) = run_and_reply(&bench, params, unlock()).await;
    assert_eq!(more, 0);
    assert_eq!(opened["entry"]["counts"]["passed"], 8);
    assert_eq!(sent(&server), [VALUE; 8]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_says_when_its_script_found_the_vault_locked() {
    let server = Server::start();
    let bench = Bench::new().await;
    store(&bench, json!([])).await;
    let shop = shop(&bench, "Kho").await;
    let mut doc = request("Xem", server.url("/"));
    doc["scripts"] = json!({ "afterResponse": "await pm.vault.get('khóa')" });
    bench.add(Some(&shop), doc).await;
    let params = json!({ "targets": [shop], "config": {} });
    let (opened, _) = run_and_reply(&bench, params.clone(), json!("always")).await;
    let view = item(&bench, &opened, 0).await;
    assert_eq!(view["report"]["lockedScript"], false);
    lock(&bench).await;
    let (opened, _) = run_and_reply(&bench, params, json!("deny")).await;
    let view = item(&bench, &opened, 0).await;
    assert_eq!(view["report"]["state"], "answered");
    assert_eq!(view["report"]["lockedScript"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_sent_along_does_not_ask_about_the_vault_again() {
    let server = Server::start();
    let bench = Bench::new().await;
    store(&bench, json!([])).await;
    lock(&bench).await;
    let accounts = shop(&bench, "Tài khoản").await;
    let login = with_header("Đăng nhập", server.url("/vao"), "{{vault:khóa}}");
    bench.add(Some(&accounts), login).await;
    let orders = shop(&bench, "Đơn hàng").await;
    let token = "{{$response('Đăng nhập', '$.token', 'auto')}}";
    let look = with_header("Xem", server.url("/xem"), token);
    bench.add(Some(&orders), look).await;
    let params = json!({ "targets": [orders], "config": { "iterations": 3 } });
    let (opened, more) = run_and_reply(&bench, params, json!("deny")).await;
    assert_eq!(more, 0, "still the same run");
    assert_eq!(opened["entry"]["counts"]["errors"], 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_is_allowed_once_for_all_rounds_of_its_collection() {
    let server = Server::start();
    let bench = Bench::new().await;
    store(&bench, json!([])).await;
    let mut shops = vec![];
    for name in ["A", "B"] {
        let shop = shop(&bench, name).await;
        let mut doc = request("Xem", server.url("/"));
        let read = "const khoa = await pm.vault.get('khóa'); pm.test('có', () => pm.expect(khoa).to.be.a('string'))";
        doc["scripts"] = json!({ "afterResponse": read });
        bench.add(Some(&shop), doc).await;
        shops.push(shop);
    }
    let config = json!({ "iterations": 3 });
    let params = json!({ "targets": shops, "config": config });
    let (opened, more) = run_and_reply(&bench, params, json!("once")).await;
    // Collection thứ hai có cùng đoạn script nhưng là nơi khác, nên phải được cho phép riêng.
    assert_eq!(more, 1);
    let counts = &opened["entry"]["counts"];
    assert_eq!(
        (&counts["passed"], &counts["failed"]),
        (&json!(3), &json!(3))
    );
    let last = &rows(&bench, &opened).await[5];
    assert_eq!(last["outcome"], "failed");
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_are_asked_once_before_a_run_and_answered_for_every_round() {
    let server = Server::start();
    let bench = Bench::new().await;
    let first = json!({ "kind": "collection", "name": "A",
        "variables": [{ "name": "ma", "value": "{{?Mã A}}" }] });
    let first = bench.add(None, first).await;
    let url = server.url("/");
    let one = with_header("Một", url.clone(), "{{?Mã OTP}} {{ma}} {{?*Mật khẩu}}");
    bench.add(Some(&first), one).await;
    let skipped = with_header("Bỏ", url.clone(), "{{?Không hỏi}}");
    let skipped = bench.add(Some(&first), skipped).await;
    let second = shop(&bench, "B").await;
    let two = with_header("Hai", url.clone(), "{{?Mã OTP}} {{khach}} {{?Kho|HN|SG}}");
    let two = bench.add(Some(&second), two).await;
    let three = with_header("Ba", url.clone(), "{{?Câu của ba}}");
    bench.add(Some(&second), three).await;
    let env = json!({ "kind": "environment", "name": "Thử",
        "variables": [{ "name": "khach", "value": "{{?Khách}}" }] });
    let env = bench.add(None, env).await;

    let config = json!({ "skip": [skipped], "environment": env, "iterations": 2 });
    let mut params = json!({ "targets": [first, second], "config": config });
    let names = async |params: &Value| {
        let asked = bench.call("run.questions", params.clone()).await;
        let asked = asked.as_array().unwrap().clone();
        let names = asked
            .iter()
            .map(|one| one["name"].as_str().unwrap().to_owned());
        names.collect::<Vec<_>>()
    };
    let all = ["Mã OTP", "Mật khẩu", "Mã A", "Kho", "Khách", "Câu của ba"];
    assert_eq!(names(&params).await, all);
    let mut some = params.clone();
    some["only"] = json!([{ "item": two, "iteration": 1 }]);
    assert_eq!(names(&some).await, ["Mã OTP", "Kho", "Khách"]);

    params["answers"] = json!({
        "Mã OTP": "918273", "Mã A": "a-1", "Mật khẩu": "kin-nhu-bung", "Khách": "an", "Kho": "SG",
        "Câu của ba": "3",
    });
    let opened = run(&bench, params).await;
    assert_eq!(opened["entry"]["counts"]["passed"], 6);
    let (one, two) = ("918273 a-1 kin-nhu-bung", "918273 an SG");
    assert_eq!(sent(&server), [one, one, two, "3", two, "3"]);
    let seen = everything(&bench, &opened).await;
    assert_nowhere(seen.as_bytes(), "kin-nhu-bung", "kết quả");
    assert_not_on_disk(bench.dir(), "kin-nhu-bung");
}

/// Chạy cả bộ bỏ qua mục gRPC, nên hỏi câu của nó là hỏi thừa. Mở riêng nó ra gọi thì phải hỏi.
#[tokio::test(flavor = "multi_thread")]
async fn a_grpc_item_is_only_asked_about_when_it_is_called() {
    let bench = Bench::new().await;
    let shop = shop(&bench, "A").await;
    let one = with_header("Một", "http://localhost:1".into(), "{{?Mã}}");
    bench.add(Some(&shop), one).await;
    let doc = json!({
        "kind": "grpc", "name": "Đơn", "url": "localhost:1",
        "metadata": [{ "name": "x-ma", "value": "{{?Mã đơn}}" }],
        "messages": [{ "name": "", "text": "{ \"kho\": \"{{?Kho|HN|SG}}\" }" }],
    });
    bench.add(Some(&shop), doc.clone()).await;
    let params = json!({ "targets": [shop], "config": {} });
    let asked = bench.call("run.questions", params).await;
    assert_eq!(asked.as_array().unwrap().len(), 1, "{asked}");
    assert_eq!(asked[0]["name"], "Mã");

    let params = json!({ "doc": doc, "parent": shop });
    let asked = bench.call("request.questions", params).await;
    let asked = asked.as_array().unwrap().iter();
    let mut names: Vec<&str> = asked.map(|one| one["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, ["Kho", "Mã đơn"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn rounds_share_one_login_from_another_collection() {
    let server = Server::start();
    let token = "bi-mat-rat-dai-9";
    server.reply("/vao", Reply::json(&json!({ "token": token })));
    let bench = Bench::new().await;
    let accounts = shop(&bench, "Tài khoản").await;
    let login = request("Đăng nhập", server.url("/vao"));
    bench.add(Some(&accounts), login).await;
    let orders = shop(&bench, "Đơn hàng").await;
    let header = "Bearer {{$response('Đăng nhập', '$.token', 'auto')}}";
    let look = with_header("Xem", server.url("/xem"), header);
    bench.add(Some(&orders), look).await;
    let config = json!({ "iterations": 3, "threads": 3 });
    let opened = run(&bench, json!({ "targets": [orders], "config": config })).await;
    assert_eq!(opened["entry"]["counts"]["passed"], 3);
    assert_eq!(server.trail(), "/vao /xem /xem /xem");
    let expected = format!("Bearer {token}");
    assert_eq!(sent(&server), [&*expected; 3]);
    let seen = everything(&bench, &opened).await;
    assert_nowhere(seen.as_bytes(), token, "kết quả");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_sent_along_leaves_no_more_behind_than_the_run_itself() {
    let server = Server::start();
    let login = Reply::json(&json!({ "token": "bi-mat-rat-dai-9" }));
    server.reply("/vao", login.header("Set-Cookie", "phien=1"));
    let bench = Bench::new().await;
    let accounts = shop(&bench, "Tài khoản").await;
    let mut login = request("Đăng nhập", server.url("/vao"));
    login["scripts"] = json!({ "afterResponse": "pm.globals.set('ma', 'A1')" });
    bench.add(Some(&accounts), login).await;
    let orders = shop(&bench, "Đơn hàng").await;
    let token = "{{$response('Đăng nhập', '$.token', 'always')}}";
    let look = with_header("Xem", server.url("/xem"), token);
    bench.add(Some(&orders), look).await;

    let left = async || {
        let globals = json!({ "scope": "globals" });
        let globals = bench.call("variables.local", globals).await;
        let cookies = bench.call("cookies.list", json!({})).await;
        let has = |list: &Value, text: &str| list.to_string().contains(text);
        (has(&globals, "A1"), has(&cookies, "phien"))
    };
    let config = json!({ "cookies": "own", "keepVariables": false });
    run(&bench, json!({ "targets": [orders], "config": config })).await;
    let all = server.requests();
    assert_eq!(
        all[1].header("Cookie"),
        Some("phien=1"),
        "still the same session"
    );
    assert_eq!(left().await, (false, false));

    let config = json!({ "cookies": "shared", "keepVariables": true });
    run(&bench, json!({ "targets": [orders], "config": config })).await;
    assert_eq!(left().await, (true, true));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_two_steps_away_leaves_no_more_behind_than_the_run() {
    let server = Server::start();
    server.reply("/sau", Reply::json(&json!({ "token": "bi-mat-rat-dai-9" })));
    server.reply("/vao", Reply::json(&json!({ "token": "bi-mat-rat-dai-9" })));
    let bench = Bench::new().await;
    let accounts = shop(&bench, "Tài khoản").await;
    let mut first = request("Lấy mã", server.url("/sau"));
    first["scripts"] = json!({ "afterResponse": "pm.globals.set('ma', 'A1')" });
    bench.add(Some(&accounts), first).await;
    let others = shop(&bench, "Kho").await;
    let mut login = request("Đăng nhập", server.url("/vao"));
    login["headers"] =
        json!([{ "name": "X", "value": "{{$response('Lấy mã', '$.token', 'always')}}" }]);
    bench.add(Some(&others), login).await;
    let orders = shop(&bench, "Đơn hàng").await;
    let mut look = request("Xem", server.url("/xem"));
    look["headers"] =
        json!([{ "name": "X", "value": "{{$response('Đăng nhập', '$.token', 'always')}}" }]);
    bench.add(Some(&orders), look).await;
    let config = json!({ "targets": [orders], "config": { "keepVariables": false } });
    run(&bench, config).await;
    assert_eq!(server.trail(), "/sau /vao /xem");
    let globals = json!({ "scope": "globals" });
    let globals = bench.call("variables.local", globals).await.to_string();
    assert!(!globals.contains("A1"), "{globals}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_made_by_a_run_is_the_one_used_next() {
    let server = Server::start();
    for token in ["token-cu-1", "token-moi-2"] {
        server.reply("/vao", Reply::json(&json!({ "token": token })));
    }
    let bench = Bench::new().await;
    let shop = shop(&bench, "Kho").await;
    let doc = request("Đăng nhập", server.url("/vao"));
    let login = bench.add(Some(&shop), doc.clone()).await;
    bench.send(json!({ "doc": doc, "item": login })).await;
    // Nhiều server hủy token cũ khi đăng nhập lại, nên dùng token cũ là gửi hỏng.
    run(&bench, json!({ "targets": [shop], "config": {} })).await;
    let token = "{{$response('Đăng nhập', '$.token')}}";
    let mut doc = with_header("Xem", server.url("/xem"), token);
    doc.as_object_mut().unwrap().remove("kind");
    bench.send(json!({ "doc": doc, "parent": shop })).await;
    assert_eq!(sent(&server), ["token-moi-2"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_can_be_stopped_while_the_vault_waits_for_its_password() {
    let bench = Bench::new().await;
    store(&bench, json!([])).await;
    lock(&bench).await;
    let shop = shop(&bench, "Kho").await;
    let doc = with_header("Xem", "http://127.0.0.1:9/".into(), "{{vault:khóa}}");
    bench.add(Some(&shop), doc).await;
    let mut events = bench.app.events();
    let params = json!({ "targets": [shop], "config": {} });
    let entry = bench.call("run.start", params).await;
    asked(&mut events).await;
    bench.call("run.stop", json!({ "run": entry["id"] })).await;
    ended(&mut events, &entry["id"]).await;
    assert_eq!(bench.call("asks.list", json!({})).await, json!([]));
}

#[tokio::test]
async fn a_run_says_how_much_it_will_send_before_sending() {
    let bench = Bench::new().await;
    let shop = shop(&bench, "Kho").await;
    let one = bench.add(Some(&shop), request("Một", "http://a.vn")).await;
    bench.add(Some(&shop), request("Hai", "http://b.vn")).await;
    let mut params = json!({ "targets": [shop], "config": { "iterations": 3 } });
    let size = bench.call("run.size", params.clone()).await;
    assert_eq!(size, json!({ "requests": 6, "iterations": 3 }));
    params["only"] = json!([{ "item": one, "iteration": 2 }, { "item": one, "iteration": 9 }]);
    let size = bench.call("run.size", params).await;
    assert_eq!(size, json!({ "requests": 1, "iterations": 1 }));
}
