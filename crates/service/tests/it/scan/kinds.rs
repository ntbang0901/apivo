//! Datasets, mocks, WebSocket and gRPC items can also hold literal keys.

use serde_json::{Value, json};

use super::*;

/// A dataset with a view filtering on this key.
async fn dataset(bench: &Bench, query: &str) -> String {
    let dir = bench.root().join("datasets/files");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("khach.csv"), format!("ten,khoa\nAn,{}\n", key())).unwrap();
    let doc = json!({ "kind": "dataset", "name": "Khách", "sources": [{
        "id": "s1", "name": "khach", "kind": "file", "path": "datasets/files/khach.csv",
        // The type of a column named `password` is not a password.
        "columns": { "password": "text" },
    }], "views": [{ "id": "v1", "name": "một khách", "query": query }] });
    bench.add(None, doc).await
}

fn mock(only: &str) -> Value {
    json!({ "kind": "mock", "name": "Giả", "port": 4501, "scenarios": [
        { "name": "default", "default": true, "faults": { "status": 500, "only": [only] } }
    ] })
}

fn pointers(found: &[Value]) -> Vec<&str> {
    found
        .iter()
        .map(|one| one["pointer"].as_str().unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_a_view_or_a_mock_is_found_by_every_way_of_scanning() {
    let bench = Bench::new().await;
    let view = dataset(&bench, &format!("SELECT '{}' AS k", key())).await;
    let mock = bench.add(None, mock(&format!("GET /hook/{}", key()))).await;
    let found = check(&bench, json!([{ "id": view }, { "id": mock }])).await;
    let wanted = ["/views/0/query", "/scenarios/0/faults/only/0"];
    assert_eq!(pointers(&found), wanted);

    let summary = run_scan(&bench).await;
    assert_eq!(
        (&summary["items"], &summary["places"]),
        (&json!(3), &json!(2))
    );
    let found = values(&bench).await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["places"], 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn columns_compared_with_each_other_are_not_secrets() {
    let bench = Bench::new().await;
    let sql = "SELECT a.ten FROM khach a JOIN khach b ON a.token = b.token WHERE a.password = ?";
    let view = dataset(&bench, sql).await;
    assert_eq!(
        check(&bench, json!([{ "id": view }])).await,
        [] as [Value; 0]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_a_view_becomes_a_variable_the_view_can_still_read() {
    let bench = Bench::new().await;
    let sql = format!("SELECT ten FROM khach WHERE khoa = '{}'", key());
    let view = dataset(&bench, &sql).await;
    let group = collection(&bench).await;
    bench.add(Some(&group), with_key("Sách")).await;
    let from = sql.find(&key()).unwrap();

    let places = json!([at(&view, "/views/0/query", from)]);
    let done = keep_in_variable(&bench, json!([]), places).await;

    assert_eq!(done["left"], json!([]));
    assert_eq!(
        done["moved"],
        json!([{ "name": "github_pat", "places": 2 }])
    );
    let doc = read(&bench, &view).await;
    let now = "SELECT ten FROM khach WHERE khoa = '{{github_pat}}'";
    assert_eq!(doc["views"][0]["query"], now);
    // SQL does not see collection variables, so the variable must be a global.
    assert_eq!(reveal(&bench, "globals", "github_pat").await, key());
    let params = json!({ "id": view, "what": { "view": "v1" }, "job": "j1" });
    let answer = bench.call("dataset.query", params).await;
    assert_eq!(answer["page"][0]["cells"][0]["text"], "An");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_read_the_vault_or_a_variable_is_left_and_named() {
    let bench = Bench::new().await;
    let sql = format!("SELECT '{}' AS k", key());
    let view = dataset(&bench, &sql).await;
    let only = format!("GET /hook/{}", key());
    let mock = bench.add(None, mock(&only)).await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let params = json!({
        "drafts": [],
        "places": [at(&id, "/headers/0/value", 6)],
        "target": { "kind": "vault", "name": "github", "domains": ["api.cong-ty.vn"] },
    });

    let done = bench.call("scan.move", params).await;

    let mut left = pointers(done["left"].as_array().unwrap());
    left.sort_unstable();
    assert_eq!(left, ["/scenarios/0/faults/only/0", "/views/0/query"]);
    let doc = read(&bench, &id).await;
    assert_eq!(doc["headers"][0]["value"], "token {{vault:github}}");
    assert_eq!(read(&bench, &view).await["views"][0]["query"], sql);
    let doc = read(&bench, &mock).await;
    assert_eq!(doc["scenarios"][0]["faults"]["only"][0], only);
}

#[tokio::test]
async fn views_mocks_and_data_files_are_checked_before_a_commit() {
    let kit = crate::git::Kit::new().await;
    kit.committed().await;
    let view = dataset(&kit.bench, &format!("SELECT '{}' AS k", key())).await;
    let mock = kit.bench.add(None, mock(&format!("/{}", key()))).await;
    let data = "datasets/files/khach.csv";

    let params = json!({ "keys": [view, mock, data] });
    let found = kit.bench.call("scan.commit", params).await;

    let mut places: Vec<_> = found["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["item"].as_str().unwrap(),
                one["pointer"].as_str().unwrap(),
            )
        })
        .collect();
    places.sort_unstable();
    let mut wanted = [
        (view.as_str(), "/views/0/query"),
        (mock.as_str(), "/scenarios/0/faults/only/0"),
        (data, ""),
    ];
    wanted.sort_unstable();
    assert_eq!(places, wanted);
    assert_eq!(found["names"][&view], "Khách");
}

/// A code mock with keys in a scenario, in `lib/` and in `mocks/_lib/`.
async fn code_mock(bench: &Bench) -> String {
    let code = format!("const a = '{}';", key());
    let doc = json!({ "kind": "mock", "name": "Giỏ", "port": 4502, "answers": "code",
        "scenarios": [{ "name": "default", "default": true, "code": code }],
        "helpers": [{ "name": "kho", "code": code }] });
    let id = bench.add(None, doc).await;
    let shared = bench.root().join("mocks/_lib");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::write(shared.join("chung.js"), code).unwrap();
    id
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_the_code_of_a_mock_is_found_by_every_way_of_scanning() {
    let kit = crate::git::Kit::new().await;
    kit.committed().await;
    let bench = &kit.bench;
    let mock = code_mock(bench).await;
    let found = check(bench, json!([{ "id": mock }])).await;
    assert_eq!(pointers(&found), ["/scenarios/0/code", "/helpers/0/code"]);
    assert_eq!(run_scan(bench).await["places"], 3);

    // Choosing a file only reports places in it, addressed by field so they can be opened.
    for (path, item, pointer) in [
        ("mocks/gio/default.js", mock.as_str(), "/scenarios/0/code"),
        ("mocks/gio/lib/kho.js", mock.as_str(), "/helpers/0/code"),
        ("mocks/_lib/chung.js", "mocks/_lib/chung.js", ""),
    ] {
        let found = bench.call("scan.commit", json!({ "keys": [path] })).await;
        let findings = found["findings"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{path}: {found}");
        assert_eq!(findings[0]["item"], item);
        assert_eq!(findings[0]["pointer"], pointer);
        assert!(!found.to_string().contains(&key()));
    }
    let found = bench.call("scan.commit", json!({ "keys": [mock] })).await;
    assert_eq!(found["findings"], json!([]));
    let found = bench
        .call("scan.commit", json!({ "keys": ["mocks/gio/default.js"] }))
        .await;
    assert_eq!(found["names"][&mock], "Giỏ");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_once_committed_in_the_code_of_a_mock_is_found_in_the_history() {
    let kit = crate::git::Kit::new().await;
    kit.committed().await;
    let folder = kit.bench.root().join("mocks");
    code_mock(&kit.bench).await;
    // Other source code sharing the repository is not the app's.
    std::fs::write(kit.bench.root().join("khac.js"), key().replace("q7", "z8")).unwrap();
    kit.git(&["add", "-A"]);
    kit.git(&["commit", "-m", "Thêm khóa"]);
    std::fs::remove_dir_all(&folder).unwrap();
    kit.git(&["add", "-A"]);
    kit.git(&["commit", "-m", "Bỏ khóa"]);

    let done = kit.bench.call("scan.history", json!({ "job": "h" })).await;
    assert_eq!(done["found"], 1, "{done}");
    assert_eq!(values(&kit.bench).await[0]["committed"], true);
}

async fn dataset_text(bench: &Bench, id: &str) -> Value {
    bench.call("dataset.text", json!({ "id": id })).await
}

/// Appends a comment line to the dataset file, as typing in the YAML tab would.
async fn annotated(bench: &Bench, id: &str, said: &str) -> Value {
    let now = dataset_text(bench, id).await;
    let text = format!("{}# {said}\n", now["text"].as_str().unwrap());
    json!({ "id": id, "text": text, "revision": now["revision"] })
}

#[tokio::test]
async fn a_key_in_a_comment_of_a_dataset_is_found_and_can_be_let_through() {
    let kit = crate::git::Kit::new().await;
    kit.committed().await;
    let bench = &kit.bench;
    let id = dataset(bench, "SELECT 1").await;
    let typed = annotated(bench, &id, &format!("khóa cũ {}", key())).await;
    bench.call("dataset.saveText", typed).await;
    let text = dataset_text(bench, &id).await["text"].clone();
    let from = text.as_str().unwrap().encode_utf16().count() - key().len() - 1;

    let found = bench.call("scan.commit", json!({ "keys": [id] })).await;
    let finding = &found["findings"][0];
    let path = finding["item"].as_str().unwrap();
    assert!(path.starts_with("datasets/"), "{found}");
    assert_eq!(
        (&finding["pointer"], &finding["from"]),
        (&json!(""), &json!(from))
    );
    assert!(!found.to_string().contains(&key()));
    assert_eq!(run_scan(bench).await["places"], 1);

    let params = json!({ "items": [{ "id": path }], "places": [at(path, "", from)] });
    bench.call("scan.ignore", params).await;
    let found = bench.call("scan.commit", json!({ "keys": [id] })).await;
    assert_eq!(found["findings"], json!([]));
    assert_eq!(run_scan(bench).await["places"], 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_blocked_workspace_refuses_a_new_key_typed_as_yaml() {
    let bench = Bench::new().await;
    let id = dataset(&bench, &format!("SELECT '{}' AS k", key())).await;
    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let before = dataset_text(&bench, &id).await;

    let typed = annotated(&bench, &id, &key().replace("q7", "z8")).await;
    let error = bench.fails("dataset.saveText", typed).await;
    assert!(error.message.contains("blocks"), "{}", error.message);
    assert_eq!(dataset_text(&bench, &id).await, before);

    // A key already in the file does not block editing elsewhere.
    let typed = annotated(&bench, &id, "chỉ là lời ghi").await;
    bench.call("dataset.saveText", typed).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_every_part_of_a_grpc_item_is_found_and_becomes_one_variable() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let text = format!("{{ \"khoa\": \"{}\" }}", key());
    let doc = json!({
        "kind": "grpc", "name": "Đơn", "url": "localhost:1",
        "auth": { "type": "bearer", "token": key() },
        "metadata": [{ "name": "x-khoa", "value": key() }],
        "messages": [{ "name": "", "text": text }],
    });
    let id = bench.add(Some(&group), doc).await;
    let found = check(&bench, json!([{ "id": id }])).await;
    let mut places = pointers(&found);
    places.sort_unstable();
    assert_eq!(
        places,
        ["/auth/token", "/messages/0/text", "/metadata/0/value"]
    );

    let places = json!([at(&id, "/metadata/0/value", 0)]);
    let done = keep_in_variable(&bench, json!([]), places).await;
    assert_eq!(done["left"], json!([]));
    assert_eq!(done["moved"][0]["places"], 3, "{done}");
    let name = done["moved"][0]["name"].as_str().unwrap();
    let kept = format!("{{{{{name}}}}}");
    let doc = read(&bench, &id).await;
    assert_eq!(doc["auth"]["token"], kept.as_str());
    assert_eq!(doc["metadata"][0]["value"], kept.as_str());
    assert_eq!(doc["messages"][0]["text"], text.replace(&key(), &kept));
    assert_eq!(reveal(&bench, &group, name).await, key().as_str());
}
