//! Odd cases: broken files, masked variable names, values only left in history.

use serde_json::{Value, json};

use super::*;

/// The item's file.
async fn file_of(bench: &Bench, id: &str) -> std::path::PathBuf {
    let entry = bench.call("item.read", json!({ "id": id })).await;
    entry["path"].as_str().unwrap().into()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_hidden_by_an_environment_is_never_reused() {
    let bench = Bench::new().await;
    let group = json!({
        "kind": "collection",
        "name": "Kho sách",
        "variables": [{ "name": "token", "value": key(), "enabled": true }],
    });
    let group = bench.add(None, group).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let env = json!({
        "kind": "environment",
        "name": "Thật",
        "variables": [{ "name": "token", "value": "của máy khác", "enabled": true }],
    });
    bench.add(None, env).await;

    let places = json!([at(&id, "/headers/0/value", 6)]);
    keep_in_variable(&bench, json!([]), places).await;
    // `{{token}}` takes the environment's value.
    let doc = read(&bench, &id).await;
    assert_eq!(doc["headers"][0]["value"], "token {{github_pat}}");
    assert_eq!(reveal(&bench, &group, "github_pat").await, key());

    // Move again, with both collection variables already holding this key.
    let next = bench.add(Some(&group), with_key("Phim")).await;
    let places = json!([at(&next, "/headers/0/value", 6)]);
    keep_in_variable(&bench, json!([]), places).await;
    let doc = read(&bench, &next).await;
    assert_eq!(doc["headers"][0]["value"], "token {{github_pat}}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_in_a_broken_file_can_be_said_not_to_be_secret() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench
        .add(Some(&group), request("Sách", "https://a.vn"))
        .await;
    let path = file_of(&bench, &id).await;
    std::fs::write(
        &path,
        format!("url: [\nheaders: {}\npassword: Mk-9\n", key()),
    )
    .unwrap();
    run_scan(&bench).await;
    let found = values(&bench).await;
    assert_eq!(found.len(), 2, "{found:?}");
    let keys: Vec<_> = found.iter().map(|one| one["key"].clone()).collect();

    bench
        .call("scan.mark", json!({ "keys": keys, "status": "ignored" }))
        .await;
    assert_eq!(run_scan(&bench).await["places"], 0);
    let found = values(&bench).await;
    assert!(
        found.iter().all(|one| one["status"] == "ignored"),
        "{found:?}"
    );
}

#[tokio::test]
async fn a_leak_in_a_file_that_is_not_an_item_can_be_let_through() {
    let kit = crate::git::Kit::new().await;
    kit.committed().await;
    let text = format!("Đọc trước 📖\nkhóa mẫu: {}\npassword: Mk-9x\n", key());
    std::fs::write(kit.bench.root().join("README.md"), text).unwrap();
    let look = || {
        kit.bench
            .call("scan.commit", json!({ "keys": ["README.md"] }))
    };
    let found = look().await;
    let places: Vec<Value> = found["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| json!({ "item": one["item"], "pointer": "", "from": one["from"] }))
        .collect();
    assert_eq!(places.len(), 2);

    let mut params = json!({ "items": [], "places": places });
    kit.bench.call("scan.ignore", params.clone()).await;
    assert_eq!(look().await["findings"], json!([]));

    // Undo reports it again and leaves no file behind.
    params["undo"] = json!(true);
    kit.bench.call("scan.ignore", params.clone()).await;
    assert_eq!(look().await["findings"], found["findings"]);
    assert!(!kit.bench.root().join(".s1post-scan").exists());

    params["places"] = json!([{ "item": "../ngoai.txt", "pointer": "", "from": 0 }]);
    kit.bench.fails("scan.ignore", params).await;
}

#[tokio::test]
async fn a_value_left_only_in_the_history_can_be_said_not_to_be_secret() {
    let kit = crate::git::Kit::new().await;
    let (collection, _) = kit.committed().await;
    let id = kit.bench.add(Some(&collection), with_key("Sách")).await;
    kit.commit("Thêm khóa").await;
    let clean = request("Sách", "https://a.vn");
    kit.bench
        .call("item.save", json!({ "id": id, "doc": clean }))
        .await;
    kit.bench.call("scan.history", json!({ "job": "h" })).await;
    let key_of = values(&kit.bench).await[0]["key"].clone();
    kit.bench
        .call(
            "scan.mark",
            json!({ "keys": [key_of], "status": "ignored" }),
        )
        .await;
    assert_eq!(values(&kit.bench).await[0]["status"], "ignored");
    kit.bench.call("scan.history", json!({ "job": "h" })).await;
    run_scan(&kit.bench).await;
    assert_eq!(values(&kit.bench).await[0]["status"], "ignored");

    // Writing it back into the file makes it something to handle again.
    kit.bench.add(Some(&collection), with_key("Mới")).await;
    run_scan(&kit.bench).await;
    assert_eq!(values(&kit.bench).await[0]["status"], "new");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_placeholder_does_not_stop_the_export_of_a_blocked_workspace() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let mut doc = request("Sách", "https://a.vn");
    doc["headers"] = json!([{ "name": "X-Api-Key", "value": "changeme" }]);
    bench.add(Some(&group), doc).await;
    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let plan = bench
        .call("export.plan", json!({ "format": "postman" }))
        .await;
    assert_eq!(plan["blocked"], false, "{plan}");
    let path = bench.dir().join("ra.json");
    bench
        .call("export.write", json!({ "format": "postman", "path": path }))
        .await;
    assert!(path.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_pasted_as_a_name_is_not_stored_either() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let mut doc = request("Sách", "https://a.vn");
    doc["headers"] = json!([{ "name": key(), "value": format!("token {}", key()) }]);
    bench.add(Some(&group), doc).await;
    run_scan(&bench).await;
    assert_eq!(values(&bench).await[0]["places"], 2);
    assert!(!holds(&app_data(&bench), &key()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_with_thousands_of_tokens_is_read_in_a_moment() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let mut doc = request("Phiên", "https://a.vn");
    let rows: Vec<Value> = (0..5000)
        .map(|n| json!({ "ten": format!("Bạn {n} 🔑"), "token": format!("k3y-that-{n}") }))
        .collect();
    let body = serde_json::to_string_pretty(&rows).unwrap();
    doc["body"] = json!({ "type": "json", "text": body });
    let id = bench.add(Some(&group), doc).await;
    let started = std::time::Instant::now();
    let found = check(&bench, json!([{ "id": id }])).await;
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    assert_eq!(found.len(), 5000);
    let last = found.last().unwrap();
    let units: Vec<u16> = body.encode_utf16().collect();
    let at = |name: &str| last[name].as_u64().unwrap() as usize;
    let shown = String::from_utf16(&units[at("from")..at("to")]).unwrap();
    assert_eq!(shown, "k3y-that-4999");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hundred_keys_move_out_of_a_large_workspace_in_one_go() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let first = bench.add(Some(&group), with_key("Mẫu")).await;
    let path = file_of(&bench, &first).await;
    let sample = std::fs::read_to_string(&path).unwrap();
    let mut places = vec![];
    for number in 0..1500 {
        let id = format!("{}{number:012}", &first[..first.len() - 12]);
        let value = if number < 100 {
            places.push(at(&id, "/headers/0/value", 6));
            // A different key per request.
            key().replace(&key()[key().len() - 3..], &format!("{number:03}"))
        } else {
            "{{khác}}".to_owned()
        };
        let text = sample
            .replace(&first, &id)
            .replace("Mẫu", &format!("Sách {number}"))
            .replace(&key(), &value);
        std::fs::write(path.with_file_name(format!("sach-{number}.yaml")), text).unwrap();
    }

    let work = keep_in_variable(&bench, json!([]), Value::from(places));
    let time = std::time::Duration::from_secs(30);
    let done = tokio::time::timeout(time, work)
        .await
        .expect("the move took too long");
    let names: std::collections::BTreeSet<_> = done["moved"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 100);
    assert_eq!(run_scan(&bench).await["places"], 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_space_is_scanned_like_any_workspace_and_marked_as_one() {
    let bench = Bench::new().await;
    let scratch = bench
        .app
        .call(None, "workspace.scratch", json!({}))
        .await
        .unwrap();
    let id = scratch["id"].as_str().unwrap();
    let mut doc = request("Thử", "https://a.vn");
    doc["body"] = json!({ "type": "text", "text": key() });
    let shop = json!({ "doc": { "kind": "collection", "name": "Nháp" }, "place": {} });
    let shop = bench.app.call(Some(id), "item.create", shop).await.unwrap();
    add_in(&bench, id, shop["id"].as_str().unwrap(), doc).await;

    assert_eq!(run_scan(&bench).await["workspaces"], 2);
    let report = bench.call("scan.list", json!({})).await;
    assert_eq!(report["values"][0]["workspaces"], json!([id]));
    let marked: Vec<_> = report["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["scratch"] == true)
        .map(|one| &one["id"])
        .collect();
    assert_eq!(marked, [id]);
}

/// A variable whose Initial is the leaked key while Current is the local value this machine sends.
#[tokio::test(flavor = "multi_thread")]
async fn a_variable_with_its_own_value_on_this_machine_keeps_sending_that_value() {
    let bench = Bench::new().await;
    let variables = json!([{ "name": "token", "value": key() }]);
    let shop = json!({ "kind": "collection", "name": "Kho", "variables": variables });
    let shop = bench.add(None, shop).await;
    let mut doc = request("Ghi", "https://a.vn");
    doc["body"] = json!({ "type": "text", "text": key() });
    let item = bench.add(Some(&shop), doc).await;
    let own = json!({ "scope": shop, "name": "token", "value": "cua-rieng-toi", "secret": false });
    bench.call("variables.set", own).await;
    let local = async || {
        let local = bench
            .call("variables.local", json!({ "scope": shop }))
            .await;
        let local = local.as_array().unwrap().clone();
        let one = |one: &Value| (one["name"].clone(), one["value"].clone());
        local.iter().map(one).collect::<Vec<_>>()
    };

    let place = json!([at(&shop, "/variables/0/value", 0)]);
    let done = keep_in_variable(&bench, json!([]), place.clone()).await;
    assert_eq!(reveal(&bench, &shop, "token").await, "cua-rieng-toi");
    // The place writing the old key must still send the old key, so must not point at `token`.
    let text = read(&bench, &item).await["body"]["text"].clone();
    assert_eq!(text, "{{github_pat}}");
    assert_eq!(reveal(&bench, &shop, "github_pat").await, key().as_str());
    assert!(
        !app_data(&bench)
            .windows(13)
            .any(|part| part == b"cua-rieng-toi")
    );

    let undo = json!({ "token": done["undo"], "drafts": [] });
    bench.call("scan.undo", undo).await;
    assert_eq!(local().await, [(json!("token"), json!("cua-rieng-toi"))]);
    assert_eq!(read(&bench, &shop).await["variables"][0]["value"], key());

    // Same for the vault: the local value beats the vault item.
    let target = json!({ "kind": "vault", "name": "khoa", "domains": [] });
    let params = json!({ "drafts": [], "places": place, "target": target });
    bench.call("scan.move", params).await;
    assert_eq!(reveal(&bench, &shop, "token").await, "cua-rieng-toi");
    assert_eq!(read(&bench, &item).await["body"]["text"], "{{vault:khoa}}");
}
