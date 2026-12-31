//! The list of known workspaces: star, archive, locate, move and delete.

use std::{fs, path::Path};

use apivo_service::{AppEvent, ErrorCode};
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

async fn known(bench: &Bench, id: &str) -> Value {
    let list = bench.call("workspace.list", json!({})).await;
    let mut list = list.as_array().unwrap().iter();
    list.find(|it| it["id"] == id).cloned().unwrap_or_default()
}

async fn create(bench: &Bench, path: &Path, name: &str) -> String {
    let params = json!({ "path": path, "name": name });
    let info = bench.call("workspace.create", params).await;
    info["id"].as_str().unwrap().to_owned()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn stars_and_archives_survive_a_restart() {
    let bench = Bench::new().await;
    let id = bench.workspace.clone();
    let mut events = bench.app.events();
    let params = json!({ "id": id, "starred": true });
    bench.call("workspace.star", params).await;
    heard(&mut events, |event| {
        matches!(event, AppEvent::WorkspacesChanged)
    })
    .await;
    let params = json!({ "id": id, "archived": true });
    bench.call("workspace.archive", params).await;
    let bench = bench.restart().await;
    let row = known(&bench, &id).await;
    assert_eq!(
        (&row["starred"], &row["presence"]),
        (&json!(true), &json!("ready"))
    );
    assert!(row["archivedAt"].is_number(), "{row}");
    assert!(bench.root().join("apivo.yaml").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn details_count_what_is_inside_and_what_git_has_not_committed() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let folder = bench
        .add(Some(&shop), json!({ "kind": "folder", "name": "Đơn" }))
        .await;
    bench
        .add(Some(&folder), request("Xem", "http://a.test"))
        .await;
    bench
        .add(Some(&shop), request("Tạo", "http://a.test"))
        .await;
    let details = bench
        .call("workspace.details", json!({ "id": bench.workspace }))
        .await;
    assert_eq!(details["collections"], 1);
    assert_eq!(details["requests"], 2);
    assert_eq!(details["environments"], 0);
    assert_eq!(details["changes"], Value::Null);
    assert!(details["size"].as_u64().unwrap() > 100);

    let init = std::process::Command::new("git")
        .args(["init", "-q", "-b", "nhánh/thử"])
        .arg(bench.root())
        .status();
    assert!(init.unwrap().success());
    fs::write(bench.root().join("ngoai.txt"), "không phải của app").unwrap();
    let details = bench
        .call("workspace.details", json!({ "id": bench.workspace }))
        .await;
    assert_eq!(
        details["changes"], 5,
        "only the workspace's files are counted"
    );
    fs::write(bench.root().join(".apivo-scan"), "").unwrap();
    let details = bench
        .call("workspace.details", json!({ "id": bench.workspace }))
        .await;
    assert_eq!(details["changes"], 6, "the ignore list also goes to Git");
    let row = known(&bench, &bench.workspace).await;
    assert_eq!(row["branch"], "nhánh/thử");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copied_folder_has_its_own_private_data() {
    let bench = Bench::new().await;
    let id = bench
        .add(
            None,
            json!({ "kind": "environment", "name": "Thật",
                    "variables": [{ "name": "khoa", "secret": true }] }),
        )
        .await;
    let secret = json!({ "scope": id, "name": "khoa", "value": "mật-1", "secret": true });
    bench.call("variables.set", secret).await;
    let copied = bench.dir().join("ban-chep");
    copy(&bench.root(), &copied);

    let info = bench
        .call("workspace.open", json!({ "path": copied }))
        .await;
    let other = info["id"].as_str().unwrap().to_owned();
    assert_ne!(other, bench.workspace);
    let asked = json!({ "scope": id, "name": "khoa" });
    let theirs = bench
        .app
        .call(Some(&other), "variables.reveal", asked.clone())
        .await
        .unwrap();
    assert_eq!(theirs, Value::Null);
    assert_eq!(bench.call("variables.reveal", asked).await, "mật-1");
    // Reopening is still the same one, not a new row in the list.
    let again = bench
        .call("workspace.open", json!({ "path": copied }))
        .await;
    assert_eq!(again["id"], info["id"]);
    let list = bench.call("workspace.list", json!({})).await;
    assert_eq!(list.as_array().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forgotten_workspace_comes_back_as_it_was() {
    let bench = Bench::new().await;
    let id = bench.workspace.clone();
    let star = json!({ "id": id, "starred": true });
    bench.call("workspace.star", star).await;
    let forget = |forgotten: bool| json!({ "id": id, "forgotten": forgotten });
    bench.call("workspace.forget", forget(true)).await;
    let list = bench.call("workspace.list", json!({})).await;
    assert_eq!(list, json!([]));

    // Another window may still have it open, so settings there must be kept.
    let look = json!({ "accent": "#0f7f80", "tint": "soft" });
    let params = json!({ "look": look, "shared": false });
    let info = bench.call("workspace.setLook", params).await;
    assert_eq!(info["ownLook"], look);
    bench
        .call("workspace.update", json!({ "name": "Tên mới" }))
        .await;

    let open = json!({ "path": bench.root() });
    assert_eq!(bench.call("workspace.open", open).await["id"], json!(id));
    let row = known(&bench, &id).await;
    assert_eq!((&row["starred"], &row["look"]), (&json!(true), &look));
    bench.call("workspace.forget", forget(true)).await;
    bench.call("workspace.forget", forget(false)).await;
    assert_eq!(known(&bench, &id).await["name"], "Tên mới");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unreadable_manifest_is_not_a_missing_folder() {
    let bench = Bench::new().await;
    let path = bench.root().join("apivo.yaml");
    let good = fs::read_to_string(&path).unwrap();
    let copied = bench.dir().join("ban-chep");
    copy(&bench.root(), &copied);
    fs::write(&path, format!("<<<<<<< HEAD\n{good}=======\n")).unwrap();

    let row = known(&bench, &bench.workspace).await;
    assert_eq!(row["presence"], "broken");
    assert!(
        row["problem"].as_str().unwrap().contains("apivo.yaml"),
        "{row}"
    );
    let ask = json!({ "id": bench.workspace });
    let error = bench.fails("workspace.removal", ask).await;
    assert!(error.message.contains("apivo.yaml"), "{}", error.message);
    // The copy must not receive the drafts and secret values of the original whose file broke.
    let open = json!({ "path": copied });
    let other = bench.call("workspace.open", open).await;
    assert_ne!(other["id"], json!(bench.workspace));

    fs::write(&path, good).unwrap();
    assert_eq!(known(&bench, &bench.workspace).await["presence"], "ready");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_taken_away_is_reported_and_never_recreated() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let mut events = bench.app.events();
    let away = bench.dir().join("cho khac");
    fs::rename(bench.root(), &away).unwrap();

    let doc = request("Thêm", "http://a.test");
    let params = json!({ "doc": doc, "place": { "parent": shop } });
    let error = bench.fails("item.create", params).await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(
        error.message.contains("cannot find the folder"),
        "{}",
        error.message
    );
    assert!(!bench.root().exists());
    heard(&mut events, |event| {
        matches!(event, AppEvent::WorkspaceLost)
    })
    .await;
    let row = known(&bench, &bench.workspace).await;
    assert_eq!(
        (&row["presence"], &row["name"]),
        (&json!("missing"), &json!("Kho"))
    );

    // Picking the parent directory still finds it.
    let params = json!({ "id": bench.workspace, "path": bench.dir() });
    let found = bench.call("workspace.locate", params).await;
    assert_eq!(found, json!(away));
    let moved = heard(&mut events, |event| {
        matches!(event, AppEvent::WorkspaceMoved { .. })
    })
    .await;
    assert!(matches!(moved, AppEvent::WorkspaceMoved { path } if Path::new(&path) == away));
    assert_eq!(bench.node(&shop).await["name"], "Cửa hàng");
    assert_eq!(known(&bench, &bench.workspace).await["presence"], "ready");
}

#[tokio::test(flavor = "multi_thread")]
async fn another_workspace_is_not_taken_for_the_lost_one() {
    let bench = Bench::new().await;
    let other = bench.dir().join("khac");
    create(&bench, &other, "Khác").await;
    fs::rename(bench.root(), bench.dir().join("may-nay/dau-do")).unwrap();
    let params = json!({ "id": bench.workspace, "path": other });
    let error = bench.fails("workspace.locate", params).await;
    assert!(error.message.contains("Khác"), "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_keeps_private_data_and_refuses_unsafe_places() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let to = |path: &Path| json!({ "id": bench.workspace, "path": path });
    let full = bench.data_dir();
    let error = bench.fails("workspace.move", to(&full)).await;
    assert!(
        error.message.contains("already has files"),
        "{}",
        error.message
    );
    let inside = bench.root().join("trong/nua");
    let error = bench.fails("workspace.move", to(&inside)).await;
    assert!(error.message.contains("into itself"), "{}", error.message);
    assert!(!bench.root().join("trong").exists());

    let mut events = bench.app.events();
    let new = bench.dir().join("chỗ mới/kho");
    bench.call("workspace.move", to(&new)).await;
    heard(&mut events, |event| {
        matches!(event, AppEvent::WorkspaceMoved { .. })
    })
    .await;
    assert!(!bench.root().exists());
    assert_eq!(bench.node(&shop).await["name"], "Cửa hàng");
    let row = known(&bench, &bench.workspace).await;
    assert_eq!(row["path"], json!(new));
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_says_what_goes_and_puts_the_folder_in_the_trash() {
    let bench = Bench::new().await;
    let id = bench
        .add(None, json!({ "kind": "environment", "name": "Thật" }))
        .await;
    let secret = json!({ "scope": id, "name": "khoa", "value": "mật", "secret": true });
    bench.call("variables.set", secret).await;
    let gone = bench
        .add(None, json!({ "kind": "collection", "name": "Bỏ" }))
        .await;
    bench.call("item.remove", json!({ "ids": [gone] })).await;

    fs::write(bench.root().join("README.md"), "# Ghi chú").unwrap();
    let ask = json!({ "id": bench.workspace });
    let plan = bench.call("workspace.removal", ask).await;
    assert_eq!(plan["companions"], json!(["README.md"]));
    assert_eq!(plan["data"]["secrets"], 1);
    assert_eq!(plan["data"]["trash"], 1);
    assert_eq!(plan["others"], json!([]));
    assert_eq!(plan["onlyEntries"], Value::Null);
    assert_eq!(plan["canTrash"], true);

    let mut events = bench.app.events();
    let params = json!({ "id": bench.workspace, "whole": true });
    bench.call("workspace.remove", params).await;
    heard(&mut events, |event| {
        matches!(event, AppEvent::WorkspaceRemoved)
    })
    .await;
    // What was deleted in this workspace goes too.
    heard(&mut events, |event| matches!(event, AppEvent::TrashChanged)).await;
    assert!(!bench.root().exists());
    let bin = fs::read_dir(bench.dir().join("thung-rac")).unwrap().next();
    assert!(bin.unwrap().unwrap().path().join("kho/apivo.yaml").exists());
    let list = bench.call("workspace.list", json!({})).await;
    assert_eq!(list, json!([]));
    let kept = bench.data_dir().join("trash").join(&bench.workspace);
    assert!(!kept.exists());
    let error = bench.fails("workspace.tree", json!({})).await;
    assert_eq!(error.code, ErrorCode::NoWorkspace);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_apps_files_are_removed_from_a_code_repo() {
    let bench = Bench::new().await;
    let root = bench.root();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(root.join(".apivo-scan"), "").unwrap();
    bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let ask = json!({ "id": bench.workspace });
    let plan = bench.call("workspace.removal", ask).await;
    let own = json!(["apivo.yaml", "collections", ".apivo-scan"]);
    assert_eq!(plan["entries"], own);
    assert_eq!(plan["others"], json!(["src"]));
    let whole = json!({ "id": bench.workspace, "whole": true });
    let error = bench.fails("workspace.remove", whole).await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(root.join("apivo.yaml").exists());

    let part = json!({ "id": bench.workspace, "whole": false });
    bench.call("workspace.remove", part).await;
    assert!(root.join("src/main.rs").exists() && root.join(".git").exists());
    assert!(!root.join("apivo.yaml").exists() && !root.join("collections").exists());
    assert!(!root.join(".apivo-scan").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_holding_another_workspace_is_never_removed_whole() {
    let bench = Bench::new().await;
    create(&bench, &bench.root().join("con"), "Bên trong").await;
    let ask = json!({ "id": bench.workspace });
    let plan = bench.call("workspace.removal", ask).await;
    let reason = plan["onlyEntries"].as_str().unwrap();
    assert!(reason.contains("Bên trong"), "{reason}");
}

/// Someone else may have written the file a workspace's ID stands in.
#[tokio::test(flavor = "multi_thread")]
async fn removing_a_workspace_deletes_nothing_its_id_points_at() {
    let bench = Bench::new().await;
    let mine = bench.dir().join("photos");
    fs::create_dir_all(&mine).unwrap();
    fs::write(mine.join("one.jpg"), "mine").unwrap();
    let received = bench.dir().join("received");
    let open = json!({ "path": received });
    for id in [mine.display().to_string(), "../../photos".to_owned()] {
        fs::create_dir_all(&received).unwrap();
        fs::write(
            received.join("apivo.yaml"),
            format!("apivo: 1\nid: {id}\nname: Shop\n"),
        )
        .unwrap();
        let info = bench.call("workspace.open", open.clone()).await;
        let whole = json!({ "id": info["id"], "whole": true });
        bench.call("workspace.remove", whole).await;
        assert!(!received.exists());
        assert!(mine.join("one.jpg").exists(), "{id}");
    }
}
