//! Cài đặt của một workspace, nhiều cửa sổ, mẫu, và lấy đồ từ nơi khác.

mod support;

use std::{fs, path::Path, process::Command};

use s1post_service::{AppEvent, ErrorCode};
use serde_json::{Value, json};
use support::{Bench, heard, request};

const GREEN: &str = "#2a9957";

#[tokio::test(flavor = "multi_thread")]
async fn settings_live_in_the_file_next_to_what_the_user_wrote() {
    let bench = Bench::new().await;
    let path = bench.root().join("s1post.yaml");
    let text = fs::read_to_string(&path).unwrap() + "nhóm: thanh toán\n";
    fs::write(&path, text).unwrap();
    let mut events = bench.app.events();
    let params = json!({ "name": " Cửa hàng 🚀 ", "description": "# Chào", "environment": "dev" });
    let info = bench.call("workspace.update", params).await;
    assert_eq!(info["name"], "Cửa hàng 🚀");
    assert_eq!(info["environment"], "dev");
    heard(&mut events, |event| {
        matches!(event, AppEvent::WorkspaceChanged)
    })
    .await;
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("nhóm: thanh toán"), "{text}");
    let info = bench
        .call("workspace.update", json!({ "environment": "" }))
        .await;
    assert_eq!(info["environment"], Value::Null);
    assert_eq!(info["description"], "# Chào");
    let error = bench
        .fails("workspace.update", json!({ "name": "  " }))
        .await;
    assert_eq!(error.code, ErrorCode::Invalid);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_can_be_renamed_without_being_opened() {
    let bench = Bench::new().await;
    bench.call("workspace.close", json!({})).await;
    let params = json!({ "id": bench.workspace, "name": "Tên mới" });
    bench.call("workspace.update", params).await;
    let list = bench.call("workspace.list", json!({})).await;
    assert_eq!(list[0]["name"], "Tên mới");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_look_is_for_the_team_or_only_for_this_machine() {
    let bench = Bench::new().await;
    let look = |accent: &str, tint: &str| json!({ "accent": accent, "tint": tint });
    let set = |look: Value, shared: bool| json!({ "look": look, "shared": shared });
    let info = bench
        .call("workspace.setLook", set(look(GREEN, "soft"), true))
        .await;
    assert_eq!(info["sharedLook"], look(GREEN, "soft"));
    let text = fs::read_to_string(bench.root().join("s1post.yaml")).unwrap();
    assert!(text.contains(GREEN), "{text}");

    let info = bench
        .call("workspace.setLook", set(look("#D64592", "none"), false))
        .await;
    assert_eq!(info["ownLook"], look("#d64592", "none"));
    let after = fs::read_to_string(bench.root().join("s1post.yaml")).unwrap();
    assert_eq!(after, text, "màu riêng không vào file chung");
    let list = bench.call("workspace.list", json!({})).await;
    assert_eq!(list[0]["look"], look("#d64592", "none"));

    let info = bench
        .call("workspace.setLook", set(Value::Null, true))
        .await;
    assert_eq!(
        (&info["ownLook"], &info["sharedLook"]),
        (&Value::Null, &Value::Null)
    );
    let error = bench
        .fails("workspace.setLook", set(look("đỏ", "none"), true))
        .await;
    assert_eq!(error.code, ErrorCode::Invalid);
}

#[tokio::test(flavor = "multi_thread")]
async fn windows_share_a_workspace_until_the_last_one_leaves() {
    let bench = Bench::new().await;
    let open = json!({ "path": bench.root() });
    let second = bench.call("workspace.open", open).await;
    assert_eq!(second["id"], json!(bench.workspace));
    bench.call("workspace.close", json!({})).await;
    bench.call("workspace.tree", json!({})).await;
    bench.call("workspace.close", json!({})).await;
    let error = bench.fails("workspace.tree", json!({})).await;
    assert_eq!(error.code, ErrorCode::NoWorkspace);
}

#[tokio::test(flavor = "multi_thread")]
async fn edits_to_the_settings_file_reach_every_window() {
    let bench = Bench::new().await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let mut events = bench.app.events();
    let path = bench.root().join("s1post.yaml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("Kho", "Kho chung")).unwrap();
    heard(&mut events, |event| {
        matches!(event, AppEvent::WorkspaceChanged)
    })
    .await;
    let info = bench.call("workspace.info", json!({})).await;
    assert_eq!(info["name"], "Kho chung");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_template_gives_a_workspace_ready_to_use() {
    let bench = Bench::new().await;
    let path = bench.dir().join("mau");
    let params = json!({ "path": path, "name": "Dự án", "template": "project" });
    let info = bench.call("workspace.create", params).await;
    assert_eq!(info["environment"], "dev");
    let id = info["id"].as_str().unwrap();
    let details = bench.call("workspace.details", json!({ "id": id })).await;
    assert_eq!(details["environments"], 3);
    assert_eq!(details["requests"], 7);
}

#[tokio::test(flavor = "multi_thread")]
async fn items_are_taken_from_another_workspace_without_secrets() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let secret = json!([{ "name": "khoa", "secret": true }]);
    let base = json!({ "kind": "environment", "name": "Gốc", "variables": secret });
    let base = bench.add(None, base).await;
    let real = json!({ "kind": "environment", "name": "Thật", "extends": base });
    let real = bench.add(None, real).await;
    let value = json!({ "scope": base, "name": "khoa", "value": "mật-9", "secret": true });
    bench.call("variables.set", value).await;

    let path = bench.dir().join("khac");
    let params = json!({ "path": path, "name": "Khác" });
    let other = bench.call("workspace.create", params).await;
    let other = other["id"].as_str().unwrap();
    let peek = bench
        .call("workspace.peek", json!({ "path": bench.root() }))
        .await;
    assert_eq!(peek["collections"], json!([shop]));
    let params = json!({ "path": bench.root(), "ids": [real, shop] });
    let taken = bench
        .app
        .call(Some(other), "workspace.take", params.clone())
        .await
        .unwrap();
    assert_eq!(taken["ids"].as_array().unwrap().len(), 3);
    let again = bench.app.call(Some(other), "workspace.take", params).await;
    let again = again.unwrap();
    let tree = bench
        .app
        .call(Some(other), "workspace.tree", json!({}))
        .await;
    let tree = tree.unwrap();
    assert_eq!(tree["collections"].as_array().unwrap().len(), 2);
    // Bản chép thứ hai dựa vào chính môi trường gốc đi cùng nó.
    let copy = again["ids"][1].clone();
    let view = bench
        .app
        .call(Some(other), "item.read", json!({ "id": copy }))
        .await
        .unwrap();
    assert_eq!(view["doc"]["name"], "Thật");
    assert_eq!(view["doc"]["extends"], again["ids"][0]);
    let asked = json!({ "scope": taken["ids"][0], "name": "khoa" });
    let revealed = bench.app.call(Some(other), "variables.reveal", asked).await;
    assert_eq!(revealed.unwrap(), Value::Null);
}

fn git(dir: &Path, words: &[&str]) {
    let who = ["-c", "user.name=An", "-c", "user.email=an@example.test"];
    let mut command = Command::new("git");
    let done = command.arg("-C").arg(dir).args(who).args(words);
    let done = done.output().unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repo_is_cloned_and_its_workspaces_are_found() {
    let bench = Bench::new().await;
    let source = bench.dir().join("nguon");
    fs::create_dir_all(&source).unwrap();
    fs::rename(bench.root(), source.join("api")).unwrap();
    git(&source, &["init", "-q", "-b", "main"]);
    git(&source, &["add", "api"]);
    git(&source, &["commit", "-q", "-m", "đầu"]);

    let to = bench.dir().join("ve/kho");
    let params = json!({ "url": source, "path": to, "job": "j" });
    let cloned = bench.call("workspace.clone", params.clone()).await;
    assert_eq!(cloned["workspaces"], json!([to.join("api")]));
    let left: Vec<_> = fs::read_dir(bench.dir().join("ve")).unwrap().collect();
    assert_eq!(left.len(), 1, "không để lại chỗ tạm");
    let error = bench.fails("workspace.clone", params).await;
    assert!(error.message.contains("đã có file"), "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_clone_leaves_nothing_and_says_why() {
    let bench = Bench::new().await;
    let to = bench.dir().join("ve/kho");
    let params = json!({ "url": bench.dir().join("khong-co"), "path": to, "job": "j" });
    let error = bench.fails("workspace.clone", params).await;
    assert!(
        error.message.contains("không thấy repo"),
        "{}",
        error.message
    );
    assert_eq!(fs::read_dir(bench.dir().join("ve")).unwrap().count(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_clone_can_be_stopped() {
    let bench = Bench::new().await;
    // Server nhận kết nối rồi im lặng, như một mạng rất chậm.
    let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/kho.git", quiet.local_addr().unwrap());
    let to = bench.dir().join("ve/kho");
    let app = bench.app.clone();
    let params = json!({ "url": url, "path": to, "job": "j" });
    let running = tokio::spawn(async move { app.call(None, "workspace.clone", params).await });
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    bench
        .call("workspace.stopClone", json!({ "job": "j" }))
        .await;
    let error = running.await.unwrap().unwrap_err();
    assert!(error.message.contains("đã dừng"), "{}", error.message);
    assert_eq!(fs::read_dir(bench.dir().join("ve")).unwrap().count(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn folders_are_suggested_and_described() {
    let bench = Bench::new().await;
    let path = bench
        .call("workspace.suggest", json!({ "name": "Cửa hàng sách" }))
        .await;
    assert!(path.as_str().unwrap().contains("cua-hang-sach"), "{path}");
    let inside = bench.root().join("chua/co");
    let info = bench
        .call("workspace.inspect", json!({ "path": inside }))
        .await;
    assert_eq!(info["inside"], json!(bench.root()));
    assert_eq!(info["exists"], false);
    let error = bench
        .fails("workspace.inspect", json!({ "path": "tuong/doi" }))
        .await;
    assert_eq!(error.code, ErrorCode::Invalid);
}
