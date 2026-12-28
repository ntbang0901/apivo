use std::{fs, path::Path};

use s1post_testkit::grpc::SHOP_FILES;

use serde_json::{Value, json};

use crate::support::{Bench, request};

/// A second workspace, open in another window.
struct Other {
    path: Value,
    id: String,
}

async fn other(bench: &Bench) -> Other {
    let path = json!(bench.root().with_file_name("kho-hai"));
    let params = json!({ "path": path, "name": "Kho hai" });
    let info = bench.app.call(None, "workspace.create", params).await;
    Other {
        path,
        id: info.unwrap()["id"].as_str().unwrap().into(),
    }
}

impl Other {
    async fn call(&self, bench: &Bench, method: &str, params: Value) -> Value {
        let result = bench.app.call(Some(&self.id), method, params).await;
        result.unwrap_or_else(|error| panic!("{method}: {}", error.message))
    }

    async fn node(&self, bench: &Bench, id: &Value) -> Value {
        let tree = self.call(bench, "workspace.tree", json!({})).await;
        tree["nodes"][id.as_str().unwrap()].clone()
    }

    async fn add(&self, bench: &Bench, doc: Value) -> Value {
        let params = json!({ "doc": doc, "place": {} });
        self.call(bench, "item.create", params).await["id"].clone()
    }
}

fn collection(name: &str) -> Value {
    json!({ "kind": "collection", "name": name })
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_move_to_another_workspace_and_back() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let store = other.add(&bench, collection("Kho")).await;
    let shop = bench.add(None, collection("Cửa hàng")).await;
    let mut ids = vec![];
    for name in ["Một", "Hai", "Ba", "Bốn"] {
        let doc = request(name, "http://a.test");
        ids.push(bench.add(Some(&shop), doc).await);
    }
    let chosen = &ids[..3];
    let params = json!({
        "ids": chosen, "to": other.path, "place": { "parent": store }, "environments": [],
    });
    let moved = bench.call("item.moveTo", params).await;
    assert_eq!(moved["ids"], json!(chosen));
    assert_eq!(other.node(&bench, &store).await["children"], json!(chosen));
    assert_eq!(bench.node(&shop).await["children"], json!([ids[3]]));

    let params = json!({
        "to": other.path, "created": moved["created"], "trash": moved["trash"],
    });
    bench.call("item.undoTransfer", params).await;
    assert_eq!(bench.node(&shop).await["children"], json!(ids));
    assert_eq!(other.node(&bench, &store).await["children"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn variables_of_a_collection_left_behind_are_named() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let doc = json!({
        "kind": "collection", "name": "Cửa hàng",
        "variables": [{ "name": "goc", "value": "http://a.test" }, { "name": "khac", "value": "1" }],
    });
    let shop = bench.add(None, doc).await;
    let id = bench.add(Some(&shop), request("Xem", "{{goc}}/don")).await;
    let params = json!({ "ids": [id], "to": other.path });
    let needs = bench.call("item.needs", params).await;
    let left = json!([{ "name": "Cửa hàng", "variables": ["goc"] }]);
    assert_eq!(needs["variables"], left);
    // Moving a whole collection takes its variables.
    let params = json!({ "ids": [shop], "to": other.path });
    let needs = bench.call("item.needs", params).await;
    assert_eq!(needs["variables"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_can_go_into_a_collection_made_for_them() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let shop = bench.add(None, collection("Cửa hàng")).await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let params = json!({
        "ids": [id], "to": other.path, "place": {}, "environments": [], "newCollection": " Kho mới ",
    });
    let moved = bench.call("item.moveTo", params).await;
    let made = other.node(&bench, &json!(id)).await["parent"].clone();
    assert_eq!(other.node(&bench, &made).await["name"], "Kho mới");

    let params = json!({
        "to": other.path, "created": moved["created"], "trash": moved["trash"],
    });
    bench.call("item.undoTransfer", params).await;
    assert_eq!(bench.node(&shop).await["children"], json!([id]));
    let tree = other.call(&bench, "workspace.tree", json!({})).await;
    assert_eq!(tree["collections"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_brings_its_environment_but_never_its_secrets() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let base = json!({ "kind": "environment", "name": "Chung", "variables": [{ "name": "vung", "value": "vn" }] });
    let base = bench.add(None, base).await;
    let doc = json!({
        "kind": "environment", "name": "Thật", "extends": base,
        "variables": [{ "name": "goc", "value": "http://a.test" }, { "name": "khoa", "secret": true }],
    });
    let real = bench.add(None, doc).await;
    let unused = json!({ "kind": "environment", "name": "Khác", "variables": [{ "name": "x", "value": "1" }] });
    let unused = bench.add(None, unused).await;
    let doc = json!({ "kind": "collection", "name": "Cửa hàng", "environments": [real, unused] });
    let shop = bench.add(None, doc).await;
    bench.add(Some(&shop), request("Xem", "{{goc}}/don")).await;
    for (name, value, secret) in [
        ("khoa", "rat-kin", true),
        ("goc", "http://rieng.test", false),
    ] {
        let set = json!({ "scope": real, "name": name, "value": value, "secret": secret });
        bench.call("variables.set", set).await;
    }

    let params = json!({ "ids": [shop], "to": other.path });
    let needs = bench.call("item.needs", params).await;
    let names: Vec<&Value> = needs["environments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["name"])
        .collect();
    assert_eq!(names, ["Thật", "Khác"]);
    assert_eq!(needs["environments"][0]["uses"], json!(["goc"]));
    assert_eq!(needs["environments"][0]["secrets"], json!(["khoa"]));
    assert_eq!(needs["environments"][0]["exists"], false);

    let params = json!({
        "ids": [shop], "to": other.path, "place": {}, "environments": [real],
    });
    let copied = bench.call("item.copyTo", params).await;
    assert_eq!(
        copied["secrets"],
        json!([{ "name": "Thật", "variables": ["khoa"] }])
    );
    let id = &copied["ids"][0];
    assert_ne!(id, &json!(shop));
    let view = other.call(&bench, "item.read", json!({ "id": id })).await;
    assert_eq!(view["doc"]["environments"], json!([real]));
    assert!(!other.node(&bench, &json!(base)).await.is_null());
    let local = json!({ "scope": real });
    let local = other.call(&bench, "variables.local", local).await;
    assert_eq!(local.as_array().unwrap().len(), 1);
    assert_eq!(local[0]["value"], "http://rieng.test");
    // The original stays in place, secret values too.
    assert!(!bench.node(&shop).await.is_null());
    let name = json!({ "scope": real, "name": "khoa" });
    assert_eq!(bench.call("variables.reveal", name).await, "rat-kin");
}

#[tokio::test(flavor = "multi_thread")]
async fn collections_and_environments_can_be_taken_together() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let secret = json!([{ "name": "khoa", "secret": true }]);
    let base = json!({ "kind": "environment", "name": "Gốc", "variables": secret });
    let base = bench.add(None, base).await;
    let set = json!({ "scope": base, "name": "khoa", "value": "rat-kin", "secret": true });
    bench.call("variables.set", set).await;
    let real = json!({ "kind": "environment", "name": "Thật", "extends": base });
    let real = bench.add(None, real).await;
    let shop = json!({ "kind": "collection", "name": "Cửa hàng", "environments": [real] });
    let shop = bench.add(None, shop).await;
    let path = json!({ "path": bench.root() });
    let seen = other.call(&bench, "workspace.peek", path).await;
    assert_eq!(seen["collections"], json!([shop]));

    // With no environment named, only the one depended on goes along.
    let params = json!({ "ids": [shop, real], "from": bench.root(), "place": {} });
    let first = other.call(&bench, "item.copyTo", params.clone()).await;
    assert_eq!(first["ids"].as_array().unwrap().len(), 2);
    assert_eq!(first["created"].as_array().unwrap().len(), 3);
    assert_eq!(
        first["secrets"],
        json!([{ "name": "Gốc", "variables": ["khoa"] }])
    );
    let read = async |id: &Value| {
        let params = json!({ "id": id });
        other.call(&bench, "item.read", params).await["doc"].clone()
    };
    let copy = read(&first["ids"][0]).await;
    assert_eq!(copy["name"], "Cửa hàng");
    assert_eq!(copy["environments"], json!([first["ids"][1]]));
    assert_eq!(read(&first["ids"][1]).await["extends"], json!(base));

    let again = other.call(&bench, "item.copyTo", params).await;
    let tree = other.call(&bench, "workspace.tree", json!({})).await;
    assert_eq!(
        tree["collections"],
        json!([first["ids"][0], again["ids"][0]])
    );
    // The one depended on is already here from before, so not copied again.
    assert_eq!(
        tree["environments"],
        json!([base, first["ids"][1], again["ids"][1]])
    );
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn another_path_to_an_open_workspace_reaches_the_same_one() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let shortcut = bench.dir().join("loi-tat");
    std::os::unix::fs::symlink(other.path.as_str().unwrap(), &shortcut).unwrap();
    let shop = bench.add(None, collection("Cửa hàng")).await;
    let params = json!({ "ids": [shop], "to": shortcut, "place": {}, "environments": [] });
    let copied = bench.call("item.copyTo", params).await;
    // The window holding it open sees it at once, without waiting for the OS to report a new file.
    let tree = other.call(&bench, "workspace.tree", json!({})).await;
    assert_eq!(tree["collections"], copied["ids"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_environment_moves_alone_and_comes_back_with_its_secret() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let doc = json!({
        "kind": "environment", "name": "Thật",
        "variables": [{ "name": "goc", "value": "http://a.test" }, { "name": "khoa", "secret": true }],
    });
    let real = json!(bench.add(None, doc).await);
    let set = json!({ "scope": real, "name": "khoa", "value": "rat-kin", "secret": true });
    bench.call("variables.set", set).await;

    let params = json!({ "ids": [real], "to": other.path, "place": {}, "environments": [] });
    let moved = bench.call("item.moveTo", params).await;
    assert_eq!(
        moved["secrets"],
        json!([{ "name": "Thật", "variables": ["khoa"] }])
    );
    let there = other.call(&bench, "workspace.tree", json!({})).await;
    assert_eq!(there["environments"], json!([real]));
    let here = bench.call("workspace.tree", json!({})).await;
    assert_eq!(here["environments"], json!([]));

    let params = json!({
        "to": other.path, "created": moved["created"], "trash": moved["trash"],
    });
    bench.call("item.undoTransfer", params).await;
    let there = other.call(&bench, "workspace.tree", json!({})).await;
    assert_eq!(there["environments"], json!([]));
    let name = json!({ "scope": real, "name": "khoa" });
    assert_eq!(bench.call("variables.reveal", name).await, "rat-kin");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_environment_names_the_one_it_takes_variables_from() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let base = json!({ "kind": "environment", "name": "Chung", "variables": [{ "name": "vung", "value": "vn" }] });
    let base = bench.add(None, base).await;
    let doc = json!({ "kind": "environment", "name": "Thật", "extends": base });
    let real = bench.add(None, doc).await;
    let params = json!({ "ids": [real], "to": other.path });
    let needs = bench.call("item.needs", params).await;
    assert_eq!(needs["environments"][0]["name"], "Chung");
    assert_eq!(needs["environments"].as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn unsaved_edits_are_named_before_moving() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let shop = bench.add(None, collection("Cửa hàng")).await;
    let edited = bench
        .add(Some(&shop), request("Sửa dở", "http://a.test"))
        .await;
    bench
        .add(Some(&shop), request("Yên", "http://a.test"))
        .await;
    let draft = json!({ "id": edited, "draft": { "dirty": true } });
    bench.call("draft.save", draft).await;
    let params = json!({ "ids": [shop], "from": bench.root(), "to": other.path });
    let needs = other.call(&bench, "item.needs", params).await;
    assert_eq!(needs["unsaved"], json!(["Sửa dở"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_and_the_one_it_follows_stay_linked_when_moved_together() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let store = other.add(&bench, collection("Kho")).await;
    let shop = bench.add(None, collection("Cửa hàng")).await;
    let origin = bench
        .add(Some(&shop), request("Gốc", "http://a.test"))
        .await;
    let params = json!({ "ids": [origin], "place": { "parent": shop, "index": 0 } });
    let copy = bench.call("item.link", params).await["ids"][0].clone();
    for method in ["item.copyTo", "item.moveTo"] {
        let params = json!({
            "ids": [copy, origin], "to": other.path, "place": { "parent": store }, "environments": [],
        });
        let done = bench.call(method, params).await;
        let params = json!({ "id": done["ids"][0] });
        let view = other.call(&bench, "item.read", params).await;
        assert_eq!(view["doc"]["link"]["to"], done["ids"][1], "{method}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_duplicated_environment_keeps_local_values_and_names_its_secrets() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "environment", "name": "Thật",
        "variables": [{ "name": "goc", "value": "http://a.test" }, { "name": "khoa", "secret": true }],
    });
    let real = bench.add(None, doc).await;
    for (name, value, secret) in [
        ("khoa", "rat-kin", true),
        ("goc", "http://rieng.test", false),
    ] {
        let set = json!({ "scope": real, "name": name, "value": value, "secret": secret });
        bench.call("variables.set", set).await;
    }
    let done = bench.call("item.duplicate", json!({ "id": real })).await;
    let left = json!([{ "name": "Thật", "variables": ["khoa"] }]);
    assert_eq!(done["secrets"], left);
    let local = json!({ "scope": done["id"] });
    let local = bench.call("variables.local", local).await;
    assert_eq!(local[0]["value"], "http://rieng.test");
    assert_eq!(local.as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_moves_when_the_other_side_cannot_take_it() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let shop = bench.add(None, collection("Cửa hàng")).await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    // A request cannot sit at the top level.
    let params = json!({ "ids": [id], "to": other.path, "place": {}, "environments": [] });
    bench.fails("item.moveTo", params).await;
    assert_eq!(bench.node(&shop).await["children"], json!([id]));

    let view = bench.call("item.read", json!({ "id": id })).await;
    fs::write(view["path"].as_str().unwrap(), "name: [Xem\n").unwrap();
    bench.call("workspace.reload", json!({})).await;
    let params = json!({ "ids": [shop], "to": other.path, "place": {}, "environments": [] });
    let error = bench.fails("item.moveTo", params).await;
    assert!(error.message.contains("is broken"), "{}", error.message);
    assert!(!bench.node(&shop).await.is_null());
    let tree = other.call(&bench, "workspace.tree", json!({})).await;
    assert_eq!(tree["collections"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_that_is_not_open_can_receive_too() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let store = other.add(&bench, collection("Kho")).await;
    other.call(&bench, "workspace.close", json!({})).await;
    let shop = bench.add(None, collection("Cửa hàng")).await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let places = bench
        .call("item.places", json!({ "path": other.path }))
        .await;
    assert_eq!(places["collections"], json!([store]));
    let params = json!({
        "ids": [id], "to": other.path, "place": { "parent": store }, "environments": [],
    });
    bench.call("item.copyTo", params).await;
    let places = bench
        .call("item.places", json!({ "path": other.path }))
        .await;
    // Only collections and folders here; a request is not a place.
    assert_eq!(
        places["nodes"][store.as_str().unwrap()]["children"],
        json!([])
    );
    let params = json!({ "path": other.path });
    let open = bench.app.call(None, "workspace.open", params).await;
    assert!(open.is_ok());
    let node = other.node(&bench, &store).await;
    assert_eq!(node["children"].as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn proto_files_of_grpc_definitions_go_along_without_overwriting() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let there = Path::new(other.path.as_str().unwrap()).to_owned();
    let [shop, money, page] = SHOP_FILES.map(|(_, text)| text);
    for (path, text) in [
        ("proto/shop.proto", shop),
        ("proto/shared/money.proto", money),
        ("vendor/common/page.proto", page),
        ("proto/unused.proto", "syntax = \"proto3\";"),
    ] {
        let file = bench.root().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    // The destination already has a file in the same place with other content.
    let own = "syntax = \"proto2\"; package shared; message Money { optional string note = 1; }";
    fs::create_dir_all(there.join("proto/shared")).unwrap();
    fs::write(there.join("proto/shared/money.proto"), own).unwrap();
    let definition = json!({ "files": ["proto/shop.proto"], "importPaths": ["vendor"] });
    let doc = json!({ "kind": "collection", "name": "Kho", "grpc": { "definition": definition } });
    let shop_folder = bench.add(None, doc).await;
    let doc = json!({ "kind": "grpc", "name": "Đơn", "url": "localhost:1" });
    bench.add(Some(&shop_folder), doc).await;

    let params = json!({ "ids": [shop_folder], "to": other.path, "place": {} });
    let copied = bench.call("item.copyTo", params).await;
    assert_eq!(
        copied["files"],
        json!(["proto/shop.proto", "vendor/common/page.proto"]),
        "{copied}"
    );
    assert_eq!(copied["kept"], json!(["proto/shared/money.proto"]));
    assert_eq!(
        fs::read_to_string(there.join("proto/shop.proto")).unwrap(),
        shop
    );
    assert_eq!(
        fs::read_to_string(there.join("proto/shared/money.proto")).unwrap(),
        own
    );
    assert!(!there.join("proto/unused.proto").exists());

    let params = json!({
        "to": other.path, "created": copied["created"], "trash": [], "files": copied["files"],
    });
    bench.call("item.undoTransfer", params).await;
    assert!(!there.join("proto/shop.proto").exists());
    assert!(!there.join("vendor").exists());
    assert!(there.join("proto/shared/money.proto").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_definition_pointing_outside_the_workspace_brings_nothing() {
    let bench = Bench::new().await;
    let other = other(&bench).await;
    let outside = bench.root().with_file_name("ngoai.proto");
    fs::write(&outside, "syntax = \"proto3\";").unwrap();
    let definition = json!({ "files": ["../ngoai.proto", outside, "https://a.test/x.proto"] });
    let doc =
        json!({ "kind": "grpc", "name": "Đơn", "url": "localhost:1", "definition": definition });
    let id = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench.add(Some(&id), doc).await;
    let params = json!({ "ids": [id], "to": other.path, "place": {} });
    let copied = bench.call("item.copyTo", params).await;
    assert_eq!(copied["files"], json!([]), "{copied}");
    assert_eq!(copied["kept"], json!([]));
}
