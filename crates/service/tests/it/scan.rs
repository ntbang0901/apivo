use serde_json::{Value, json};

use crate::support::{Bench, request};

/// Khóa giả được ghép lúc chạy, vì bộ quét của máy chặn khóa viết thẳng trong mã nguồn.
fn key() -> String {
    format!("ghp_{}", "q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5Ja0Ec7Ug2X")
}

fn with_key(name: &str) -> Value {
    let mut doc = request(name, "https://api.cong-ty.vn/sach");
    doc["headers"] = json!([{ "name": "Authorization", "value": format!("token {}", key()) }]);
    doc
}

/// Request và folder phải nằm trong một collection.
async fn collection(bench: &Bench) -> String {
    bench
        .add(None, json!({ "kind": "collection", "name": "Kho sách" }))
        .await
}

async fn check(bench: &Bench, items: Value) -> Vec<Value> {
    let result = bench.call("scan.check", json!({ "items": items })).await;
    assert!(
        !result.to_string().contains(&key()),
        "không được trả giá trị"
    );
    result["findings"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_a_draft_is_reported_with_its_place_but_never_its_value() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench
        .add(Some(&group), request("Sách", "https://api.cong-ty.vn"))
        .await;
    let found = check(&bench, json!([{ "id": id, "doc": with_key("Sách") }])).await;
    assert_eq!(found.len(), 1, "{found:?}");
    let one = &found[0];
    assert_eq!(one["item"], id.as_str());
    assert_eq!(one["pointer"], "/headers/0/value");
    assert_eq!(
        (&one["from"], &one["to"]),
        (&json!(6), &json!(6 + key().len()))
    );
    assert_eq!(one["rule"], "github-pat");
    assert_eq!(one["field"], "Authorization");
    assert!(one["masked"].as_str().unwrap().contains('•'));
    // Bản trong file chưa có khóa.
    assert!(check(&bench, json!([{ "id": id }])).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_kept_as_a_secret_is_reported_wherever_it_is_written_out() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "khoa", "secret": true }] });
    let scope = bench.add(None, doc).await;
    let set = json!({ "scope": scope, "name": "khoa", "value": "rat-kin-2024", "secret": true });
    bench.call("variables.set", set).await;
    let mut doc = request("Ghi", "https://api.cong-ty.vn");
    doc["body"] = json!({ "kind": "text", "text": "mã là rat-kin-2024" });
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), doc).await;
    let found = check(&bench, json!([{ "id": id }])).await;
    assert_eq!(found[0]["rule"], "known");
    assert_eq!(found[0]["confidence"], "certain");
    assert_eq!(
        (&found[0]["from"], &found[0]["to"]),
        (&json!(6), &json!(18))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_said_not_to_be_secret_stays_quiet_after_a_restart() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let other = bench.add(Some(&group), with_key("Sách 2")).await;
    let place = json!({ "item": id, "pointer": "/headers/0/value", "from": 6 });
    let params = json!({ "items": [{ "id": id }], "places": [place], "reason": "khóa thử" });
    bench.call("scan.ignore", params.clone()).await;
    let file = std::fs::read_to_string(bench.root().join(".s1post-scan")).unwrap();
    assert!(
        !file.contains(&key()) && file.contains("khóa thử"),
        "{file}"
    );
    let bench = bench.restart().await;
    assert!(
        check(&bench, json!([{ "id": id }, { "id": other }]))
            .await
            .is_empty()
    );
    // Không còn chỗ đó nữa thì báo lỗi chứ không im lặng.
    let gone = json!({ "item": id, "pointer": "/url", "from": 0 });
    let params = json!({ "items": [{ "id": id }], "places": [gone] });
    let error = bench.fails("scan.ignore", params).await;
    assert!(error.message.contains("không còn"), "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_ignore_file_is_left_alone() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    std::fs::write(bench.root().join(".s1post-scan"), "<<<<<<< của tôi").unwrap();
    let result = bench
        .call("scan.check", json!({ "items": [{ "id": id }] }))
        .await;
    assert_eq!(result["findings"].as_array().unwrap().len(), 1);
    assert!(result["problem"].as_str().unwrap().contains(".s1post-scan"));
    let place = json!({ "item": id, "pointer": "/headers/0/value", "from": 6 });
    let params = json!({ "items": [{ "id": id }], "places": [place] });
    bench.fails("scan.ignore", params).await;
    let file = std::fs::read_to_string(bench.root().join(".s1post-scan")).unwrap();
    assert_eq!(file, "<<<<<<< của tôi");
}

#[tokio::test(flavor = "multi_thread")]
async fn reminders_follow_the_level_chosen_for_the_workspace() {
    let bench = Bench::new().await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "auto", "inGit": false, "active": false })
    );
    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let bench = bench.restart().await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "block", "inGit": false, "active": true })
    );
    bench.call("scan.setMode", json!({ "mode": "off" })).await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(settings["active"], false);
    std::fs::create_dir(bench.root().join(".git")).unwrap();
    bench.call("scan.setMode", json!({ "mode": "auto" })).await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "auto", "inGit": true, "active": true })
    );
}

fn headers_of(name: &str, value: &str) -> Value {
    let mut doc = request(name, "https://api.cong-ty.vn/sach");
    doc["headers"] = json!([{ "name": "Authorization", "value": value }]);
    doc
}

async fn read(bench: &Bench, id: &str) -> Value {
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

async fn reveal(bench: &Bench, scope: &str, name: &str) -> Value {
    let params = json!({ "scope": scope, "name": name });
    bench.call("variables.reveal", params).await
}

fn at(item: &str, pointer: &str, from: usize) -> Value {
    json!({ "item": item, "pointer": pointer, "from": from })
}

async fn keep_in_variable(bench: &Bench, drafts: Value, places: Value) -> Value {
    let params = json!({ "drafts": drafts, "places": places, "target": { "kind": "variable" } });
    bench.call("scan.move", params).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_kept_as_one_secret_variable_and_replaced_everywhere() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let first = bench.add(Some(&group), with_key("Sách")).await;
    let mut other = request("Ghi", "https://api.cong-ty.vn");
    other["body"] = json!({ "kind": "json", "text": format!("{{\"khoa\": \"{}\"}}", key()) });
    other["scripts"] = json!({ "beforeRequest": format!("const k = '{}';", key()) });
    other["checks"] = json!([{ "check": "equals", "path": "a", "value": key() }]);
    let second = bench.add(Some(&group), other).await;
    let draft = headers_of("Sách nháp", &format!("Bearer {}", key()));
    let draft_id = "0b9c2f6e-0000-4000-8000-000000000001";
    let drafts = json!([{ "id": draft_id, "doc": draft, "parent": group }]);
    let places = json!([at(&first, "/headers/0/value", 6)]);
    let done = keep_in_variable(&bench, drafts, places).await;

    assert_eq!(
        done["moved"],
        json!([{ "name": "github_pat", "places": 4 }])
    );
    assert_eq!(
        bench.files().matches(&key()).count(),
        1,
        "chỉ còn ở bảng kiểm tra"
    );
    let doc = read(&bench, &first).await;
    assert_eq!(doc["headers"][0]["value"], "token {{github_pat}}");
    let doc = read(&bench, &second).await;
    assert_eq!(doc["body"]["text"], "{\"khoa\": \"{{github_pat}}\"}");
    assert_eq!(
        doc["scripts"]["beforeRequest"],
        "const k = pm.variables.get('github_pat');"
    );
    // Ô của bảng kiểm tra không nhận biến, nên được kể ra cho người dùng tự sửa.
    let left: Vec<_> = done["left"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["pointer"])
        .collect();
    assert_eq!(left, [&json!("/checks/0/value")]);
    let collection = read(&bench, &group).await;
    assert_eq!(collection["variables"][0]["name"], "github_pat");
    assert_eq!(collection["variables"][0]["secret"], true);
    assert_eq!(reveal(&bench, &group, "github_pat").await, key().as_str());
    let changed = done["items"].as_array().unwrap();
    let draft = changed.iter().find(|one| one["id"] == draft_id).unwrap();
    assert_eq!(
        draft["draft"]["headers"][0]["value"],
        "Bearer {{github_pat}}"
    );

    let undone = bench
        .call("scan.undo", json!({ "token": done["undo"], "drafts": [] }))
        .await;
    assert_eq!(undone["changed"], json!([]));
    assert_eq!(
        read(&bench, &first).await["headers"][0]["value"],
        format!("token {}", key())
    );
    assert_eq!(read(&bench, &group).await["variables"], json!([]));
    assert_eq!(reveal(&bench, &group, "github_pat").await, Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_environment_variable_holding_the_key_becomes_secret_in_place() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "khoa", "value": key() }] });
    let scope = bench.add(None, doc).await;
    let places = json!([at(&scope, "/variables/0/value", 0)]);
    let done = keep_in_variable(&bench, json!([]), places).await;
    assert_eq!(done["moved"], json!([{ "name": "khoa", "places": 1 }]));
    assert!(!bench.files().contains(&key()));
    assert_eq!(read(&bench, &scope).await["variables"][0]["secret"], true);
    assert_eq!(reveal(&bench, &scope, "khoa").await, key().as_str());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_used_by_two_collections_goes_to_the_globals_and_a_known_one_keeps_its_name() {
    let bench = Bench::new().await;
    let first = collection(&bench).await;
    let second = bench
        .add(None, json!({ "kind": "collection", "name": "Kho phim" }))
        .await;
    let a = bench.add(Some(&first), with_key("A")).await;
    bench.add(Some(&second), with_key("B")).await;
    let done = keep_in_variable(&bench, json!([]), json!([at(&a, "/headers/0/value", 6)])).await;
    assert_eq!(done["moved"][0]["places"], 2);
    assert_eq!(
        reveal(&bench, "globals", "github_pat").await,
        key().as_str()
    );
    assert!(!bench.files().contains(&key()));

    // Dán lại đúng khóa đó: dùng lại biến đã có chứ không tạo thêm.
    let c = bench.add(Some(&first), with_key("C")).await;
    keep_in_variable(&bench, json!([]), json!([at(&c, "/headers/0/value", 6)])).await;
    assert_eq!(
        read(&bench, &c).await["headers"][0]["value"],
        "token {{github_pat}}"
    );
    assert_eq!(
        read(&bench, "globals").await["variables"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_kept_in_the_vault_is_only_sent_to_the_host_given() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let target = json!({ "kind": "vault", "name": "khoa-github", "domains": ["api.cong-ty.vn"] });
    let params =
        json!({ "drafts": [], "places": [at(&id, "/headers/0/value", 6)], "target": target });
    let done = bench.call("scan.move", params).await;
    assert!(!done.to_string().contains(&key()));
    assert_eq!(
        read(&bench, &id).await["headers"][0]["value"],
        "token {{vault:khoa-github}}"
    );
    let items = bench.call("vault.list", json!({})).await;
    assert_eq!(items[0]["name"], "khoa-github");
    assert_eq!(items[0]["domains"], json!(["api.cong-ty.vn"]));
    bench
        .call("scan.undo", json!({ "token": done["undo"], "drafts": [] }))
        .await;
    assert_eq!(bench.call("vault.list", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_leaves_what_was_edited_since_and_keeps_the_secret_it_needs() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let done = keep_in_variable(&bench, json!([]), json!([at(&id, "/headers/0/value", 6)])).await;
    let mut doc = read(&bench, &id).await;
    doc["name"] = json!("Đổi tên");
    bench
        .call("item.save", json!({ "id": id, "doc": doc }))
        .await;
    let undone = bench
        .call("scan.undo", json!({ "token": done["undo"], "drafts": [] }))
        .await;
    assert_eq!(undone["changed"], json!([id]));
    assert_eq!(reveal(&bench, &group, "github_pat").await, key().as_str());
}
