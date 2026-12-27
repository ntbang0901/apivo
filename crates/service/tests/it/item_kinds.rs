//! Mục không phải HTTP đi qua mọi việc của cây như một request.

use serde_json::{Value, json};

use crate::support::{Bench, request};

pub fn socket(name: &str) -> Value {
    json!({
        "kind": "websocket",
        "name": name,
        "url": "wss://{{may}}/gia",
        "headers": [{ "name": "Origin", "value": "https://{{may}}" }],
        "auth": { "type": "bearer", "token": "{{may}}" },
        "message": { "type": "json", "text": "{ \"may\": \"{{may}}\" }" },
        "messages": [{ "id": "1", "name": "Đăng ký", "type": "text", "text": "ping gia" }],
        "tags": ["gia"],
    })
}

async fn shop(bench: &Bench) -> (String, String) {
    let shop = json!({
        "kind": "collection",
        "name": "Cửa hàng",
        "variables": [{ "name": "may", "value": "a.test" }],
    });
    let shop = bench.add(None, shop).await;
    let id = bench.add(Some(&shop), socket("Giá trực tiếp")).await;
    (shop, id)
}

async fn doc_of(bench: &Bench, id: &Value) -> Value {
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn it_shows_in_the_tree_copies_and_comes_back_from_the_trash() {
    let bench = Bench::new().await;
    let (shop, id) = shop(&bench).await;
    let node = bench.node(&id).await;
    assert_eq!(node["kind"], "websocket");
    assert_eq!(node["url"], "wss://{{may}}/gia");
    assert_eq!(node["method"], Value::Null);
    assert_eq!(node["tags"], json!(["gia"]));

    let copy = bench.call("item.duplicate", json!({ "id": id })).await;
    let copy = copy["id"].clone();
    assert_eq!(
        doc_of(&bench, &copy).await["messages"][0]["name"],
        "Đăng ký"
    );

    let removed = bench.call("item.remove", json!({ "ids": [id] })).await;
    let trash = bench.call("trash.list", json!({})).await;
    assert_eq!(trash[0]["kind"], "websocket");
    let peek = bench
        .call("trash.peek", json!({ "id": removed["trash"][0] }))
        .await;
    assert!(peek.to_string().contains("wss://{{may}}/gia"), "{peek}");
    bench
        .call("trash.restore", json!({ "id": removed["trash"][0] }))
        .await;
    assert_eq!(bench.node(&shop).await["children"], json!([id, copy]));

    // HTTP không sửa được thành WebSocket khi đã nằm trong file.
    let params = json!({ "id": id, "doc": request("Đổi", "http://a.test") });
    bench.fails("item.save", params).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn search_replace_and_variable_rename_reach_every_part_of_it() {
    let bench = Bench::new().await;
    let (shop, id) = shop(&bench).await;
    let scope = json!({
        "query": { "text": "gia", "case": false, "marks": false, "word": false, "regex": false },
        "filter": { "tags": ["gia"] },
        "drafts": [],
    });
    let found = bench
        .call("search.find", json!({ "search": "tim", "scope": scope }))
        .await;
    assert_eq!(found["items"][0]["kind"], "websocket");
    let pointers: Vec<&str> = found["items"][0]["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["pointer"].as_str().unwrap())
        .collect();
    assert_eq!(
        pointers,
        ["/name", "/url", "/tags/0", "/messages/0/text"],
        "{found}"
    );
    let params = json!({ "scope": scope, "with": "bang-gia", "stamp": found["stamp"], "skip": [] });
    bench.call("search.replace", params).await;
    let doc = doc_of(&bench, &json!(id)).await;
    assert_eq!(doc["url"], "wss://{{may}}/bang-gia");
    assert_eq!(doc["messages"][0]["text"], "ping bang-gia");
    assert_eq!(doc["name"], "bang-gia trực tiếp");

    let params =
        json!({ "scope": shop, "name": "may", "to": "server", "others": [], "drafts": [] });
    let done = bench.call("variables.rename", params).await;
    assert!(!done.is_null());
    let doc = doc_of(&bench, &json!(id)).await;
    assert_eq!(doc["url"], "wss://{{server}}/bang-gia");
    assert_eq!(doc["headers"][0]["value"], "https://{{server}}");
    assert_eq!(doc["auth"]["token"], "{{server}}");
    assert_eq!(doc["message"]["text"], "{ \"may\": \"{{server}}\" }");
}

#[tokio::test(flavor = "multi_thread")]
async fn it_goes_to_another_workspace_and_comes_back_through_import() {
    let bench = Bench::new().await;
    let (_, id) = shop(&bench).await;
    let other = bench.root().with_file_name("kho-hai");
    let params = json!({ "path": other, "name": "Kho hai" });
    let info = bench
        .app
        .call(None, "workspace.create", params)
        .await
        .unwrap();
    let there = info["id"].as_str().unwrap().to_owned();
    let place = json!({ "doc": { "kind": "collection", "name": "Đích" }, "place": {} });
    let target = bench.app.call(Some(&there), "item.create", place).await;
    let target = target.unwrap()["id"].clone();
    let params = json!({
        "ids": [id], "to": other, "place": { "parent": target }, "environments": [],
    });
    let copied = bench.call("item.copyTo", params).await;
    let read = json!({ "id": copied["ids"][0] });
    let view = bench
        .app
        .call(Some(&there), "item.read", read)
        .await
        .unwrap();
    assert_eq!(view["doc"]["kind"], "websocket");
    assert_eq!(view["doc"]["messages"][0]["name"], "Đăng ký");

    // Một file đứng riêng, rồi cả thư mục collection.
    for (at, source) in [
        bench.root().join("collections/cua-hang/gia-truc-tiep.yaml"),
        bench.root().join("collections/cua-hang"),
    ]
    .into_iter()
    .enumerate()
    {
        let import = format!("lần-{at}");
        let params = json!({ "id": import, "sources": [{ "type": "path", "path": source }] });
        let plan = bench.call("import.read", params).await;
        let file = &plan["files"][0];
        assert_eq!(file["error"], Value::Null, "{plan}");
        assert_eq!(file["counts"]["requests"], 1, "{plan}");
        let shown = &file[if at == 0 { "requests" } else { "collections" }][0];
        let shown = if at == 0 { shown } else { &shown["outline"][0] };
        assert_eq!(shown["kind"], "websocket", "{plan}");
        let choice = if at == 0 {
            json!({
                "file": file["id"], "collections": [], "environments": [], "requests": true,
                "group": "Nhận", "globals": "skip",
            })
        } else {
            json!({
                "file": file["id"], "collections": ["add"], "environments": [], "requests": false,
                "globals": "skip",
            })
        };
        let done = bench
            .call("import.apply", json!({ "id": import, "choices": [choice] }))
            .await;
        let added = done["items"][0]["id"].clone();
        let tree = bench.call("workspace.tree", json!({})).await;
        let child = &tree["nodes"][added.as_str().unwrap()]["children"][0];
        let doc = doc_of(&bench, child).await;
        assert_eq!(doc["kind"], "websocket", "{done}");
        assert_eq!(doc["message"]["type"], "json");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn it_is_previewed_with_what_its_parents_give_it() {
    let bench = Bench::new().await;
    let shop = json!({
        "kind": "collection",
        "name": "Cửa hàng",
        "variables": [{ "name": "may", "value": "a.test" }],
        "auth": { "type": "bearer", "token": "thu-{{may}}" },
    });
    let shop = bench.add(None, shop).await;
    let mut doc = socket("Giá");
    doc["auth"] = Value::Null;
    doc["url"] = json!("wss://{{may}}/gia/{{?Mã}}");

    let asked = json!({ "doc": doc, "parent": shop });
    let asked = bench.call("request.questions", asked).await;
    assert_eq!(asked[0]["name"], "Mã");

    let preview = json!({ "doc": doc, "parent": shop, "answers": { "Mã": "7" } });
    let preview = bench.call("request.preview", preview).await;
    assert_eq!(preview["error"], Value::Null);
    assert_eq!(preview["url"], "wss://a.test/gia/7");
    let header = |name: &str| {
        let headers = preview["headers"].as_array().unwrap();
        let found = headers.iter().find(|header| header["name"] == name);
        found.map(|header| (header["value"].clone(), header["auto"].clone()))
    };
    assert_eq!(
        header("Origin"),
        Some((json!("https://a.test"), json!(false)))
    );
    assert_eq!(
        header("Authorization").map(|(_, auto)| auto),
        Some(json!(true))
    );

    let group = json!({ "doc": { "kind": "folder", "name": "Nhóm" }, "parent": shop });
    let refused = bench.fails("request.preview", group).await;
    assert!(
        refused.message.contains("không có địa chỉ"),
        "{}",
        refused.message
    );
}

/// Bản ZIP của s1post mang cả WebSocket nên phải cảnh báo, còn file Postman bỏ nó ra thì nói là bỏ.
#[tokio::test(flavor = "multi_thread")]
async fn an_export_warns_about_a_websocket_only_when_it_goes_into_the_file() {
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Kho" });
    let shop = bench.add(None, shop).await;
    let mut doc = socket("Giá");
    doc["headers"] = json!([{ "name": "X-Api-Key", "value": "viet-thang-5555" }]);
    doc["message"]["text"] = json!(r#"{"op":"vao","password":"viet-thang-6666"}"#);
    doc["messages"][0]["text"] = json!(r#"{"password":"viet-thang-7777"}"#);
    let id = bench.add(Some(&shop), doc).await;

    let selection = |format: &str| json!({ "items": [shop], "format": format });
    let plan = bench.call("export.plan", selection("s1post")).await;
    let plain = plan["plain"].as_array().unwrap().iter();
    let found: Vec<[&str; 3]> = plain
        .map(|one| ["part", "field", "pointer"].map(|key| one[key].as_str().unwrap()))
        .collect();
    assert_eq!(
        found,
        [
            ["header", "X-Api-Key", "/headers/0/value"],
            ["message", "", "/message/text"],
            ["message", "Đăng ký", "/messages/0/text"],
        ]
    );
    assert!(!plan.to_string().contains("viet-thang"), "{plan}");

    let plan = bench.call("export.plan", selection("postman")).await;
    assert_eq!(plan["plain"], json!([]));
    let omissions = plan["omissions"].as_array().unwrap();
    assert_eq!(omissions.len(), 1, "{plan}");
    assert_eq!(omissions[0]["item"], id);
    assert_eq!(
        omissions[0]["note"],
        json!({ "code": "itemNotWritten", "kind": "WebSocket" })
    );
}
