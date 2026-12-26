mod support;

use std::{fs, time::Duration};

use s1post_service::AppEvent;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use support::{Bench, heard, request, secure};

fn tested(name: &str, url: String, script: &str) -> Value {
    json!({
        "kind": "request", "name": name, "method": "GET", "url": url,
        "scripts": { "afterResponse": script },
    })
}

/// Chạy tới khi xong và trả về kết quả mở ra xem được.
async fn run(bench: &Bench, params: Value) -> Value {
    let mut events = bench.app.events();
    let entry = bench.call("run.start", params).await;
    let id = entry["id"].as_i64().unwrap();
    heard(&mut events, |event| match event {
        AppEvent::RunEnded { entry } => entry.id == id,
        _ => false,
    })
    .await;
    bench.call("run.open", json!({ "run": id })).await
}

async fn rows(bench: &Bench, opened: &Value) -> Vec<Value> {
    let params = json!({ "run": opened["entry"]["id"], "from": 0, "limit": 1000 });
    let rows = bench.call("run.rows", params).await;
    rows.as_array().unwrap().clone()
}

async fn item(bench: &Bench, opened: &Value, seq: u32) -> Value {
    let params = json!({ "run": opened["entry"]["id"], "seq": seq });
    bench.call("run.item", params).await
}

fn outcomes(rows: &[Value]) -> Vec<(u64, u64, &str)> {
    let one = |row: &Value| {
        let number = |key: &str| row[key].as_u64().unwrap();
        (number("iteration"), number("item"))
    };
    rows.iter()
        .map(|row| {
            let (iteration, item) = one(row);
            (iteration, item, row["outcome"].as_str().unwrap())
        })
        .collect()
}

const CHECK: &str =
    "pm.test('mã khách', () => pm.expect(pm.iterationData.get('khach')).to.not.eql('bà Tám'))";

#[tokio::test]
async fn each_row_of_the_file_is_one_round() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng 🛒" }))
        .await;
    let folder = bench
        .add(Some(&shop), json!({ "kind": "folder", "name": "Đơn" }))
        .await;
    bench
        .add(
            Some(&folder),
            tested("Xem", server.url("/don?k={{khach}}"), CHECK),
        )
        .await;
    bench
        .add(Some(&shop), request("Dọn", server.url("/don")))
        .await;
    fs::write(
        bench.root().join("khách.csv"),
        "khach,so\nan,1\nbà Tám,2\nchi,3\n",
    )
    .unwrap();

    let data = bench
        .call(
            "run.data",
            json!({ "path": bench.root().join("khách.csv") }),
        )
        .await;
    assert_eq!(data["path"], "khách.csv");
    assert_eq!(data["columns"], json!(["khach", "so"]));
    assert_eq!(data["rows"][1], json!(["bà Tám", 2]));
    assert_eq!(data["total"], 3);

    let opened = run(
        &bench,
        json!({ "targets": [shop], "config": { "data": "khách.csv" } }),
    )
    .await;
    let entry = &opened["entry"];
    assert_eq!(entry["name"], "Cửa hàng 🛒");
    assert_eq!(entry["state"], "completed");
    assert_eq!(entry["counts"]["planned"], 6);
    assert_eq!(entry["counts"]["passed"], 5);
    assert_eq!(entry["counts"]["failed"], 1);
    assert_eq!(entry["counts"]["testsFailed"], 1);
    assert_eq!(opened["setup"]["iterations"], 3);
    assert_eq!(opened["items"][0]["path"], json!(["Cửa hàng 🛒", "Đơn"]));
    let rows = rows(&bench, &opened).await;
    assert_eq!(
        outcomes(&rows),
        [
            (0, 0, "passed"),
            (0, 1, "passed"),
            (1, 0, "failed"),
            (1, 1, "passed"),
            (2, 0, "passed"),
            (2, 1, "passed"),
        ]
    );
    let problem = rows[2]["problem"].as_str().unwrap();
    assert!(
        problem.starts_with("mã khách: expected 'bà Tám'"),
        "{problem}"
    );
    assert_eq!(opened["summary"]["problems"][0]["first"], 2);

    let view = item(&bench, &opened, 2).await;
    assert_eq!(view["report"]["tests"][0]["state"], "failed");
    assert_eq!(
        view["report"]["tests"][0]["ownerId"],
        opened["items"][0]["id"]
    );
    assert_eq!(view["bodySaved"], true);
    let text = bench
        .call("response.text", json!({ "id": view["report"]["id"] }))
        .await;
    assert!(text["text"].is_string(), "{text}");
}

#[tokio::test]
async fn only_the_broken_places_run_again() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let one = bench
        .add(
            Some(&shop),
            tested("Một", server.url("/mot?v={{$iteration}}"), ""),
        )
        .await;
    bench
        .add(Some(&shop), request("Hai", server.url("/hai")))
        .await;
    let params = json!({
        "targets": [shop], "config": { "iterations": 3 },
        "only": [{ "item": one, "iteration": 2 }, { "item": "đã-xóa", "iteration": 1 }],
    });
    let opened = run(&bench, params).await;
    assert_eq!(opened["entry"]["counts"]["planned"], 1);
    assert_eq!(outcomes(&rows(&bench, &opened).await), [(2, 0, "passed")]);
    assert_eq!(server.requests().len(), 1);

    let params = json!({
        "targets": [shop], "config": {}, "only": [{ "item": "đã-xóa", "iteration": 0 }],
    });
    let error = bench.fails("run.start", params).await;
    assert!(error.message.contains("không còn nữa"), "{}", error.message);
}

#[tokio::test]
async fn tags_and_ticks_choose_what_runs() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let quick = json!({ "kind": "folder", "name": "Nhanh", "tags": ["khói"] });
    let quick = bench.add(Some(&shop), quick).await;
    let mut slow = request("Chậm", server.url("/cham"));
    slow["tags"] = json!(["chậm"]);
    bench.add(Some(&quick), slow).await;
    let first = bench
        .add(Some(&quick), request("Một", server.url("/mot")))
        .await;
    let second = bench
        .add(Some(&quick), request("Hai", server.url("/hai")))
        .await;
    bench
        .add(Some(&shop), request("Ngoài", server.url("/ngoai")))
        .await;

    let config = json!({ "tags": ["khói"], "skipTags": ["chậm"], "order": [second, first] });
    let opened = run(&bench, json!({ "targets": [shop], "config": config })).await;
    assert_eq!(opened["entry"]["state"], "completed");
    assert_eq!(server.trail(), "/hai /mot");

    let config = json!({ "tags": ["khói"], "skipTags": ["chậm"], "skip": [first, second] });
    let error = bench
        .fails("run.start", json!({ "targets": [shop], "config": config }))
        .await;
    assert_eq!(error.message, "không có request nào để chạy");
    assert_eq!(
        bench
            .call("run.list", json!({}))
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn stopping_keeps_what_was_done() {
    let server = Server::start();
    server.reply("/cham", Reply::text("lâu").delay(Duration::from_secs(30)));
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench
        .add(Some(&shop), request("Nhanh", server.url("/nhanh")))
        .await;
    bench
        .add(Some(&shop), request("Chậm", server.url("/cham")))
        .await;
    let mut events = bench.app.events();
    let entry = bench
        .call("run.start", json!({ "targets": [shop], "config": {} }))
        .await;
    let done = |event: &AppEvent| matches!(event, AppEvent::RunProgress { counts, .. } if counts.done == 1);
    heard(&mut events, done).await;
    assert_eq!(
        bench.call("run.stop", json!({ "run": entry["id"] })).await,
        true
    );
    heard(&mut events, |event| {
        matches!(event, AppEvent::RunEnded { .. })
    })
    .await;

    let opened = bench.call("run.open", json!({ "run": entry["id"] })).await;
    assert_eq!(opened["entry"]["state"], "stopped");
    assert_eq!(opened["entry"]["counts"]["done"], 1);
    assert_eq!(rows(&bench, &opened).await.len(), 1);
    assert_eq!(
        bench.call("run.stop", json!({ "run": entry["id"] })).await,
        false
    );
}

#[tokio::test]
async fn the_past_survives_a_restart_and_can_be_removed() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench
        .add(Some(&shop), request("Một", server.url("/mot")))
        .await;
    let opened = run(
        &bench,
        json!({ "targets": [shop], "config": { "iterations": 2 } }),
    )
    .await;
    let id = opened["entry"]["id"].clone();

    let bench = bench.restart().await;
    let again = bench.call("run.open", json!({ "run": id })).await;
    assert_eq!(again, opened);
    assert_eq!(rows(&bench, &again).await.len(), 2);

    bench.call("run.remove", json!({ "runs": [id] })).await;
    assert_eq!(bench.call("run.list", json!({})).await, json!([]));
    bench.fails("run.open", json!({ "run": id })).await;
    bench.call("run.restore", json!({ "runs": [id] })).await;
    assert_eq!(bench.call("run.list", json!({})).await[0]["id"], id);
}

#[tokio::test]
async fn an_unfinished_run_is_marked_and_still_readable() {
    let server = Server::start();
    server.reply("/cham", Reply::text("lâu").delay(Duration::from_secs(30)));
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench
        .add(Some(&shop), request("Nhanh", server.url("/nhanh")))
        .await;
    bench
        .add(Some(&shop), request("Chậm", server.url("/cham")))
        .await;
    let mut events = bench.app.events();
    let entry = bench
        .call("run.start", json!({ "targets": [shop], "config": {} }))
        .await;
    let done = |event: &AppEvent| matches!(event, AppEvent::RunProgress { counts, .. } if counts.done == 1);
    heard(&mut events, done).await;

    let bench = bench.restart().await;
    let opened = bench.call("run.open", json!({ "run": entry["id"] })).await;
    assert_eq!(opened["entry"]["state"], "interrupted");
    assert_eq!(
        opened["summary"]["times"]["min"],
        opened["summary"]["times"]["max"]
    );
    assert_eq!(rows(&bench, &opened).await.len(), 1);
}

#[tokio::test]
async fn nothing_kept_contains_a_secret() {
    let server = Server::start();
    let token = "bi-mat-rat-dai-9";
    server.reply(
        "/vao",
        Reply::json(&json!({ "token": token, "an": format!("x {token} y") })),
    );
    server.reply(
        "/xem",
        Reply::text(format!("chào {token}")).header("X-Lai", token),
    );
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let login = "pm.collectionVariables.set('token', pm.response.json().token)";
    bench
        .add(Some(&shop), tested("Vào", server.url("/vao"), login))
        .await;
    let look = json!({
        "kind": "request", "name": "Xem", "method": "POST", "url": server.url("/xem?token={{token}}"),
        "headers": [{ "name": "Authorization", "value": "Bearer {{token}}" }],
        "body": { "type": "text", "text": "gửi {{token}}" },
        "scripts": { "afterResponse": "console.log('có', pm.collectionVariables.get('token')); pm.test('t ' + pm.response.text(), () => pm.expect(pm.response.text()).to.eql('khác'))" },
    });
    bench.add(Some(&shop), look).await;
    let opened = run(&bench, json!({ "targets": [shop], "config": {} })).await;
    let mut seen = opened.to_string();
    for (seq, row) in rows(&bench, &opened).await.iter().enumerate() {
        let view = item(&bench, &opened, seq as u32).await;
        let text = bench
            .call("response.text", json!({ "id": view["report"]["id"] }))
            .await;
        seen += &format!("{row}{view}{text}");
    }
    assert!(seen.contains("****") && seen.contains("Vào"));
    assert!(!seen.contains(token), "{seen}");
}

#[tokio::test]
async fn scripts_keep_their_variables_only_when_asked() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let set = "pm.globals.set('đếm', (pm.globals.get('đếm') || 0) + 1); pm.test('đếm ' + pm.globals.get('đếm'), () => {})";
    bench
        .add(Some(&shop), tested("Đặt", server.url("/"), set))
        .await;
    for (keep, expected) in [(false, "đếm 1"), (true, "đếm 1"), (true, "đếm 2")] {
        let config = json!({ "keepVariables": keep });
        let opened = run(&bench, json!({ "targets": [shop], "config": config })).await;
        let view = item(&bench, &opened, 0).await;
        assert_eq!(view["report"]["tests"][0]["name"], expected);
    }
}

#[tokio::test]
async fn many_threads_give_every_round_its_own_result() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let odd = "pm.test('chẵn', () => pm.expect(pm.info.iteration % 2).to.eql(0)); console.log(pm.info.iteration)";
    bench
        .add(Some(&shop), tested("Một", server.url("/mot?v=1"), odd))
        .await;
    let config = json!({ "iterations": 20, "threads": 4 });
    let opened = run(&bench, json!({ "targets": [shop], "config": config })).await;
    let mut rounds: Vec<u64> = vec![];
    for row in rows(&bench, &opened).await {
        let iteration = row["iteration"].as_u64().unwrap();
        let expected = if iteration % 2 == 0 {
            "passed"
        } else {
            "failed"
        };
        assert_eq!(row["outcome"], expected, "{row}");
        let view = item(&bench, &opened, row["seq"].as_u64().unwrap() as u32).await;
        let printed = |line: &&Value| line["type"] == "log";
        let line = view["lines"]
            .as_array()
            .unwrap()
            .iter()
            .find(printed)
            .unwrap()
            .clone();
        assert_eq!(line["values"], json!([iteration]));
        rounds.push(iteration);
    }
    rounds.sort_unstable();
    assert_eq!(rounds, (0..20).collect::<Vec<_>>());
}

#[tokio::test]
async fn several_collections_run_one_after_another() {
    let server = Server::start();
    let bench = Bench::new().await;
    let mut shops = vec![];
    for name in ["A", "B", "C"] {
        let shop = bench
            .add(None, json!({ "kind": "collection", "name": name }))
            .await;
        bench
            .add(Some(&shop), request("Xem", server.url(&format!("/{name}"))))
            .await;
        shops.push(shop);
    }
    let params = json!({ "targets": shops, "config": { "iterations": 2 } });
    let opened = run(&bench, params).await;
    assert_eq!(opened["entry"]["name"], "A, B +1");
    assert_eq!(server.trail(), "/A /A /B /B /C /C");
    assert_eq!(opened["items"][2]["path"], json!(["C"]));
}

#[tokio::test]
async fn a_bad_data_file_is_refused_before_anything_is_sent() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench
        .add(Some(&shop), request("Một", server.url("/")))
        .await;
    for (name, text, reason) in [
        ("a.json", "[{\"a\": 1}, 2]", "phần tử thứ 2"),
        ("b.csv", "a,b\n1,\"2", "dòng 2"),
        ("c.csv", "a,b\n", "không có dòng dữ liệu nào"),
    ] {
        fs::write(bench.root().join(name), text).unwrap();
        let params = json!({ "targets": [shop], "config": { "data": name } });
        let error = bench.fails("run.start", params).await;
        assert!(error.message.contains(reason), "{}", error.message);
    }
    let error = bench
        .fails("run.data", json!({ "path": "không-có.csv" }))
        .await;
    assert!(
        error.message.contains("không thấy file không-có.csv"),
        "{}",
        error.message
    );
    assert!(server.requests().is_empty());

    fs::write(bench.root().join("lệch.csv"), "a,b\n1,2\n3,4,5\n6\n").unwrap();
    let data = bench.call("run.data", json!({ "path": "lệch.csv" })).await;
    assert_eq!(data["uneven"], json!({ "first": 3, "count": 2 }));
    assert_eq!(data["total"], 3);
}

#[tokio::test]
async fn a_run_is_compared_with_the_one_before() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let other = bench
        .add(None, json!({ "kind": "collection", "name": "Khác" }))
        .await;
    bench
        .add(Some(&other), request("X", server.url("/x")))
        .await;
    let ok = "pm.test('mã', () => pm.response.to.have.status(200))";
    bench
        .add(Some(&shop), tested("Một", server.url("/mot"), ok))
        .await;
    bench
        .add(Some(&shop), tested("Hai", server.url("/hai"), ok))
        .await;
    server.reply("/mot", Reply::new(200));
    server.reply("/hai", Reply::new(500));
    let params = json!({ "targets": [shop], "config": {} });
    let first = run(&bench, params.clone()).await;
    let id = first["entry"]["id"].clone();
    assert_eq!(
        bench.call("run.compare", json!({ "run": id })).await,
        Value::Null
    );

    run(&bench, json!({ "targets": [other], "config": {} })).await;
    server.reply("/mot", Reply::new(404));
    server.reply("/hai", Reply::new(200));
    let second = run(&bench, params).await;
    let found = bench
        .call("run.compare", json!({ "run": second["entry"]["id"] }))
        .await;
    assert_eq!(found["other"]["id"], id);
    assert_eq!(found["broken"], json!([0]));
    assert_eq!(found["fixed"], json!([1]));
}

/// Bắt đầu chạy rồi chờ tới khi xong `done` request.
async fn started(bench: &Bench, params: Value, done: u32) -> (Value, s1post_service::Events) {
    let mut events = bench.app.events();
    let entry = bench.call("run.start", params).await;
    heard(
        &mut events,
        |event| matches!(event, AppEvent::RunProgress { counts, .. } if counts.done == done),
    )
    .await;
    (entry["id"].clone(), events)
}

async fn ended(events: &mut s1post_service::Events) {
    let over = |event: &AppEvent| matches!(event, AppEvent::RunEnded { .. });
    heard(events, over).await;
}

/// Một collection có request đầu xong ngay, còn request sau thì không bao giờ xong.
async fn stuck(bench: &Bench, server: &Server, first: Value) -> String {
    server.reply("/cham", Reply::text("lâu").delay(Duration::from_secs(30)));
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench.add(Some(&shop), first).await;
    bench
        .add(Some(&shop), request("Chậm", server.url("/cham")))
        .await;
    shop
}

#[tokio::test]
async fn a_stopped_run_keeps_the_login_it_made() {
    let server = Server::start();
    server.reply("/vao", Reply::text("ok").header("Set-Cookie", "phien=1"));
    let bench = Bench::new().await;
    let login = tested("Vào", server.url("/vao"), "pm.globals.set('ma', 'A1')");
    let shop = stuck(&bench, &server, login).await;
    for keep in [false, true] {
        let config = json!({ "keepVariables": keep });
        let params = json!({ "targets": [shop], "config": config });
        let (run, mut events) = started(&bench, params, 1).await;
        bench.call("run.stop", json!({ "run": run })).await;
        ended(&mut events).await;
        let globals = bench
            .call("variables.local", json!({ "scope": "globals" }))
            .await;
        assert_eq!(globals.to_string().contains("A1"), keep, "{globals}");
    }
    let bench = bench.restart().await;
    let cookies = bench.call("cookies.list", json!({})).await;
    assert!(cookies.to_string().contains("phien"), "{cookies}");
}

#[tokio::test]
async fn cookies_are_not_lost_when_the_window_comes_back_during_a_run() {
    let server = Server::start();
    let bench = Bench::new().await;
    server.reply("/khac", Reply::text("ok").header("Set-Cookie", "sau=1"));
    let shop = stuck(&bench, &server, request("Vào", server.url("/vao"))).await;
    let params = json!({ "targets": [shop], "config": {} });
    let (run, mut events) = started(&bench, params, 1).await;

    bench.call("workspace.close", json!({})).await;
    let place = json!({ "path": bench.root() });
    bench.app.call(None, "workspace.open", place).await.unwrap();
    let doc = request("Khác", server.url("/khac"));
    bench.send(json!({ "doc": doc })).await;
    bench.call("run.stop", json!({ "run": run })).await;
    ended(&mut events).await;

    let bench = bench.restart().await;
    let cookies = bench.call("cookies.list", json!({})).await;
    assert!(cookies.to_string().contains("sau"), "{cookies}");
}

#[tokio::test]
async fn a_run_still_going_is_not_removed() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = stuck(&bench, &server, request("Nhanh", server.url("/nhanh"))).await;
    let params = json!({ "targets": [shop], "config": {} });
    let (run, mut events) = started(&bench, params, 1).await;
    let error = bench.fails("run.remove", json!({ "runs": [run] })).await;
    assert!(error.message.contains("dừng"), "{}", error.message);
    bench.call("run.stop", json!({ "run": run })).await;
    ended(&mut events).await;
    bench.call("run.remove", json!({ "runs": [run] })).await;
}

#[tokio::test]
async fn a_partial_run_is_not_what_the_next_one_is_compared_with() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let ok = "pm.test('mã', () => pm.response.to.have.status(200))";
    bench
        .add(Some(&shop), tested("Một", server.url("/mot"), ok))
        .await;
    let two = bench
        .add(Some(&shop), tested("Hai", server.url("/hai"), ok))
        .await;
    server.reply("/hai", Reply::new(500));
    let all = json!({ "targets": [shop], "config": {} });
    let first = run(&bench, all.clone()).await;
    let mut some = all.clone();
    some["only"] = json!([{ "item": two, "iteration": 0 }]);
    run(&bench, some).await;
    server.reply("/mot", Reply::new(500));
    let last = run(&bench, all).await;
    let found = bench
        .call("run.compare", json!({ "run": last["entry"]["id"] }))
        .await;
    assert_eq!(found["other"]["id"], first["entry"]["id"]);
    assert_eq!(found["broken"], json!([0]));
}

#[tokio::test]
async fn a_run_is_compared_within_its_environment_first() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench
        .add(Some(&shop), request("Một", server.url("/mot")))
        .await;
    let mut places = vec![];
    for name in ["Thử", "Thật"] {
        let doc = json!({ "kind": "environment", "name": name });
        places.push(bench.add(None, doc).await);
    }
    let on =
        |place: usize| json!({ "targets": [shop], "config": {}, "environment": places[place] });
    let mut runs = vec![];
    for place in [0, 1, 0] {
        runs.push(run(&bench, on(place)).await["entry"]["id"].clone());
    }
    let compared = async |run: &Value| {
        let found = bench.call("run.compare", json!({ "run": run })).await;
        found["other"]["id"].clone()
    };
    assert_eq!(compared(&runs[2]).await, runs[0]);
    // Chưa từng chạy ở môi trường này thì lần gần nhất vẫn còn hơn không có gì.
    assert_eq!(compared(&runs[1]).await, runs[0]);
}

#[tokio::test]
async fn tens_of_thousands_of_broken_places_start_again_at_once() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = stuck(&bench, &server, request("Nhanh", server.url("/nhanh"))).await;
    let slow = bench.node(&shop).await["children"][1].clone();
    let only: Vec<Value> = (0..50_000)
        .map(|iteration| json!({ "item": slow, "iteration": iteration }))
        .collect();
    let params = json!({ "targets": [shop], "config": { "iterations": 50_000 }, "only": only });
    let clock = std::time::Instant::now();
    let entry = bench.call("run.start", params).await;
    assert!(
        clock.elapsed() < Duration::from_secs(3),
        "{:?}",
        clock.elapsed()
    );
    assert_eq!(entry["counts"]["planned"], 50_000);
    let mut events = bench.app.events();
    bench.call("run.stop", json!({ "run": entry["id"] })).await;
    ended(&mut events).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn certificates_about_to_expire_are_named_once() {
    let (soon, later) = (secure::start(10), secure::start(400));
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Kho", "settings": { "verifyTls": false } });
    let shop = bench.add(None, shop).await;
    for (name, url) in [
        ("Sắp hết", &soon),
        ("Vẫn sắp hết", &soon),
        ("Còn lâu", &later),
    ] {
        bench.add(Some(&shop), request(name, url)).await;
    }
    let opened = run(&bench, json!({ "targets": [shop], "config": {} })).await;
    assert_eq!(opened["entry"]["counts"]["planned"], 3);
    assert_eq!(opened["entry"]["counts"]["errors"], 0);
    let certificates = opened["summary"]["certificates"].as_array().unwrap();
    assert_eq!(certificates.len(), 1, "{certificates:?}");
    assert_eq!(certificates[0]["host"], soon.trim_start_matches("https://"));
    assert_eq!(certificates[0]["subject"], "CN=Máy thử");
    assert_eq!(certificates[0]["expired"], false);
}
