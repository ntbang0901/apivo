use std::fs;

use s1post_service::{AppEvent, ErrorCode};
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

async fn shop(bench: &Bench) -> String {
    let doc = json!({ "kind": "collection", "name": "Cửa hàng" });
    bench.add(None, doc).await
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_over_a_file_changed_elsewhere_is_a_conflict() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let view = bench.call("item.read", json!({ "id": id })).await;
    let path = view["path"].as_str().unwrap();
    let text = fs::read_to_string(path).unwrap();
    fs::write(path, text.replace("http://a.test", "http://b.test")).unwrap();

    let mine = request("Xem", "http://c.test");
    let params = json!({ "id": id, "doc": mine, "revision": view["revision"] });
    let error = bench.fails("item.save", params).await;
    assert_eq!(error.code, ErrorCode::Conflict);
    assert!(fs::read_to_string(path).unwrap().contains("http://b.test"));

    let params = json!({ "id": id, "doc": mine });
    let saved = bench.call("item.save", params).await;
    let view = bench.call("item.read", json!({ "id": id })).await;
    assert_eq!(view["doc"]["url"], "http://c.test");
    assert_eq!(view["revision"], saved["revision"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_item_comes_back_to_the_same_place() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let mut ids = vec![];
    for name in ["Một", "Hai", "Ba"] {
        let doc = request(name, "http://a.test");
        ids.push(bench.add(Some(&shop), doc).await);
    }
    let removed = bench.call("item.remove", json!({ "ids": [ids[1]] })).await;
    let children = &bench.node(&shop).await["children"];
    assert_eq!(children, &json!([ids[0], ids[2]]));
    let trash = bench.call("trash.list", json!({})).await;
    assert_eq!(trash[0]["name"], "Hai");
    assert_eq!(trash[0]["kind"], "request");

    let bench = bench.restart().await;
    let back = bench
        .call("trash.restore", json!({ "id": removed["trash"][0] }))
        .await;
    assert_eq!(back["id"], json!(ids[1]));
    assert_eq!(bench.node(&shop).await["children"], json!(ids));
    assert_eq!(bench.call("trash.list", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_item_whose_folder_is_gone_can_be_restored_elsewhere() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let folder = bench
        .add(Some(&shop), json!({ "kind": "folder", "name": "Đơn" }))
        .await;
    let id = bench
        .add(Some(&folder), request("Xem", "http://a.test"))
        .await;
    let removed = bench.call("item.remove", json!({ "ids": [id] })).await;
    bench.call("item.remove", json!({ "ids": [folder] })).await;
    let trash = &removed["trash"][0];
    let error = bench.fails("trash.restore", json!({ "id": trash })).await;
    assert_eq!(error.code, ErrorCode::Refused);
    let params = json!({ "id": trash, "place": { "parent": shop } });
    let back = bench.call("trash.restore", params).await;
    assert_eq!(bench.node(&shop).await["children"], json!([back["id"]]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_and_its_own_content_can_be_removed_together() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let folder = bench
        .add(Some(&shop), json!({ "kind": "folder", "name": "Đơn" }))
        .await;
    let id = bench
        .add(Some(&folder), request("Xem", "http://a.test"))
        .await;
    let removed = bench
        .call("item.remove", json!({ "ids": [folder, id] }))
        .await;
    assert_eq!(removed["trash"].as_array().unwrap().len(), 1);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn what_was_removed_before_an_error_can_still_be_restored() {
    use std::{os::unix::fs::PermissionsExt, path::Path};

    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let mut folders = vec![];
    for name in ["Mở", "Khóa"] {
        let doc = json!({ "kind": "folder", "name": name });
        let folder = bench.add(Some(&shop), doc).await;
        let doc = request("Xem", "http://a.test");
        folders.push(bench.add(Some(&folder), doc).await);
    }
    let view = bench.call("item.read", json!({ "id": folders[1] })).await;
    let locked = Path::new(view["path"].as_str().unwrap()).parent().unwrap();
    let mode = |mode| fs::set_permissions(locked, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let result = bench.fails("item.remove", json!({ "ids": folders })).await;
    mode(0o755);
    assert_ne!(result.code, ErrorCode::Internal, "{}", result.message);
    let trash = bench.call("trash.list", json!({})).await;
    assert_eq!(trash.as_array().unwrap().len(), 1);
    assert!(!bench.node(&folders[1]).await.is_null());
}

#[tokio::test(flavor = "multi_thread")]
async fn purged_items_are_gone_from_the_disk() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let removed = bench.call("item.remove", json!({ "ids": [shop] })).await;
    let trash = bench.data_dir().join("trash").join(&bench.workspace);
    assert_eq!(fs::read_dir(&trash).unwrap().count(), 1);
    let params = json!({ "ids": removed["trash"] });
    bench.call("trash.purge", params.clone()).await;
    assert_eq!(fs::read_dir(&trash).unwrap().count(), 0);
    let error = bench.fails("trash.purge", params).await;
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_gets_a_name_that_is_still_free() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let mut names = vec![];
    for _ in 0..2 {
        let copy = bench.call("item.duplicate", json!({ "id": id })).await;
        let node = bench.node(copy["id"].as_str().unwrap()).await;
        names.push(node["name"].clone());
    }
    assert_eq!(names, ["Xem (bản sao)", "Xem (bản sao 2)"]);

    let unnamed = bench.add(Some(&shop), request("", "http://a.test")).await;
    let copy = bench.call("item.duplicate", json!({ "id": unnamed })).await;
    let node = bench.node(copy["id"].as_str().unwrap()).await;
    assert_eq!(node["name"], "(bản sao)");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_takes_what_is_typed_but_not_yet_saved() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let folder = bench
        .add(Some(&shop), json!({ "kind": "folder", "name": "Đơn" }))
        .await;
    let inner = bench
        .add(Some(&folder), request("Xem", "http://a.test/cũ"))
        .await;
    let mut typed = request("Xem đơn", "http://a.test/mới");
    let drafts = json!([{ "id": inner, "doc": typed }]);

    let params = json!({ "id": inner, "drafts": drafts });
    let copy = bench.call("item.duplicate", params).await;
    let copy = copy["id"].as_str().unwrap();
    let doc = bench.call("item.read", json!({ "id": copy })).await["doc"].clone();
    assert_eq!(doc["name"], "Xem đơn (bản sao)");
    assert_eq!(doc["url"], "http://a.test/mới");

    // Nằm trong folder được nhân bản cũng vậy, và tên đã đổi mà chưa lưu vẫn là tên của nó.
    typed["name"] = json!("Xem lại");
    let drafts = json!([{ "id": inner, "doc": typed }]);
    let params = json!({ "id": folder, "drafts": drafts });
    let copy = bench.call("item.duplicate", params).await;
    let node = bench.node(copy["id"].as_str().unwrap()).await;
    let child = node["children"][0].as_str().unwrap();
    let doc = bench.call("item.read", json!({ "id": child })).await["doc"].clone();
    assert_eq!((&doc["name"], &doc["url"]), (&typed["name"], &typed["url"]));

    let original = bench.call("item.read", json!({ "id": inner })).await;
    assert_eq!(original["doc"]["url"], "http://a.test/cũ");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_whole_folder_can_be_copied_and_pasted() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let folder = bench
        .add(Some(&shop), json!({ "kind": "folder", "name": "Đơn" }))
        .await;
    bench
        .add(Some(&folder), request("Xem", "http://a.test"))
        .await;
    let copied = bench.call("item.tree", json!({ "id": folder })).await;
    let other = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let params = json!({ "tree": copied, "place": { "parent": other } });
    let pasted = bench.call("item.insert", params).await;
    let node = bench.node(pasted["id"].as_str().unwrap()).await;
    assert_eq!(node["parent"], json!(other));
    assert_ne!(node["id"], json!(folder));
    let inside = node["children"][0].as_str().unwrap();
    assert_eq!(bench.node(inside).await["name"], "Xem");
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_keeps_everything_else() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let saved = bench
        .call("item.rename", json!({ "id": id, "name": " Xem đơn " }))
        .await;
    let view = bench.call("item.read", json!({ "id": id })).await;
    assert_eq!(view["doc"]["name"], "Xem đơn");
    assert_eq!(view["doc"]["url"], "http://a.test");
    assert_eq!(view["revision"], saved["revision"]);
    assert_eq!(view["ancestors"], json!([shop]));
}

#[tokio::test(flavor = "multi_thread")]
async fn unsaved_edits_survive_a_restart() {
    let bench = Bench::new().await;
    let draft = json!({ "doc": { "url": "http://nhap.test" } });
    let params = json!({ "id": "t1", "draft": draft });
    let mut events = bench.app.events();
    bench.call("draft.save", params).await;
    heard(
        &mut events,
        |event| matches!(event, AppEvent::DraftChanged { id, .. } if id == "t1"),
    )
    .await;
    let read = bench.call("draft.read", json!({ "id": "t1" })).await;
    assert_eq!(read, draft);
    let bench = bench.restart().await;
    let drafts = bench.call("draft.list", json!({})).await;
    assert_eq!(drafts, json!({ "t1": draft }));
    bench.call("draft.remove", json!({ "id": "t1" })).await;
    assert_eq!(bench.call("draft.list", json!({})).await, json!({}));
}

#[tokio::test(flavor = "multi_thread")]
async fn window_state_is_kept_per_workspace_and_per_app() {
    let bench = Bench::new().await;
    let set =
        |key: &str, value: Value, app: bool| json!({ "key": key, "value": value, "app": app });
    bench
        .call("state.set", set("tabs", json!([1]), false))
        .await;
    bench.call("state.set", set("size", json!(9), true)).await;
    let bench = bench.restart().await;
    let states = bench.call("state.all", json!({})).await;
    assert_eq!(
        states,
        json!({ "app": { "size": 9 }, "workspace": { "tabs": [1] } })
    );
    bench.call("state.set", json!({ "key": "tabs" })).await;
    let states = bench.call("state.all", json!({})).await;
    assert_eq!(states["workspace"], json!({}));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_request_receives_from_above_is_told_level_by_level() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "collection",
        "name": "Cửa hàng",
        "auth": { "type": "bearer", "token": "{{t}}" },
        "headers": [{ "name": "X-Kho", "value": "1" }],
        "settings": { "verifyTls": false },
    });
    let shop = bench.add(None, doc).await;
    let doc = json!({
        "kind": "folder",
        "name": "Đơn",
        "scripts": { "beforeRequest": "pm.variables.set('a', 1)" },
    });
    let orders = bench.add(Some(&shop), doc).await;

    let levels = bench.call("item.lineage", json!({ "id": orders })).await;
    let [folder, collection] = levels.as_array().unwrap().as_slice() else {
        panic!("phải có hai cấp: {levels}");
    };
    assert_eq!(folder["id"], json!(orders));
    assert_eq!(folder["kind"], "folder");
    assert_eq!(folder["auth"], Value::Null);
    assert_eq!(
        folder["scripts"]["beforeRequest"],
        "pm.variables.set('a', 1)"
    );
    assert_eq!(collection["name"], "Cửa hàng");
    assert_eq!(collection["auth"]["type"], "bearer");
    assert_eq!(collection["headers"][0]["name"], "X-Kho");
    assert_eq!(collection["settings"]["verifyTls"], false);

    let error = bench
        .fails("item.lineage", json!({ "id": "khong-co" }))
        .await;
    assert_eq!(error.code, ErrorCode::NotFound);
}

/// Hai collection, request nằm ở `Cửa hàng` và dùng biến của nó.
async fn shop_and_store(bench: &Bench) -> (String, String, String) {
    let doc = json!({ "kind": "collection", "name": "Cửa hàng", "variables": [
        { "name": "goc", "value": "{{may}}/api" },
        { "name": "may", "value": "http://chung.test" },
        { "name": "khoa", "secret": true },
        { "name": "so", "value": "1" },
        { "name": "thua", "value": "2" },
    ]});
    let shop = bench.add(None, doc).await;
    let doc = json!({ "kind": "collection", "name": "Kho", "variables": [{ "name": "so", "value": "9" }] });
    let store = bench.add(None, doc).await;
    for (name, value, secret) in [
        ("may", "http://rieng.test", false),
        ("khoa", "bi-mat", true),
    ] {
        let params = json!({ "scope": shop, "name": name, "value": value, "secret": secret });
        bench.call("variables.set", params).await;
    }
    let doc = request("Xem", "{{goc}}/{{so}}?k={{khoa}}");
    let id = bench.add(Some(&shop), doc).await;
    (shop, store, id)
}

async fn declared(bench: &Bench, id: &str) -> Vec<String> {
    let view = bench.call("item.read", json!({ "id": id })).await;
    let variables = view["doc"]["variables"].as_array().cloned();
    let names = variables.unwrap_or_default().into_iter();
    names
        .map(|one| one["name"].as_str().unwrap().into())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_to_another_collection_names_the_variables_it_would_lose() {
    let bench = Bench::new().await;
    let (shop, store, id) = shop_and_store(&bench).await;
    let needs = bench
        .call("item.needs", json!({ "ids": [id], "into": store }))
        .await;
    let left = json!([{ "name": "Cửa hàng", "variables": ["goc", "may", "khoa"] }]);
    assert_eq!(needs["variables"], left);
    // Chữ chưa lưu cũng tính.
    let draft = json!({ "kind": "request", "name": "Xem", "url": "{{thua}}" });
    let params = json!({ "id": id, "draft": draft });
    bench.call("draft.save", params).await;
    let needs = bench
        .call("item.needs", json!({ "ids": [id], "into": store }))
        .await;
    let names = json!(["goc", "may", "khoa", "thua"]);
    assert_eq!(needs["variables"][0]["variables"], names);
    // Vẫn ở trong collection cũ thì không mất gì.
    let needs = bench
        .call("item.needs", json!({ "ids": [id], "into": shop }))
        .await;
    assert_eq!(needs["variables"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_variable_used_only_through_functions_is_not_left_behind() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "collection", "name": "Cửa hàng", "variables": [
        { "name": "chu", "value": "a" },
        { "name": "muoi", "value": "b" },
        { "name": "thua", "value": "c" },
    ]});
    let shop = bench.add(None, doc).await;
    let store = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let url =
        "http://a.test/{{chu | upper}}?k={{$timestamp | hmacSha256(muoi)}}&t={{thua | la gi}}";
    let id = bench.add(Some(&shop), request("Ký", url)).await;
    let needs = bench
        .call("item.needs", json!({ "ids": [id], "into": store }))
        .await;
    // `{{thua | la gi}}` không phải lời gọi hàm mà là một biến tên khác.
    let left = json!([{ "name": "Cửa hàng", "variables": ["chu", "muoi"] }]);
    assert_eq!(needs["variables"], left);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_variable_reached_only_through_quotes_or_a_value_on_this_machine_is_not_left_behind() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "collection", "name": "Cửa hàng", "variables": [
        { "name": "goc", "value": "http://chung.test" },
        { "name": "may", "value": "rieng.test" },
        { "name": "ma", "value": "a-b" },
        { "name": "thua", "value": "c" },
    ]});
    let shop = bench.add(None, doc).await;
    let params =
        json!({ "scope": shop, "name": "goc", "value": "http://{{may}}", "secret": false });
    bench.call("variables.set", params).await;
    let store = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let url = r#"{{goc}}/{{ma | date("YYYY")}}"#;
    let id = bench.add(Some(&shop), request("Xem", url)).await;
    let needs = bench
        .call("item.needs", json!({ "ids": [id], "into": store }))
        .await;
    let left = json!([{ "name": "Cửa hàng", "variables": ["goc", "may", "ma"] }]);
    assert_eq!(needs["variables"], left);
}

#[tokio::test(flavor = "multi_thread")]
async fn asking_what_a_big_collection_would_lose_is_quick() {
    let bench = Bench::new().await;
    let name = |at: usize| format!("bien_{at}");
    let variables: Vec<Value> = (0..300)
        .map(|at| json!({ "name": name(at), "value": format!("{{{{{}}}}}", name(at + 1)) }))
        .collect();
    let doc = json!({ "kind": "collection", "name": "Lớn", "variables": variables });
    let shop = bench.add(None, doc).await;
    let store = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let mut big = request("Xem", "{{bien_0}}");
    let words = (0..20_000).map(|at| format!("{{{{khac_{at} | upper}}}}"));
    big["body"] = json!({ "type": "text", "text": words.collect::<String>() });
    let id = bench.add(Some(&shop), big).await;

    let from = std::time::Instant::now();
    let params = json!({ "ids": [id], "into": store });
    let needs = bench.call("item.needs", params).await;
    let names = needs["variables"][0]["variables"].as_array().unwrap();
    assert_eq!(names.len(), 300);
    assert!(from.elapsed().as_secs() < 5, "{:?}", from.elapsed());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_can_bring_the_variables_along_and_be_undone() {
    let bench = Bench::new().await;
    let (shop, store, id) = shop_and_store(&bench).await;
    let params = json!({ "ids": [id], "place": { "parent": store }, "bring": true });
    let moved = bench.call("item.move", params).await;
    let brought = json!({ "scope": store, "names": ["goc", "may", "khoa"] });
    assert_eq!(moved["brought"], brought);
    assert_eq!(declared(&bench, &store).await, ["so", "goc", "may", "khoa"]);
    let visible = bench.call("variables.visible", json!({ "item": id })).await;
    let value = |name: &str| {
        let found = visible.as_array().unwrap().iter();
        found.clone().find(|one| one["name"] == name).unwrap()["value"].clone()
    };
    assert_eq!(value("may"), "http://rieng.test");
    assert_eq!(value("so"), "9");
    let params = json!({ "scope": store, "name": "khoa" });
    assert_eq!(bench.call("variables.reveal", params).await, "bi-mat");

    let params = json!({ "places": moved["undo"], "brought": moved["brought"] });
    bench.call("item.putBack", params).await;
    assert_eq!(bench.node(&shop).await["children"], json!([id]));
    assert_eq!(declared(&bench, &store).await, ["so"]);
    let local = bench
        .call("variables.local", json!({ "scope": store }))
        .await;
    assert_eq!(local, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_cannot_be_undone_keeps_the_variables_it_brought() {
    let bench = Bench::new().await;
    let (shop, store, id) = shop_and_store(&bench).await;
    let params = json!({ "ids": [id], "place": { "parent": store }, "bring": true });
    let moved = bench.call("item.move", params).await;
    bench.call("item.remove", json!({ "ids": [shop] })).await;

    let params = json!({ "places": moved["undo"], "brought": moved["brought"] });
    bench.fails("item.putBack", params).await;
    assert_eq!(bench.node(&store).await["children"], json!([id]));
    assert_eq!(declared(&bench, &store).await, ["so", "goc", "may", "khoa"]);
    let params = json!({ "scope": store, "name": "khoa" });
    assert_eq!(bench.call("variables.reveal", params).await, "bi-mat");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plain_move_leaves_the_variables_where_they_are() {
    let bench = Bench::new().await;
    let (_, store, id) = shop_and_store(&bench).await;
    let params = json!({ "ids": [id], "place": { "parent": store } });
    let moved = bench.call("item.move", params).await;
    assert_eq!(moved["brought"], Value::Null);
    assert_eq!(declared(&bench, &store).await, ["so"]);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_cannot_copy_the_variables_leaves_nothing_behind() {
    use std::os::unix::fs::PermissionsExt as _;

    let bench = Bench::new().await;
    let (shop, store, id) = shop_and_store(&bench).await;
    let folder = json!({ "kind": "folder", "name": "Trong" });
    let inside = bench.add(Some(&store), folder).await;
    let view = bench.call("item.read", json!({ "id": store })).await;
    let file = std::path::PathBuf::from(view["path"].as_str().unwrap());
    let home = if file.is_dir() {
        file
    } else {
        file.parent().unwrap().into()
    };
    let mode = |mode| fs::set_permissions(&home, fs::Permissions::from_mode(mode)).unwrap();

    // Folder bên trong vẫn nhận được file, chỉ file của collection là không ghi lại được.
    mode(0o555);
    let params = json!({ "ids": [id], "place": { "parent": inside }, "bring": true });
    bench.fails("item.move", params).await;
    mode(0o755);

    assert_eq!(bench.node(&shop).await["children"], json!([id]));
    assert_eq!(declared(&bench, &store).await, ["so"]);
    let params = json!({ "scope": store });
    assert_eq!(bench.call("variables.local", params).await, json!([]));
    let params = json!({ "scope": store, "name": "khoa" });
    assert_eq!(bench.call("variables.reveal", params).await, Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pasted_copy_takes_what_is_typed_but_not_yet_saved() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test/cu"))
        .await;
    let view = bench.call("item.read", json!({ "id": id })).await;
    let mut doc = view["doc"].clone();
    doc["url"] = json!("http://a.test/moi");
    let params = json!({
        "ids": [id],
        "place": { "parent": shop },
        "environments": [],
        "drafts": [{ "id": id, "doc": doc }],
    });
    let copied = bench.call("item.copyTo", params).await;
    let copy = bench
        .call("item.read", json!({ "id": copied["ids"][0] }))
        .await;
    assert_eq!(copy["doc"]["url"], "http://a.test/moi");
    let original = bench.call("item.read", json!({ "id": id })).await;
    assert_eq!(original["doc"]["url"], "http://a.test/cu");
}
