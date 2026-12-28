//! Nhóm header mẫu nằm trong `s1post.yaml`, đọc lại được sau khi file bị sửa từ ngoài.

use serde_json::{Value, json};

use crate::support::Bench;

fn preset(id: &str, name: &str, headers: Value) -> Value {
    json!({ "preset": { "id": id, "name": name, "headers": headers } })
}

fn auth() -> Value {
    json!([
        { "name": "Authorization", "value": "Bearer {{token}}", "enabled": true },
        { "name": "X-Kênh", "value": "web 🛒", "enabled": false, "description": "kênh bán" },
        { "name": "  ", "value": "dòng trống", "enabled": true },
    ])
}

fn names(presets: &Value) -> Vec<&str> {
    let list = presets.as_array().unwrap();
    list.iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn presets_are_saved_in_the_workspace_file_and_can_be_edited_and_removed() {
    let bench = Bench::new().await;
    let saved = bench
        .call("presets.save", preset("", " Đăng nhập ", auth()))
        .await;
    assert_eq!(names(&saved), ["Đăng nhập"]);
    assert_eq!(saved[0]["headers"].as_array().unwrap().len(), 2);
    let id = saved[0]["id"].as_str().unwrap().to_owned();
    let manifest = std::fs::read_to_string(bench.root().join("s1post.yaml")).unwrap();
    assert!(manifest.contains("headerPresets:"), "{manifest}");
    assert!(manifest.contains("Bearer {{token}}"), "{manifest}");

    let second = json!([{ "name": "Accept", "value": "application/json" }]);
    bench
        .call("presets.save", preset("", "JSON", second.clone()))
        .await;
    let taken = bench
        .fails("presets.save", preset("", "json", second.clone()))
        .await
        .message;
    assert!(taken.contains("a preset named"), "{taken}");
    let edited = bench
        .call("presets.save", preset(&id, "Đăng nhập cũ", second))
        .await;
    assert_eq!(names(&edited), ["Đăng nhập cũ", "JSON"]);

    let removed = bench.call("presets.remove", json!({ "id": id })).await;
    assert_eq!(removed["at"], 0);
    assert_eq!(
        names(&bench.call("presets.list", json!({})).await),
        ["JSON"]
    );
    let back = json!({ "preset": removed["preset"], "at": removed["at"] });
    let back = bench.call("presets.save", back).await;
    assert_eq!(names(&back), ["Đăng nhập cũ", "JSON"]);
    assert_eq!(
        bench
            .call("presets.remove", json!({ "id": "không có" }))
            .await,
        Value::Null
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn searching_the_workspace_finds_presets() {
    let bench = Bench::new().await;
    bench
        .call("presets.save", preset("", "Đăng nhập", auth()))
        .await;
    let search = |text: &str, places: Value| {
        json!({
            "search": "tìm",
            "scope": {
                "query": { "text": text, "case": false, "marks": false, "word": false, "regex": false },
                "filter": { "places": places },
                "drafts": [],
            },
        })
    };
    let found = bench.call("search.find", search("bearer", json!([]))).await;
    assert_eq!(found["presets"][0]["preset"]["name"], "Đăng nhập");
    assert_eq!(
        found["presets"][0]["hits"][0]["pointer"],
        "/headers/0/value"
    );
    assert_eq!(found["total"], 0);
    let found = bench
        .call("search.find", search("đăng", json!(["name"])))
        .await;
    assert_eq!(found["presets"][0]["hits"][0]["pointer"], "/name");
    let found = bench
        .call("search.find", search("bearer", json!(["scripts"])))
        .await;
    assert_eq!(found["presets"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn presets_pulled_from_git_show_up_and_blank_ones_are_refused() {
    let bench = Bench::new().await;
    let path = bench.root().join("s1post.yaml");
    let mut manifest = std::fs::read_to_string(&path).unwrap();
    manifest.push_str(
        "headerPresets:\n- id: a\n  name: Của đồng đội\n  headers:\n  - name: X-Team\n    value: '1'\n",
    );
    std::fs::write(&path, manifest).unwrap();
    let list = bench.call("presets.list", json!({})).await;
    assert_eq!(names(&list), ["Của đồng đội"]);
    for bad in [preset("", "  ", auth()), preset("", "Trống", json!([]))] {
        bench.fails("presets.save", bad).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_says_that_presets_stay_behind() {
    let bench = Bench::new().await;
    bench
        .call("presets.save", preset("", "Kênh web", auth()))
        .await;
    let notes = |plan: &Value| plan["omissions"].to_string();
    let whole = bench
        .call("export.plan", json!({ "format": "s1post" }))
        .await;
    assert!(notes(&whole).contains("Kênh web"), "{whole}");
    let part = bench
        .call(
            "export.plan",
            json!({ "items": ["globals"], "format": "s1post" }),
        )
        .await;
    assert!(!notes(&part).contains("Kênh web"), "{part}");
}

#[tokio::test(flavor = "multi_thread")]
async fn presets_written_by_hand_without_their_own_id_are_still_told_apart() {
    let bench = Bench::new().await;
    bench.call("presets.save", preset("", "Một", auth())).await;
    let path = bench.root().join("s1post.yaml");
    let mut manifest = std::fs::read_to_string(&path).unwrap();
    let written = "headerPresets:\n";
    manifest = manifest.replace(
        written,
        &format!("{written}- name: Hai\n  headers: [{{name: A, value: a}}]\n- name: Ba\n  headers: [{{name: B, value: b}}]\n"),
    );
    std::fs::write(&path, manifest).unwrap();
    let listed = bench.call("presets.list", json!({})).await;
    assert_eq!(names(&listed), ["Hai", "Ba", "Một"]);
    let id = listed[1]["id"].as_str().unwrap();
    bench.call("presets.remove", json!({ "id": id })).await;
    let left = bench.call("presets.list", json!({})).await;
    assert_eq!(names(&left), ["Hai", "Một"]);
}
