//! Reused file names, nested directories and other ways a commit or discard could hit the wrong
//! file.

use std::fs;

use serde_json::{Value, json};

use crate::{git::Kit, support::request};

fn changes(status: &Value) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = status["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            let text = |key: &str| change[key].as_str().unwrap().to_owned();
            (text("name"), text("action"))
        })
        .collect();
    found.sort();
    found
}

async fn trashed(kit: &Kit) -> Vec<String> {
    let trash = kit.bench.call("trash.list", json!({})).await;
    let names = trash.as_array().unwrap().iter();
    names
        .map(|one| one["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The committed "Tạo đơn 🛒" is renamed, then another request takes exactly its old name and file
/// name.
async fn reused_name(kit: &Kit) -> (String, String, String) {
    let (collection, item) = kit.committed().await;
    kit.bench
        .call("item.rename", json!({ "id": item, "name": "Đặt hàng" }))
        .await;
    let newcomer = kit
        .bench
        .add(Some(&collection), request("Tạo đơn 🛒", "https://moi.test"))
        .await;
    (collection, item, newcomer)
}

#[tokio::test]
async fn discarding_a_rename_never_overwrites_the_request_that_took_the_old_name() {
    let kit = Kit::new().await;
    let (_, item, newcomer) = reused_name(&kit).await;
    let refused = kit
        .bench
        .fails("git.discard", json!({ "keys": [item] }))
        .await;
    assert!(refused.message.contains("Tạo đơn"), "{refused}");
    assert_eq!(kit.doc(&newcomer).await["url"], "https://moi.test");
    assert_eq!(kit.doc(&item).await["name"], "Đặt hàng");

    kit.bench
        .call("git.discard", json!({ "keys": [item, newcomer] }))
        .await;
    assert_eq!(kit.doc(&item).await["name"], "Tạo đơn 🛒");
    assert_eq!(kit.status().await["changes"], json!([]));
    let mut trash = trashed(&kit).await;
    trash.sort();
    assert_eq!(trash, ["Tạo đơn 🛒", "Đặt hàng (discarded copy)"]);
}

#[tokio::test]
async fn a_commit_takes_along_the_request_that_took_the_old_name() {
    let kit = Kit::new().await;
    let (_, item, newcomer) = reused_name(&kit).await;
    let done = kit
        .bench
        .call(
            "git.commit",
            json!({ "keys": [item], "message": "Đổi tên" }),
        )
        .await;
    // The old file name is now the other request's, so splitting them would commit half of each
    // file.
    assert_eq!(done["items"], 2);
    assert_eq!(kit.status().await["changes"], json!([]));
    assert_eq!(kit.doc(&newcomer).await["url"], "https://moi.test");
}

#[tokio::test]
async fn two_requests_that_swapped_names_can_both_be_discarded_without_losing_edits() {
    let kit = Kit::new().await;
    let (collection, first) = kit.committed().await;
    let second = kit
        .bench
        .add(Some(&collection), request("Xóa đơn", "https://hai.test"))
        .await;
    kit.commit("Thêm").await;
    for (id, name) in [
        (&first, "Tạm"),
        (&second, "Tạo đơn 🛒"),
        (&first, "Xóa đơn"),
    ] {
        kit.bench
            .call("item.rename", json!({ "id": id, "name": name }))
            .await;
    }
    kit.change(&second, |doc| doc["url"] = "https://sua.test".into())
        .await;
    let refused = kit
        .bench
        .fails("git.discard", json!({ "keys": [first] }))
        .await;
    assert!(refused.message.contains("Tạo đơn"), "{refused}");
    let done = kit
        .bench
        .call("git.discard", json!({ "keys": [first, second] }))
        .await;
    assert_eq!(done["trashed"], 2);
    assert_eq!(kit.doc(&first).await["name"], "Tạo đơn 🛒");
    assert_eq!(kit.doc(&second).await["name"], "Xóa đơn");
    assert_eq!(kit.doc(&second).await["url"], "https://hai.test");
    assert_eq!(kit.status().await["changes"], json!([]));
}

#[tokio::test]
async fn discarding_a_folder_moved_into_a_new_one_brings_its_content_back() {
    let kit = Kit::new().await;
    let (collection, _) = kit.committed().await;
    let folder = |name: &str| json!({ "kind": "folder", "name": name });
    let store = kit.bench.add(Some(&collection), folder("Kho")).await;
    let child = kit
        .bench
        .add(Some(&store), request("Tồn kho", "https://a.test"))
        .await;
    kit.commit("Thêm kho").await;
    let new = kit.bench.add(Some(&collection), folder("Mới")).await;
    kit.bench
        .call(
            "item.move",
            json!({ "ids": [store], "place": { "parent": new } }),
        )
        .await;
    kit.change(&child, |doc| doc["url"] = "https://dang-sua.test".into())
        .await;
    kit.bench
        .call("git.discard", json!({ "keys": [new, store] }))
        .await;
    assert_eq!(kit.bench.node(&child).await["parent"], store.as_str());
    assert_eq!(kit.doc(&child).await["url"], "https://dang-sua.test");
    assert_eq!(
        changes(&kit.status().await),
        [("Tồn kho".to_owned(), "changed".to_owned())]
    );
}

#[tokio::test]
async fn discarding_a_folder_rename_keeps_what_was_added_inside_meanwhile() {
    let kit = Kit::new().await;
    let (collection, _) = kit.committed().await;
    let folder = |name: &str| json!({ "kind": "folder", "name": name });
    let store = kit.bench.add(Some(&collection), folder("Kho")).await;
    let old = kit
        .bench
        .add(Some(&store), request("Tồn kho", "https://a.test"))
        .await;
    kit.commit("Thêm kho").await;
    let rename = |id: &str, name: &str| {
        kit.bench
            .call("item.rename", json!({ "id": id, "name": name }))
    };
    rename(&store, "Nhà kho").await;
    rename(&old, "Còn hàng").await;
    // Take back exactly the file name the other request will return to.
    let new = kit
        .bench
        .add(Some(&store), request("Tồn kho", "https://moi.test"))
        .await;
    let inner = kit.bench.add(Some(&store), folder("Trong")).await;
    let deep = kit
        .bench
        .add(Some(&inner), request("Sâu", "https://sau.test"))
        .await;
    kit.bench
        .call("git.discard", json!({ "keys": [store, old] }))
        .await;
    assert_eq!(kit.bench.node(&store).await["name"], "Kho");
    assert_eq!(kit.doc(&old).await["name"], "Tồn kho");
    for (id, parent, url) in [
        (&new, &store, "https://moi.test"),
        (&deep, &inner, "https://sau.test"),
    ] {
        assert_eq!(kit.bench.node(id).await["parent"], parent.as_str());
        assert_eq!(kit.doc(id).await["url"], url);
    }
    assert_eq!(kit.bench.node(&inner).await["parent"], store.as_str());
}

#[tokio::test]
async fn discarding_leaves_no_trace_of_the_copy_in_the_history() {
    let kit = Kit::new().await;
    let (_, item) = kit.committed().await;
    kit.change(&item, |doc| doc["url"] = "https://moi.test".into())
        .await;
    kit.bench
        .call("git.discard", json!({ "keys": [item] }))
        .await;
    let activity = kit.bench.call("change.activity", json!({})).await;
    assert!(
        !activity.to_string().contains("discarded copy"),
        "{activity:#}"
    );
}

#[tokio::test]
async fn discarded_global_variables_can_be_taken_back_from_the_history() {
    let kit = Kit::new().await;
    kit.committed().await;
    let host = |value: &str| json!([{ "name": "host", "value": value }]);
    let id = "globals";
    kit.change(id, |doc| doc["variables"] = host("cu.test"))
        .await;
    kit.commit("Biến toàn cục").await;
    kit.change(id, |doc| doc["variables"] = host("moi.test"))
        .await;
    kit.bench.call("git.discard", json!({ "keys": [id] })).await;
    assert_eq!(kit.doc(id).await["variables"][0]["value"], "cu.test");

    let versions = kit.bench.call("change.list", json!({ "id": id })).await;
    let mut taken = false;
    for version in versions.as_array().unwrap() {
        let reference = &version["reference"];
        let shown = json!({ "item": id, "reference": reference, "reveal": false });
        let shown = kit.bench.call("change.show", shown).await;
        if shown["after"]
            .as_str()
            .unwrap_or_default()
            .contains("moi.test")
        {
            let params = json!({ "item": id, "reference": reference });
            kit.bench.call("change.restore", params).await;
            taken = true;
            break;
        }
    }
    assert!(taken, "{versions:#}");
    assert_eq!(kit.doc(id).await["variables"][0]["value"], "moi.test");
}

#[tokio::test]
async fn a_file_that_just_broke_is_told_apart_from_one_that_was_repaired() {
    let kit = Kit::new().await;
    let (_, item) = kit.committed().await;
    let path = kit.bench.call("file.locate", json!({ "id": item })).await;
    let full = kit.bench.root().join(path["path"].as_str().unwrap());
    let good = fs::read_to_string(&full).unwrap();
    let state = async || {
        kit.bench.call("workspace.reload", json!({})).await;
        let change = kit.status().await["changes"][0].clone();
        (change["broken"].clone(), change["unreadable"].clone())
    };
    fs::write(&full, "name: [\n").unwrap();
    assert_eq!(state().await, (json!(true), json!(true)));
    let changes = kit.status().await["changes"].clone();
    assert_eq!(changes.as_array().unwrap().len(), 1, "{changes:#}");
    assert_eq!(changes[0]["key"], item.as_str());
    assert_eq!(changes[0]["name"], "Tạo đơn 🛒");
    kit.git(&["commit", "-qam", "Hỏng"]);
    fs::write(&full, good).unwrap();
    assert_eq!(state().await, (json!(true), json!(false)));
}

#[tokio::test]
async fn a_file_that_holds_keys_is_not_shown_and_other_text_is_covered() {
    let kit = Kit::new().await;
    kit.committed().await;
    let root = kit.bench.root();
    fs::write(root.join(".gitignore"), "x\n").unwrap();
    fs::write(root.join(".env"), "KHOA=khong-duoc-hien\n").unwrap();
    fs::write(
        root.join("cau-hinh.json"),
        "{\"password\": \"sieu-bi-mat-1\"}\n",
    )
    .unwrap();
    let refused = kit
        .bench
        .fails("git.diff", json!({ "key": ".env", "reveal": false }))
        .await;
    assert!(!refused.message.contains("khong-duoc-hien"), "{refused}");
    let shown = |reveal: bool| {
        let params = json!({ "key": "cau-hinh.json", "reveal": reveal });
        kit.bench.call("git.diff", params)
    };
    let covered = shown(false).await;
    assert!(!covered.to_string().contains("sieu-bi-mat-1"), "{covered}");
    assert_eq!(covered["hidden"], true);
    let open = shown(true).await;
    assert!(open.to_string().contains("sieu-bi-mat-1"), "{open}");
}

#[tokio::test]
async fn a_very_large_first_commit_goes_through() {
    let kit = Kit::new().await;
    kit.bench.call("git.init", json!({})).await;
    let long = "x".repeat(60);
    let home = kit
        .bench
        .root()
        .join(format!("collections/{long}/{long}/{long}"));
    fs::create_dir_all(&home).unwrap();
    fs::write(
        kit.bench
            .root()
            .join(format!("collections/{long}/collection.yaml")),
        "id: goc\nname: Rất lớn\n",
    )
    .unwrap();
    for (dir, id) in [(home.parent().unwrap(), "f1"), (&*home, "f2")] {
        fs::write(dir.join("folder.yaml"), format!("id: {id}\nname: {id}\n")).unwrap();
    }
    for index in 0..5000 {
        fs::write(
            home.join(format!("{index}-{long}.yaml")),
            format!("id: r{index}\nname: Đơn {index}\nmethod: GET\nurl: https://a.test/{index}\n"),
        )
        .unwrap();
    }
    kit.bench.call("workspace.reload", json!({})).await;
    let start = std::time::Instant::now();
    kit.commit("Tất cả").await;
    eprintln!("commit {:?}", start.elapsed());
    let start = std::time::Instant::now();
    assert_eq!(kit.status().await["changes"], json!([]));
    eprintln!("status {:?}", start.elapsed());
    let start = std::time::Instant::now();
    kit.bench.call("change.activity", json!({})).await;
    eprintln!("activity {:?}", start.elapsed());
}
