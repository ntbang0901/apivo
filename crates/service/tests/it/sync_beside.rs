//! Workspace things that are not requests or collections must travel too: gRPC items with
//! definition files, header presets and monitors.

use std::{fs, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_server::testing::TestServer;
use serde_json::{Value, json};

use crate::{
    support::Bench,
    sync::{asked, by_hand, find, item, pair, set, sync},
};

async fn both(from: &Bench, to: &Bench) -> Value {
    sync(from).await;
    sync(to).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grpc_request_reaches_the_other_machine_and_can_be_kept_twice() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let shop = find(&an, "Cửa hàng 📚").await;
    let call = json!({ "kind": "grpc", "name": "Đặt hàng", "url": "grpc://a.test:1" });
    let added = an.add(Some(&shop), call).await;

    let state = both(&an, &binh).await;
    assert_eq!(state["held"], 0, "{state}");
    assert_eq!(item(&binh, &added).await["doc"]["kind"], "grpc");

    set(&an, &added, json!({ "url": "grpc://an.test:1" })).await;
    set(&binh, &added, json!({ "url": "grpc://binh.test:1" })).await;
    let state = both(&an, &binh).await;
    assert_eq!(state["questions"], 1, "{state}");
    let question = asked(&binh).await;
    let answer = json!({ "question": question["id"], "take": "both" });
    let answered = binh.call("sync.answer", answer).await;
    let copy = answered["added"].as_str().unwrap();
    assert_eq!(item(&binh, copy).await["doc"]["kind"], "grpc");
}

async fn presets(bench: &Bench) -> Vec<String> {
    let list = bench.call("presets.list", json!({})).await;
    let names = list.as_array().unwrap().iter();
    let mut names: Vec<String> = names
        .map(|one| one["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

async fn save_preset(bench: &Bench, name: &str) {
    let headers = json!([{ "name": "X-Team", "value": name }]);
    let preset = json!({ "id": "", "name": name, "headers": headers });
    bench
        .call("presets.save", json!({ "preset": preset }))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn header_presets_are_shared_by_the_team() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    save_preset(&an, "Chung").await;
    both(&an, &binh).await;
    assert_eq!(presets(&binh).await, ["Chung"]);

    // Each machine adds a preset before sending: keep both without asking.
    save_preset(&an, "Của An").await;
    save_preset(&binh, "Của Bình").await;
    sync(&an).await;
    let state = both(&binh, &an).await;
    assert_eq!(state["questions"], 0, "{state}");
    for bench in [&an, &binh] {
        assert_eq!(presets(bench).await, ["Chung", "Của An", "Của Bình"]);
    }
}

async fn monitors(bench: &Bench) -> Vec<Value> {
    let list = bench.call("monitor.list", json!({})).await;
    let list = list.as_array().unwrap().iter();
    // The list includes deleted monitors that can still be restored.
    list.filter(|one| one["removedAt"].is_null())
        .cloned()
        .collect()
}

async fn save_monitor(bench: &Bench, id: Option<&str>, name: &str, target: &str) -> Value {
    let doc = json!({ "name": name, "targets": [target] });
    let mut params = json!({ "doc": doc, "enable": false });
    if let Some(id) = id {
        params["id"] = id.into();
    }
    bench.call("monitor.save", params).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_travels_with_the_workspace_and_stays_off_until_switched_on() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let shop = find(&an, "Cửa hàng 📚").await;
    let saved = save_monitor(&an, None, "Hằng đêm", &shop).await;
    let id = saved["id"].as_str().unwrap().to_owned();

    let state = both(&an, &binh).await;
    assert_eq!(state["held"], 0, "{state}");
    let there = monitors(&binh).await;
    assert_eq!(
        (&there[0]["id"], &there[0]["name"]),
        (&json!(id), &json!("Hằng đêm"))
    );
    assert_eq!(there[0]["enabled"], false);

    save_monitor(&binh, Some(&id), "Mỗi sáng", &shop).await;
    both(&binh, &an).await;
    assert_eq!(monitors(&an).await[0]["name"], "Mỗi sáng");

    an.call("monitor.remove", json!({ "id": id })).await;
    both(&an, &binh).await;
    assert_eq!(monitors(&binh).await, Vec::<Value>::new());
    let log = binh.call("sync.log", json!({})).await;
    let line = log
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["what"] == "removed");
    assert_eq!(
        line.map(|row| &row["kind"]),
        Some(&json!("monitor")),
        "{log}"
    );

    // Restoring on the receiving machine brings it back on both.
    let aside = binh.call("sync.removedBeside", json!({})).await;
    assert_eq!(aside, json!([id]));
    binh.call("monitor.restore", json!({ "id": id })).await;
    let aside = binh.call("sync.removedBeside", json!({})).await;
    assert_eq!(aside, json!([]));
    both(&binh, &an).await;
    for bench in [&an, &binh] {
        assert_eq!(monitors(bench).await[0]["name"], "Mỗi sáng");
    }
}

async fn add_proto(bench: &Bench, path: &str, text: &str) {
    let files = json!([{ "path": path, "content": STANDARD.encode(text) }]);
    let added = bench
        .call("grpc.add", json!({ "files": files, "overwrite": true }))
        .await;
    assert_eq!(added["conflicts"], json!([]), "{added}");
}

fn proto(root: &Path, path: &str) -> Option<String> {
    fs::read_to_string(root.join("proto").join(path)).ok()
}

const SHOP: &str = "syntax = \"proto3\";\npackage shop;\n\nmessage Order {\n  string id = 1;\n}\n\nmessage Line {\n  int32 count = 1;\n}\n";

#[tokio::test(flavor = "multi_thread")]
async fn proto_files_go_to_the_other_machine() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = &binh.bench;
    for bench in [&an, binh] {
        by_hand(bench).await;
    }
    // The second machine works in the downloaded directory.
    let (here, there) = (an.root(), binh.dir().join("tai-ve"));
    add_proto(&an, "api/shop.proto", SHOP).await;
    let state = both(&an, binh).await;
    assert_eq!(state["held"], 0, "{state}");
    assert_eq!(proto(&there, "api/shop.proto").as_deref(), Some(SHOP));

    // Two machines edit different places of one file: merged by line.
    add_proto(
        &an,
        "api/shop.proto",
        &SHOP.replace("string id", "string code"),
    )
    .await;
    add_proto(
        binh,
        "api/shop.proto",
        &SHOP.replace("int32 count", "int64 count"),
    )
    .await;
    sync(&an).await;
    let state = both(binh, &an).await;
    assert_eq!(state["questions"], 0, "{state}");
    let both_edits = SHOP
        .replace("string id", "string code")
        .replace("int32 count", "int64 count");
    for root in [&here, &there] {
        assert_eq!(
            proto(root, "api/shop.proto").as_deref(),
            Some(both_edits.as_str())
        );
    }

    // Deleted here, the other machine removes it and can restore it.
    fs::remove_file(here.join("proto/api/shop.proto")).unwrap();
    both(&an, binh).await;
    assert_eq!(proto(&there, "api/shop.proto"), None);
    let aside = binh.call("sync.removedBeside", json!({})).await;
    assert_eq!(aside.as_array().map(Vec::len), Some(1), "{aside}");
    binh.call(
        "sync.restoreFile",
        json!({ "path": "proto/api/shop.proto" }),
    )
    .await;
    let aside = binh.call("sync.removedBeside", json!({})).await;
    assert_eq!(aside, json!([]));
    both(binh, &an).await;
    for root in [&here, &there] {
        assert_eq!(
            proto(root, "api/shop.proto").as_deref(),
            Some(both_edits.as_str())
        );
    }
}

/// Someone keeps a definition in another repository and links to it. The link stays on their
/// machine, and nobody loses the file.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_shared_file_replaced_by_a_link_stays_for_everyone_else() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = &binh.bench;
    for bench in [&an, binh] {
        by_hand(bench).await;
    }
    for path in ["shop.proto", "api/order.proto"] {
        add_proto(&an, path, SHOP).await;
    }
    both(&an, binh).await;
    let elsewhere = binh.dir().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let there = binh.dir().join("tai-ve/proto");
    for name in ["shop.proto", "api"] {
        fs::rename(there.join(name), elsewhere.join(name)).unwrap();
        std::os::unix::fs::symlink(elsewhere.join(name), there.join(name)).unwrap();
    }

    both(binh, &an).await;
    for path in ["shop.proto", "api/order.proto"] {
        assert_eq!(proto(&an.root(), path).as_deref(), Some(SHOP), "{path}");
    }

    // A change from the others waits, and does not go through the link.
    let changed = SHOP.replace("string id", "string code");
    add_proto(&an, "shop.proto", &changed).await;
    let state = both(&an, binh).await;
    assert_eq!(state["held"], 1, "{state}");
    assert_eq!(proto(&an.root(), "shop.proto"), Some(changed));
    assert!(there.join("shop.proto").is_symlink());
    let linked = fs::read_to_string(elsewhere.join("shop.proto")).unwrap();
    assert_eq!(linked, SHOP);
}

/// Folder of the only mock in the workspace at `root`.
fn mock_home(root: &Path) -> std::path::PathBuf {
    let mut found = fs::read_dir(root.join("mocks")).unwrap();
    let home = found.next().unwrap().unwrap().path();
    assert!(found.next().is_none());
    home
}

fn names(dir: &Path) -> Vec<String> {
    let found = fs::read_dir(dir).unwrap();
    let mut names: Vec<String> = found
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mock_file_changing_only_letter_case_is_kept_on_every_machine() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = &binh.bench;
    for bench in [&an, binh] {
        by_hand(bench).await;
    }
    an.add(None, json!({ "kind": "mock", "name": "Shop" }))
        .await;
    let here = mock_home(&an.root());
    fs::create_dir(here.join("data")).unwrap();
    fs::write(here.join("data/list.json"), "[1]").unwrap();
    fs::write(here.join("extra.json"), "[2]").unwrap();
    both(&an, binh).await;
    let there = mock_home(&binh.dir().join("tai-ve"));
    let before = names(&there);
    assert!(before.contains(&"extra.json".to_owned()), "{before:?}");

    fs::rename(here.join("extra.json"), here.join("Extra.json")).unwrap();
    fs::rename(here.join("data"), here.join("Data")).unwrap();
    both(&an, binh).await;
    both(binh, &an).await;
    for home in [&here, &there] {
        let now = names(home);
        assert!(now.contains(&"Extra.json".to_owned()), "{now:?}");
        assert!(now.contains(&"Data".to_owned()), "{now:?}");
        assert_eq!(fs::read_to_string(home.join("Extra.json")).unwrap(), "[2]");
        assert_eq!(
            fs::read_to_string(home.join("Data/list.json")).unwrap(),
            "[1]"
        );
    }
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_collection_or_mock_file_replaced_by_a_link_stays_for_everyone_else() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = &binh.bench;
    for bench in [&an, binh] {
        by_hand(bench).await;
    }
    let shop = find(&an, "Cửa hàng 📚").await;
    an.add(None, json!({ "kind": "mock", "name": "Shop" }))
        .await;
    let here = mock_home(&an.root());
    fs::write(here.join("extra.json"), "[1]").unwrap();
    both(&an, binh).await;

    let root = binh.dir().join("tai-ve");
    let elsewhere = binh.dir().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let linked = |path: &Path| {
        let target = elsewhere.join(path.file_name().unwrap());
        fs::rename(path, &target).unwrap();
        std::os::unix::fs::symlink(target, path).unwrap();
    };
    linked(&root.join("collections"));
    linked(&mock_home(&root).join("extra.json"));
    let state = both(binh, &an).await;
    assert_eq!(
        item(&an, &shop).await["doc"]["name"],
        "Cửa hàng 📚",
        "{state}"
    );
    assert_eq!(fs::read_to_string(here.join("extra.json")).unwrap(), "[1]");

    // News about them waits, and everything else still arrives.
    set(&an, &shop, json!({ "name": "Cửa hàng mới" })).await;
    fs::write(here.join("extra.json"), "[1, 2]").unwrap();
    add_proto(&an, "shop.proto", SHOP).await;
    let state = both(&an, binh).await;
    assert_eq!(state["phase"], "idle", "{state}");
    assert_eq!(state["held"], 2, "{state}");
    assert_eq!(proto(&root, "shop.proto").as_deref(), Some(SHOP));
    let kept = fs::read_to_string(elsewhere.join("extra.json")).unwrap();
    assert_eq!(kept, "[1]");
}
