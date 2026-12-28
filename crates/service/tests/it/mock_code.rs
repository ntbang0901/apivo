use std::{fs, time::Duration};

use s1post_service::AppEvent;
use serde_json::{Value, json};

use crate::{
    mock::{Shop, http, save, start},
    support::{Bench, heard, leaks::assert_not_on_disk},
};

/// A secret variable value `Shop` declares, so the app knows to mask it.
const SECRET: &str = "chuoi-rat-kin-cua-mock";

async fn make(bench: &Bench, params: Value) -> String {
    let made = bench.call("mock.make", params).await;
    made["mock"].as_str().unwrap().into()
}

fn from_collection(shop: &Shop, mode: &str) -> Value {
    json!({ "from": { "type": "collection", "id": shop.collection }, "code": mode })
}

async fn doc(bench: &Bench, mock: &str) -> Value {
    bench.call("item.read", json!({ "id": mock })).await["doc"].clone()
}

async fn until(port: u64, path: &str, wanted: &str) -> String {
    let mut last = String::new();
    for _ in 0..200 {
        last = http(port, "GET", path, &[], "").await.1;
        if last.contains(wanted) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the mock did not switch to {wanted}: {last}");
}

fn body(answer: &str) -> Value {
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    serde_json::from_str(body).unwrap_or_else(|_| body.into())
}

async fn orders(shop: &Shop) -> Value {
    let request = json!({ "kind": "request", "name": "Tạo đơn", "method": "POST",
        "url": "{{baseUrl}}/orders", "body": { "type": "json", "text": "{\"mon\":\"phở\"}" } });
    shop.bench.add(Some(&shop.collection), request).await;
    json!(null)
}

#[tokio::test(flavor = "multi_thread")]
async fn state_survives_a_restart_and_can_be_edited_and_cleared() {
    let shop = Shop::new().await;
    orders(&shop).await;
    let mock = make(&shop.bench, from_collection(&shop, "stateful")).await;
    let (port, run) = start(&shop.bench, &mock).await;
    let sent = format!(r#"{{"mon":"{SECRET}"}}"#);
    let (status, answer) = http(
        port,
        "POST",
        "/orders",
        &["Content-Type: application/json"],
        &sent,
    )
    .await;
    assert_eq!(status, 201, "{answer}");
    let id = body(&answer)["id"].clone();
    let state = shop
        .bench
        .call("mock.states", json!({ "mock": mock }))
        .await;
    assert_eq!(
        state["values"]["orders"].as_array().unwrap().len(),
        2,
        "{state}"
    );

    // Changing a key while the mock runs shows on the next call.
    let edited = json!([{ "id": 9, "mon": "bún" }]);
    let params = json!({ "mock": mock, "session": "", "key": "orders", "value": edited });
    shop.bench.call("mock.setState", params).await;
    assert_eq!(http(port, "GET", "/orders/9", &[], "").await.0, 200);
    assert_eq!(
        http(port, "GET", &format!("/orders/{id}"), &[], "").await.0,
        404
    );
    let again = format!(r#"{{"mon":"{SECRET}"}}"#);
    http(
        port,
        "POST",
        "/orders",
        &["Content-Type: application/json"],
        &again,
    )
    .await;

    shop.bench.call("mock.stop", json!({ "mock": mock })).await;
    assert_not_on_disk(shop.bench.dir(), SECRET);
    let bench = shop.bench.restart().await;
    let kept = bench.call("mock.states", json!({ "mock": mock })).await;
    assert_eq!(kept["values"]["orders"][0]["mon"], "bún", "{kept}");
    let past = bench
        .call("mock.states", json!({ "mock": mock, "run": run }))
        .await;
    assert_eq!(past["values"]["orders"][0]["mon"], "bún", "{past}");
    let (port, _) = start(&bench, &mock).await;
    assert_eq!(http(port, "GET", "/orders/9", &[], "").await.0, 200);

    bench.call("mock.clearState", json!({ "mock": mock })).await;
    assert_eq!(http(port, "GET", "/orders/9", &[], "").await.0, 404);
    let state = bench.call("mock.states", json!({ "mock": mock })).await;
    assert_eq!(
        state["values"]["orders"].as_array().unwrap().len(),
        1,
        "reseeded: {state}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn code_follows_its_collection_until_someone_edits_it() {
    let shop = Shop::new().await;
    let mock = make(&shop.bench, from_collection(&shop, "static")).await;
    let (port, _) = start(&shop.bench, &mock).await;
    until(port, "/orders/1", "Cửa hàng").await;
    let listed = shop
        .bench
        .call("mock.endpoints", json!({ "mock": mock }))
        .await;
    assert_eq!(listed["code"][0]["path"], "/orders/:id", "{listed}");
    assert_eq!(listed["code"][0]["file"], "default.js");

    save(&shop.bench, &shop.orders, |doc| {
        doc["examples"][0]["response"]["body"] = json!(r#"{"ban":2}"#);
    })
    .await;
    until(port, "/orders/1", r#""ban":2"#).await;
    let state = shop.bench.call("mock.sync", json!({ "mock": mock })).await;
    assert_eq!(state["state"], "current", "{state}");

    // While text is half typed, wait rather than write the file underneath.
    let draft = json!({ "id": mock, "draft": { "id": mock } });
    shop.bench.call("draft.save", draft).await;
    save(&shop.bench, &shop.orders, |doc| {
        doc["examples"][0]["response"]["body"] = json!(r#"{"ban":22}"#);
    })
    .await;
    let state = shop.bench.call("mock.sync", json!({ "mock": mock })).await;
    assert_eq!(state["state"], "edited", "{state}");
    let kept = doc(&shop.bench, &mock).await["scenarios"][0]["code"].clone();
    assert!(!kept.as_str().unwrap().contains("ban: 22"), "{kept}");
    shop.bench.call("draft.remove", json!({ "id": mock })).await;
    save(&shop.bench, &shop.orders, |doc| {
        doc["examples"][0]["response"]["body"] = json!(r#"{"ban":2}"#);
    })
    .await;

    save(&shop.bench, &mock, |doc| {
        let code = doc["scenarios"][0]["code"]
            .as_str()
            .unwrap()
            .replace(r#"ban: 2"#, "ban: 100");
        doc["scenarios"][0]["code"] = code.into();
    })
    .await;
    until(port, "/orders/1", r#""ban":100"#).await;
    let mine = doc(&shop.bench, &mock).await["scenarios"][0]["code"].clone();

    save(&shop.bench, &shop.orders, |doc| {
        doc["examples"][0]["response"]["body"] = json!(r#"{"ban":3}"#);
    })
    .await;
    let state = shop.bench.call("mock.sync", json!({ "mock": mock })).await;
    assert_eq!(state["state"], "edited", "{state}");
    let preview = shop
        .bench
        .call("mock.syncPreview", json!({ "mock": mock }))
        .await;
    assert!(
        preview[0]["generated"].as_str().unwrap().contains("ban: 3"),
        "{preview}"
    );
    assert!(
        preview[0]["current"].as_str().unwrap().contains("ban: 100"),
        "{preview}"
    );

    shop.bench
        .call(
            "mock.sync",
            json!({ "mock": mock, "how": { "type": "keep" } }),
        )
        .await;
    assert_eq!(doc(&shop.bench, &mock).await["scenarios"][0]["code"], mine);
    let state = shop.bench.call("mock.sync", json!({ "mock": mock })).await;
    assert_eq!(state["state"], "current", "{state}");

    let take =
        json!({ "type": "take", "main": preview[0]["generated"], "rest": preview[1]["generated"] });
    shop.bench
        .call("mock.sync", json!({ "mock": mock, "how": take }))
        .await;
    until(port, "/orders/1", r#""ban":3"#).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn broken_code_is_reported_while_the_old_one_keeps_answering() {
    let bench = Bench::new().await;
    let mock = make(&bench, json!({ "from": { "type": "blank" } })).await;
    let (port, _) = start(&bench, &mock).await;
    until(port, "/hello", "Xin chào").await;
    let home = bench.root().join("mocks/mock-javascript");
    let good = fs::read_to_string(home.join("default.js")).unwrap();
    // Edited with an external editor.
    fs::write(home.join("default.js"), format!("{good}\nconst x = (;\n")).unwrap();
    let mut problem = Value::Null;
    for _ in 0..400 {
        problem = bench.call("mock.state", json!({})).await[0]["problem"].clone();
        if !problem.is_null() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(problem["scenario"], "default", "{problem}");
    assert!(
        problem["at"].as_str().unwrap().starts_with("default.js:"),
        "{problem}"
    );
    until(port, "/hello", "Xin chào").await;
    fs::write(
        home.join("default.js"),
        good.replace("Xin chào", "Chào bạn"),
    )
    .unwrap();
    until(port, "/hello", "Chào bạn").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn specs_tables_the_cart_and_postman_folders_become_code_mocks() {
    let bench = Bench::new().await;
    let spec = "openapi: 3.0.0\ninfo: { title: Kho, version: '1' }\npaths:\n  /ping:\n    get:\n      responses:\n        '200': { description: '', content: { application/json: { example: { pong: true } } } }\n";
    fs::write(bench.root().join("api.yaml"), spec).unwrap();
    let from = json!({ "type": "spec", "source": { "type": "path", "path": bench.root().join("api.yaml") } });
    let mock = make(&bench, json!({ "from": from, "code": "static" })).await;
    let kept = doc(&bench, &mock).await;
    assert_eq!(
        (kept["name"].as_str(), kept["from"]["ref"].as_str()),
        (Some("Kho"), Some("api.yaml"))
    );
    let (port, _) = start(&bench, &mock).await;
    until(port, "/ping", r#""pong":true"#).await;
    // A source file changed while the mock was off is seen on the next run.
    bench.call("mock.stop", json!({ "mock": mock })).await;
    fs::write(bench.root().join("api.yaml"), spec.replace("true", "false")).unwrap();
    let (port, _) = start(&bench, &mock).await;
    until(port, "/ping", r#""pong":false"#).await;

    let data = bench.dir().join("khach.csv");
    fs::write(&data, "id,ten\n1,An\n").unwrap();
    let mock = make(
        &bench,
        json!({ "from": { "type": "rows", "paths": [data] } }),
    )
    .await;
    let (port, _) = start(&bench, &mock).await;
    until(port, "/khach/1", r#""ten":"An""#).await;

    let mock = make(&bench, json!({ "from": { "type": "cart" } })).await;
    let (port, _) = start(&bench, &mock).await;
    until(port, "/cart", r#""total":0"#).await;

    let postman = bench.dir().join("postman/mocks/cu");
    fs::create_dir_all(postman.join("data")).unwrap();
    fs::write(
        postman.join("config.yaml"),
        "name: Cũ\nport: 4700\nmockSrc: default.js\nextraKey: 1\n",
    )
    .unwrap();
    fs::write(
        postman.join("default.js"),
        "const all = require('./data/a.json');\nmodule.exports = () => ({ body: all });\n",
    )
    .unwrap();
    fs::write(postman.join("data/a.json"), r#"["từ Postman"]"#).unwrap();
    let from = json!({ "type": "postman", "path": bench.dir().join("postman/mocks") });
    let made = bench.call("mock.make", json!({ "from": from })).await;
    assert!(made["warnings"].to_string().contains("extraKey"), "{made}");
    let (port, _) = start(&bench, made["mock"].as_str().unwrap()).await;
    until(port, "/", "từ Postman").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_example_mock_turns_into_code_that_answers_the_same() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    shop.bench
        .call("mock.toCode", json!({ "mock": mock }))
        .await;
    let kept = doc(&shop.bench, &mock).await;
    assert_eq!(kept["answers"], "code");
    assert_eq!(kept["from"]["mode"], "static");
    let (port, _) = start(&shop.bench, &mock).await;
    let answer = until(port, "/orders/7", "Cửa hàng").await;
    assert!(!answer.contains(SECRET), "{answer}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_kept_in_state_is_masked_on_screen_and_stays_real_for_the_code() {
    let shop = Shop::new().await;
    orders(&shop).await;
    let mock = make(&shop.bench, from_collection(&shop, "stateful")).await;
    let (port, _) = start(&shop.bench, &mock).await;
    let sent = format!(r#"{{"mon":"{SECRET}"}}"#);
    http(
        port,
        "POST",
        "/orders",
        &["Content-Type: application/json"],
        &sent,
    )
    .await;
    let state = shop
        .bench
        .call("mock.states", json!({ "mock": mock }))
        .await;
    assert!(!state.to_string().contains(SECRET), "{state}");
    // Saving exactly what is shown must not write the mask over the real value.
    let params =
        json!({ "mock": mock, "session": "", "key": "orders", "value": state["values"]["orders"] });
    shop.bench.call("mock.setState", params).await;
    // Editing elsewhere with the mask left in place is refused, not silently replacing the secret
    // with the mask.
    let mut edited = state["values"]["orders"].clone();
    edited[0]["mon"] = json!("bún");
    let params = json!({ "mock": mock, "session": "", "key": "orders", "value": edited });
    let refused = shop.bench.fails("mock.setState", params).await;
    assert!(refused.message.contains("giá trị thật"), "{refused:?}");
    let id = state["values"]["orders"][1]["id"].clone();
    let kept = http(port, "GET", &format!("/orders/{id}"), &[], "").await.1;
    assert!(kept.contains(SECRET), "{kept} {state}");

    // A key containing a secret shows only the mask; editing or deleting that row must still hit
    // the right key.
    let set = |key: String, value: Value| json!({ "mock": mock, "session": "", "key": key, "value": value });
    let key = |name: &str| format!("khach-{name}");
    let only = json!({ "mock": mock, "session": "", "key": key("****") });
    shop.bench
        .call("mock.setState", set(key(SECRET), json!(1)))
        .await;
    shop.bench
        .call("mock.setState", set(key("****"), json!(2)))
        .await;
    let read = || async {
        shop.bench
            .call("mock.states", json!({ "mock": mock }))
            .await["values"]
            .clone()
    };
    assert_eq!(read().await[key("****")], 2);
    shop.bench.call("mock.setState", only).await;
    assert_eq!(read().await.get(key("****")), None);

    let home = shop.bench.root().join("mocks/don-hang");
    fs::create_dir_all(home.join("data")).unwrap();
    fs::write(home.join("data/mon.csv"), "ten\nphở\n").unwrap();
    let files = shop.bench.call("mock.files", json!({ "mock": mock })).await;
    assert_eq!(
        (files[0]["name"].as_str(), files[0]["text"].as_str()),
        (Some("data/mon.csv"), Some("ten\nphở\n")),
        "{files}"
    );
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_data_folder_that_links_elsewhere_is_not_shown() {
    let bench = Bench::new().await;
    let mock = make(&bench, json!({ "from": { "type": "blank" } })).await;
    let outside = bench.dir().join("rieng");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("thu.txt"), "chuyen-rieng-tu").unwrap();
    let home = bench.root().join("mocks/mock-javascript");
    std::os::unix::fs::symlink(&outside, home.join("data")).unwrap();
    let files = bench.call("mock.files", json!({ "mock": mock })).await;
    assert_eq!(files, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_scenario_takes_its_file_and_every_mention_with_it() {
    let shop = Shop::new().await;
    let bench = &shop.bench;
    let mock = make(bench, from_collection(&shop, "static")).await;
    save(bench, &mock, |doc| {
        let mut slow = doc["scenarios"][0].clone();
        slow["name"] = "slow".into();
        slow["default"] = false.into();
        slow["code"] = "require('http').createServer((req, res) => res.end('slow one'))\n  \
                        .listen(process.env.PORT);"
            .into();
        doc["scenarios"].as_array_mut().unwrap().push(slow);
    })
    .await;
    let mocks = json!([{ "url": "{{baseUrl}}", "mock": mock, "scenario": "slow" }]);
    save(bench, &shop.collection, |doc| {
        doc["runs"] = json!([{ "name": "Nightly", "mocks": mocks }]);
    })
    .await;
    let watch = json!({ "name": "Watch", "targets": [shop.collection],
        "run": { "mocks": mocks } });
    let saved = bench.call("monitor.save", json!({ "doc": watch })).await;
    let (port, _) = start(bench, &mock).await;
    bench
        .call("mock.use", json!({ "mock": mock, "scenario": "slow" }))
        .await;
    until(port, "/ping", "slow one").await;

    for (from, to) in [("slow", "Chậm"), ("slow", "default"), ("gone", "x")] {
        let params = json!({ "mock": mock, "from": from, "to": to });
        bench.fails("mock.renameScenario", params).await;
    }
    let params = json!({ "mock": mock, "from": "slow", "to": "cham" });
    let mut events = bench.app.events();
    bench.call("mock.renameScenario", params).await;
    heard(&mut events, |event| {
        matches!(event, AppEvent::ScenarioRenamed { mock: one, from, to }
            if *one == mock && from == "slow" && to == "cham")
    })
    .await;

    let now = doc(bench, &mock).await;
    let names: Vec<&str> = now["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["default", "cham"]);
    let files = bench.files();
    assert!(files.contains("slow one"));
    let home = bench.root().join("mocks");
    let folder = fs::read_dir(home).unwrap().next().unwrap().unwrap().path();
    assert!(folder.join("cham.js").is_file() && !folder.join("slow.js").exists());
    let collection = doc(bench, &shop.collection).await;
    assert_eq!(collection["runs"][0]["mocks"][0]["scenario"], "cham");
    let monitor = bench
        .call("monitor.read", json!({ "id": saved["id"] }))
        .await;
    assert_eq!(monitor["doc"]["run"]["mocks"][0]["scenario"], "cham");
    let running = bench.call("mock.state", json!({})).await;
    assert_eq!(running[0]["scenario"], "cham");
    until(port, "/ping", "slow one").await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_that_cannot_reach_every_mention_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;

    let shop = Shop::new().await;
    let bench = &shop.bench;
    let mock = make(bench, from_collection(&shop, "static")).await;
    save(bench, &mock, |doc| {
        doc["scenarios"][0]["name"] = "slow".into();
    })
    .await;
    let mocks = json!([{ "url": "{{baseUrl}}", "mock": mock, "scenario": "slow" }]);
    save(bench, &shop.collection, |doc| {
        doc["runs"] = json!([{ "name": "Nightly", "mocks": mocks }]);
    })
    .await;
    let watch = json!({ "name": "Watch", "targets": [shop.collection], "run": { "mocks": mocks } });
    let saved = bench.call("monitor.save", json!({ "doc": watch })).await;
    let collections = fs::read_dir(bench.root().join("collections")).unwrap();
    let collection_folder = collections.flatten().next().unwrap().path();
    let set_mode = |path: &std::path::Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };

    let params = json!({ "mock": mock, "from": "slow", "to": "cham" });
    for locked in [collection_folder, bench.root().join("monitors")] {
        set_mode(&locked, 0o555);
        bench.fails("mock.renameScenario", params.clone()).await;
        set_mode(&locked, 0o755);
        assert_eq!(doc(bench, &mock).await["scenarios"][0]["name"], "slow");
        let collection = doc(bench, &shop.collection).await;
        assert_eq!(collection["runs"][0]["mocks"][0]["scenario"], "slow");
        let read = json!({ "id": saved["id"] });
        let monitor = bench.call("monitor.read", read).await;
        assert_eq!(monitor["doc"]["run"]["mocks"][0]["scenario"], "slow");
    }
    bench.call("mock.renameScenario", params).await;
}
