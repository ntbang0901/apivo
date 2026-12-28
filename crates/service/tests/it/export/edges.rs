//! Cases where the exported file looks complete but is not, or carries something nobody mentioned.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_workspace_has_nothing_to_export() {
    let bench = Bench::new().await;
    for format in ["postman", "postman-dump", "s1post", "http"] {
        let plan = bench.call("export.plan", json!({ "format": format })).await;
        assert_eq!(plan["files"], json!([]), "{format}");
        let path = bench.dir().join("trong.zip");
        let params = json!({ "format": format, "path": path });
        let error = bench.fails("export.write", params).await;
        assert_eq!(error.message, "there is nothing to export");
        assert!(!path.exists());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn globals_that_cannot_be_read_are_reported_instead_of_exported_empty() {
    let shop = shop().await;
    let globals = shop.bench.root().join("globals.yaml");
    fs::write(&globals, "variables: [\n<<<<<<< HEAD").unwrap();
    shop.bench.call("workspace.reload", json!({})).await;
    let everything = json!({ "format": "s1post" });
    let plan = shop.bench.call("export.plan", everything).await;
    assert_eq!(plan["omissions"][0]["item"], "globals", "{plan}");
    assert_eq!(plan["omissions"][0]["note"]["code"], "broken");
    assert!(
        !plan["files"].to_string().contains("globals.yaml"),
        "{plan}"
    );
}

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
        // Postman keeps the text of unselected body modes but has no place for saved bodies.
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

#[tokio::test(flavor = "multi_thread")]
async fn a_file_is_named_after_everything_in_it() {
    let shop = shop().await;
    let other = json!({ "kind": "environment", "name": "Nhánh", "extends": shop.environment });
    let other = shop.bench.add(None, other).await;
    let title = async |items: &[&str]| {
        let plan = shop.bench.call("export.plan", postman(items)).await;
        plan["zipName"].clone()
    };
    assert_eq!(title(&[&other]).await, "Nhánh.zip");
    assert_eq!(title(&[&other, &shop.environment]).await, "Kho.zip");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_backup_cannot_hold_is_reported_only_when_everything_goes_out() {
    let shop = shop().await;
    let dataset = json!({ "kind": "dataset", "name": "Khách" });
    let dataset = shop.bench.add(None, dataset).await;
    let from = json!({ "from": { "type": "collection", "id": shop.collection } });
    let mock = shop.bench.call("mock.make", from).await["mock"].clone();
    let draft = json!({ "id": mock, "draft": { "name": "chưa lưu" } });
    shop.bench.call("draft.save", draft).await;
    let doc = json!({ "name": "Còn sống", "targets": [shop.collection] });
    let monitor = shop.bench.call("monitor.save", json!({ "doc": doc })).await["id"].clone();
    for format in ["s1post", "postman-dump"] {
        let plan = json!({ "format": format });
        let plan = shop.bench.call("export.plan", plan).await;
        assert_eq!(plan["unsaved"], json!([]), "{format}");
        let omissions = plan["omissions"].as_array().unwrap();
        let homeless = [
            (&mock, "mock"),
            (&json!(dataset), "dataset"),
            (&monitor, "monitor"),
        ];
        for (item, kind) in homeless {
            let about: Vec<_> = omissions
                .iter()
                .filter(|one| one["item"] == *item)
                .collect();
            assert_eq!(about.len(), 1, "{format}: {plan}");
            assert_ne!(about[0]["name"], "", "{format}: {plan}");
            assert_eq!(
                about[0]["note"],
                json!({ "code": "itemNotWritten", "kind": kind })
            );
        }
    }
    let one = shop.bench.call("export.plan", postman(&[&shop.collection]));
    let omissions = one.await["omissions"].to_string();
    assert!(!omissions.contains(mock.as_str().unwrap()), "{omissions}");
    assert!(!omissions.contains(&dataset), "{omissions}");
    assert!(
        !omissions.contains(monitor.as_str().unwrap()),
        "{omissions}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn asking_for_secrets_where_there_are_none_changes_nothing() {
    let bench = Bench::new().await;
    let collection = json!({ "kind": "collection", "name": "Công khai" });
    let collection = bench.add(None, collection).await;
    let selection = with(postman(&[&collection]), json!({ "secrets": true }));
    let inside = bench.root().join("cong-khai.json");
    write(&bench, selection, &inside, json!({})).await;
    assert!(inside.exists());
}
