//! Những chỗ mà file xuất ra trông đủ nhưng thiếu, hoặc mang theo thứ không ai báo.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn passwords_in_examples_and_saved_bodies_are_pointed_at_too() {
    let shop = shop().await;
    let sent = json!({
        "type": "form", "text": "{\"password\": \"mk-kieu-khac\"}",
        "form": [{ "name": "password", "value": "mk-form" }],
    });
    let request = json!({
        "kind": "request", "name": "Vào", "method": "POST", "url": "http://a.test/vao",
        "body": sent,
        "savedBodies": [{
            "name": "Quản trị",
            "body": { "type": "json", "text": "{\"password\": \"mk-da-luu\"}" },
        }],
        "examples": [{
            "id": "v", "name": "Được", "response": { "status": 200 },
            "request": {
                "method": "POST", "url": "http://a.test/vao", "body": sent,
                "params": [{ "name": "api_key", "value": "mk-tham-so" }],
            },
        }],
    });
    let request = shop.bench.add(Some(&shop.collection), request).await;
    let own = ["/body/text", "/body/form/0/value"];
    let saved = "/savedBodies/0/body/text";
    let example = [
        "/examples/0/request/params/0/value",
        "/examples/0/request/body/text",
        "/examples/0/request/body/form/0/value",
    ];
    for (format, expected) in [
        // Postman giữ cả chữ của kiểu body không chọn, nhưng không có chỗ cho body đã lưu.
        ("postman", [&own[..], &example].concat()),
        ("s1post", [&own[..], &[saved], &example].concat()),
        ("http", vec![own[1]]),
    ] {
        let selection = json!({ "items": [request], "format": format });
        let plan = shop.bench.call("export.plan", selection).await;
        let found: Vec<&str> = pointed(&plan).into_iter().map(|(_, at)| at).collect();
        assert_eq!(found, expected, "{format}");
        assert!(!plan.to_string().contains("mk-"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_keeps_the_order_of_the_tree() {
    let bench = Bench::new().await;
    for name in ["Mít", "Ổi", "Cam"] {
        let collection = json!({ "kind": "collection", "name": name });
        bench.add(None, collection).await;
        let environment = json!({ "kind": "environment", "name": name });
        bench.add(None, environment).await;
    }
    let zip = bench.dir().join("sao-luu.zip");
    write(&bench, json!({ "format": "s1post" }), &zip, json!({})).await;
    let other = Bench::new().await;
    bring(&other, &zip).await;
    let tree = other.call("workspace.tree", json!({})).await;
    for list in ["collections", "environments"] {
        let ids = tree[list].as_array().unwrap().iter();
        let names: Vec<&Value> = ids
            .map(|id| &tree["nodes"][id.as_str().unwrap()]["name"])
            .collect();
        assert_eq!(names, ["Mít", "Ổi", "Cam"], "{list}");
    }
}
