//! Renaming a variable everywhere it is used.

use s1post_service::ErrorCode;
use serde_json::{Value, json};

use crate::support::Bench;

async fn environment(bench: &Bench, name: &str, extra: Value) -> String {
    let mut doc = json!({ "kind": "environment", "name": name });
    let own = extra.as_object().unwrap().clone();
    doc.as_object_mut().unwrap().extend(own);
    bench.add(None, doc).await
}

async fn doc_of(bench: &Bench, id: &str) -> Value {
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

fn ask(scope: &str, name: &str, to: &str, extra: Value) -> Value {
    let mut params = json!({ "scope": scope, "name": name, "to": to, "others": [], "drafts": [] });
    let own = extra.as_object().unwrap().clone();
    params.as_object_mut().unwrap().extend(own);
    params
}

/// A request using `{{host}}` in every kind of place, plus `host` text that is not a variable.
fn everywhere() -> Value {
    json!({
        "kind": "request", "name": "host", "description": "xem {{host}}", "tags": ["host"],
        "method": "POST", "url": "{{host}}/host",
        "params": [{ "name": "q", "value": "{{host | url}}", "description": "{{host}}" }],
        "headers": [{ "name": "X", "value": "{{host}}" }],
        "auth": { "type": "bearer", "token": "{{host}}" },
        "body": { "type": "json", "text": "{\n  \"a\": \"{{host}}\", \"số\": 9007199254740993\n}" },
        "scripts": { "beforeRequest": "const host = pm.environment.get('host');\npm.environment.set(\"host\", host)" },
        "examples": [{
            "name": "Mẫu {{host}}",
            "request": { "method": "GET", "url": "{{host}}/a" },
            "response": { "status": 200, "body": "{{host}}" },
        }],
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn every_use_follows_the_new_name_and_can_come_back() {
    let bench = Bench::new().await;
    let local = environment(
        &bench,
        "Thử",
        json!({ "variables": [
        { "name": "host", "value": "http://a.test" }, { "name": "api", "value": "{{host}}/v1" },
    ] }),
    )
    .await;
    let child = environment(
        &bench,
        "Con",
        json!({ "extends": local, "variables": [{ "name": "x", "value": "{{host}}" }] }),
    )
    .await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho 🏬" }))
        .await;
    let request = bench.add(Some(&shop), everywhere()).await;
    let set = |name: &str, value: &str| json!({ "scope": local, "name": name, "value": value, "secret": false });
    bench
        .call("variables.set", set("host", "http://rieng.test"))
        .await;
    bench
        .call("variables.set", set("api", "{{host}}/rieng"))
        .await;
    let before = (
        doc_of(&bench, &request).await,
        doc_of(&bench, &local).await,
        doc_of(&bench, &child).await,
    );

    let seen = bench
        .call("variables.uses", ask(&local, "host", "server", json!({})))
        .await;
    assert_eq!(seen["total"], 11);
    assert_eq!(seen["local"], 1);
    let names: Vec<_> = seen["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].clone())
        .collect();
    assert_eq!(names, ["host", "Thử", "Con"]);
    let places: Vec<_> = seen["items"][0]["uses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["place"].as_str().unwrap())
        .collect();
    assert_eq!(
        places,
        [
            "address", "params", "auth", "headers", "body", "scripts", "scripts", "examples"
        ]
    );
    let in_script = &seen["items"][0]["uses"][5];
    assert_eq!(in_script["pointer"], "/scripts/beforeRequest");
    assert_eq!(
        (&in_script["from"], &in_script["to"]),
        (&json!(33), &json!(37))
    );
    assert_eq!(seen["items"][0]["uses"][2]["to"], 0);
    assert_eq!(seen["items"][0]["uses"][5]["line"], 1);
    assert_eq!(
        seen["items"][0]["uses"][5]["before"],
        "const host = pm.environment.get('"
    );

    let done = bench
        .call("variables.rename", ask(&local, "host", "server", json!({})))
        .await;
    assert_eq!(done["total"], 11);
    let after = doc_of(&bench, &request).await;
    assert_eq!(after["name"], "host");
    assert_eq!(after["description"], "xem {{host}}");
    assert_eq!(after["url"], "{{server}}/host");
    assert_eq!(after["params"][0]["value"], "{{server | url}}");
    assert_eq!(after["auth"]["token"], "{{server}}");
    assert_eq!(
        after["body"]["text"],
        "{\n  \"a\": \"{{server}}\", \"số\": 9007199254740993\n}"
    );
    assert_eq!(
        after["scripts"]["beforeRequest"],
        "const host = pm.environment.get('server');\npm.environment.set(\"server\", host)"
    );
    assert_eq!(after["examples"][0]["request"]["url"], "{{server}}/a");
    assert_eq!(after["examples"][0]["response"]["body"], "{{host}}");
    assert_eq!(
        doc_of(&bench, &local).await["variables"][0]["name"],
        "server"
    );
    assert_eq!(
        doc_of(&bench, &child).await["variables"][0]["value"],
        "{{server}}"
    );
    let visible = bench
        .call("variables.visible", json!({ "environment": local }))
        .await;
    assert_eq!(
        (&visible[0]["name"], &visible[0]["value"]),
        (&json!("server"), &json!("http://rieng.test"))
    );
    assert_eq!(visible[1]["value"], "{{server}}/rieng");

    bench
        .call(
            "variables.undoRename",
            json!({ "undo": done["undo"], "drafts": [] }),
        )
        .await;
    let now = (
        doc_of(&bench, &request).await,
        doc_of(&bench, &local).await,
        doc_of(&bench, &child).await,
    );
    assert_eq!(now, before);
    let visible = bench
        .call("variables.visible", json!({ "environment": local }))
        .await;
    assert_eq!(
        (&visible[0]["value"], &visible[1]["value"]),
        (&json!("http://rieng.test"), &json!("{{host}}/rieng"))
    );
    let again = bench
        .fails(
            "variables.undoRename",
            json!({ "undo": done["undo"], "drafts": [] }),
        )
        .await;
    assert_eq!(again.code, ErrorCode::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_moves_with_its_name() {
    let bench = Bench::new().await;
    let shop = bench.add(None, json!({ "kind": "collection", "name": "Kho", "variables": [{ "name": "khoa", "secret": true }] })).await;
    let set = json!({ "scope": shop, "name": "khoa", "value": "rat-kin", "secret": true });
    bench.call("variables.set", set).await;
    let done = bench
        .call("variables.rename", ask(&shop, "khoa", "api key", json!({})))
        .await;
    let reveal = async |name: &str| {
        bench
            .call("variables.reveal", json!({ "scope": shop, "name": name }))
            .await
    };
    assert_eq!(reveal("api key").await, "rat-kin");
    assert_eq!(reveal("khoa").await, Value::Null);
    assert!(!done.to_string().contains("rat-kin") && !bench.files().contains("rat-kin"));
    bench
        .call(
            "variables.undoRename",
            json!({ "undo": done["undo"], "drafts": [] }),
        )
        .await;
    assert_eq!(reveal("khoa").await, "rat-kin");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_inside_a_secret_value_changes_too() {
    let bench = Bench::new().await;
    let variables = json!([{ "name": "ma", "value": "1" }, { "name": "khoa", "secret": true }]);
    let shop = json!({ "kind": "collection", "name": "Kho", "variables": variables });
    let shop = bench.add(None, shop).await;
    let set =
        json!({ "scope": shop, "name": "khoa", "value": "rat-kin {{ma | hex}}", "secret": true });
    bench.call("variables.set", set).await;
    let kept = async || {
        bench
            .call("variables.reveal", json!({ "scope": shop, "name": "khoa" }))
            .await
    };

    let uses = bench
        .call("variables.uses", ask(&shop, "ma", "code", json!({})))
        .await;
    assert_eq!((&uses["local"], &uses["total"]), (&json!(1), &json!(1)));
    assert!(!uses.to_string().contains("rat-kin"));
    let done = bench
        .call("variables.rename", ask(&shop, "ma", "code", json!({})))
        .await;
    assert_eq!(kept().await, "rat-kin {{code | hex}}");
    assert!(!done.to_string().contains("rat-kin") && !bench.files().contains("rat-kin"));
    let undo = json!({ "undo": done["undo"], "drafts": [] });
    bench.call("variables.undoRename", undo).await;
    assert_eq!(kept().await, "rat-kin {{ma | hex}}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_variable_with_the_same_name_elsewhere_is_left_alone() {
    let bench = Bench::new().await;
    let own = json!([{ "name": "id", "value": 1 }]);
    let one = bench
        .add(
            None,
            json!({ "kind": "collection", "name": "Một", "variables": own }),
        )
        .await;
    let two = bench
        .add(
            None,
            json!({ "kind": "collection", "name": "Hai", "variables": own }),
        )
        .await;
    let link = |name: &str| json!({ "kind": "request", "name": name, "method": "GET", "url": "http://x.test/{{id}}" });
    let first = bench.add(Some(&one), link("A")).await;
    let second = bench.add(Some(&two), link("B")).await;
    let real = environment(&bench, "Thật", json!({ "variables": own })).await;

    let seen = bench
        .call("variables.uses", ask(&one, "id", "mã", json!({})))
        .await;
    assert_eq!(seen["total"], 1);
    assert_eq!(
        seen["others"],
        json!([{ "scope": real, "name": "Thật", "kind": "environment" }])
    );
    bench
        .call(
            "variables.rename",
            ask(&one, "id", "mã", json!({ "others": [real] })),
        )
        .await;
    assert_eq!(doc_of(&bench, &first).await["url"], "http://x.test/{{mã}}");
    assert_eq!(doc_of(&bench, &real).await["variables"][0]["name"], "mã");
    // An environment applies to every collection, so renaming there changes uses in other
    // collections too.
    assert_eq!(doc_of(&bench, &second).await["url"], "http://x.test/{{mã}}");
    assert_eq!(doc_of(&bench, &two).await["variables"][0]["name"], "id");
}

#[tokio::test(flavor = "multi_thread")]
async fn globals_hidden_by_a_collection_do_not_change_there() {
    let bench = Bench::new().await;
    let globals = json!({ "scope": "globals", "name": "id", "value": "g", "secret": false });
    bench.call("variables.keep", globals).await;
    let own = json!([{ "name": "id", "value": 1 }]);
    let hidden = bench
        .add(
            None,
            json!({ "kind": "collection", "name": "Có", "variables": own }),
        )
        .await;
    let open = bench
        .add(None, json!({ "kind": "collection", "name": "Không" }))
        .await;
    let script = json!({
        "kind": "request", "name": "R", "method": "GET", "url": "{{id}}",
        "scripts": { "afterResponse": "pm.globals.get('id'); pm.collectionVariables.get('id'); pm.globals.get(ten)" },
    });
    let first = bench.add(Some(&hidden), script.clone()).await;
    let second = bench.add(Some(&open), script).await;
    let seen = bench
        .call("variables.uses", ask("globals", "id", "mã", json!({})))
        .await;
    assert_eq!(seen["unsure"], json!(["R"]));
    bench
        .call("variables.rename", ask("globals", "id", "mã", json!({})))
        .await;
    assert_eq!(doc_of(&bench, &first).await["url"], "{{id}}");
    let after = doc_of(&bench, &second).await;
    assert_eq!(after["url"], "{{mã}}");
    assert_eq!(
        after["scripts"]["afterResponse"],
        "pm.globals.get('mã'); pm.collectionVariables.get('id'); pm.globals.get(ten)"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn unsaved_text_changes_too_and_later_typing_is_never_lost() {
    let bench = Bench::new().await;
    let shop = bench.add(None, json!({ "kind": "collection", "name": "Kho", "variables": [{ "name": "host", "value": 1 }] })).await;
    let saved = bench
        .add(
            Some(&shop),
            json!({ "kind": "request", "name": "A", "method": "GET", "url": "{{host}}/file" }),
        )
        .await;
    let edited =
        json!({ "kind": "request", "name": "A", "method": "GET", "url": "{{host}}/đang gõ" });
    let fresh = json!({ "kind": "request", "name": "Mới", "method": "GET", "url": "{{host}}/mới" });
    let drafts =
        json!([{ "id": saved, "doc": edited }, { "id": "chua-luu", "doc": fresh, "parent": shop }]);
    let done = bench
        .call(
            "variables.rename",
            ask(&shop, "host", "server", json!({ "drafts": drafts })),
        )
        .await;
    let item = |id: &str| {
        done["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(item(&saved)["draft"]["url"], "{{server}}/đang gõ");
    assert_eq!(item(&saved)["saved"]["doc"]["url"], "{{server}}/file");
    assert_eq!(item("chua-luu")["draft"]["url"], "{{server}}/mới");
    assert_eq!(item("chua-luu")["saved"], Value::Null);
    assert_eq!(doc_of(&bench, &saved).await["url"], "{{server}}/file");

    let mut typed = item(&saved)["draft"].clone();
    typed["url"] = "{{server}}/gõ tiếp".into();
    let undo = json!({ "undo": done["undo"], "drafts": [{ "id": saved, "doc": typed }] });
    let error = bench.fails("variables.undoRename", undo).await;
    assert_eq!(error.code, ErrorCode::Conflict);
    assert!(
        error.message.contains("đổi tên server thành host"),
        "{}",
        error.message
    );
    assert_eq!(doc_of(&bench, &saved).await["url"], "{{server}}/file");

    let undo =
        json!({ "undo": done["undo"], "drafts": [{ "id": saved, "doc": item(&saved)["draft"] }] });
    let back = bench.call("variables.undoRename", undo).await;
    let back = back
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == saved)
        .unwrap()
        .clone();
    assert_eq!(back["draft"]["url"], "{{host}}/đang gõ");
    assert_eq!(back["doc"]["url"], "{{host}}/file");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_that_is_taken_or_unusable_is_refused() {
    let bench = Bench::new().await;
    let shop = bench.add(None, json!({ "kind": "collection", "name": "Kho", "variables": [{ "name": "a", "value": 1 }, { "name": "b", "value": 2 }] })).await;
    let real = environment(
        &bench,
        "Thật",
        json!({ "variables": [{ "name": "c", "value": 1 }] }),
    )
    .await;
    let seen = bench
        .call("variables.uses", ask(&shop, "a", "b", json!({})))
        .await;
    assert_eq!(seen["taken"], json!(["Kho"]));
    let seen = bench
        .call("variables.uses", ask(&shop, "a", "c", json!({})))
        .await;
    assert_eq!(
        (&seen["taken"], &seen["clashes"]),
        (&json!([]), &json!(["Thật"]))
    );
    for (to, reason) in [
        ("b", "already has a variable named b"),
        ("", "is empty"),
        ("a", "same as the old one"),
        ("x}", "cannot contain"),
        ("$x", "cannot start with"),
        (" x", "spaces"),
    ] {
        let error = bench
            .fails("variables.rename", ask(&shop, "a", to, json!({})))
            .await;
        assert!(error.message.contains(reason), "{to}: {}", error.message);
    }
    assert_eq!(doc_of(&bench, &real).await["variables"][0]["name"], "c");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_request_changes_only_in_its_origin() {
    let bench = Bench::new().await;
    let shop = bench.add(None, json!({ "kind": "collection", "name": "Kho", "variables": [{ "name": "host", "value": 1 }] })).await;
    let origin = bench
        .add(
            Some(&shop),
            json!({ "kind": "request", "name": "Gốc", "method": "GET", "url": "{{host}}/a" }),
        )
        .await;
    let mut copy = doc_of(&bench, &origin).await;
    copy["link"] = json!({ "to": origin, "own": ["name", "headers"] });
    copy["name"] = "Theo".into();
    copy["headers"] = json!([{ "name": "X", "value": "{{host}}" }]);
    let copy = bench.add(Some(&shop), copy).await;
    let seen = bench
        .call("variables.uses", ask(&shop, "host", "server", json!({})))
        .await;
    assert_eq!(seen["total"], 2);
    bench
        .call("variables.rename", ask(&shop, "host", "server", json!({})))
        .await;
    let after = doc_of(&bench, &copy).await;
    assert_eq!(
        (&after["url"], &after["headers"][0]["value"]),
        (&json!("{{server}}/a"), &json!("{{server}}"))
    );
    assert!(!bench.files().contains("{{host}}"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_kept_only_on_this_machine_is_never_overwritten() {
    let bench = Bench::new().await;
    let local = environment(
        &bench,
        "Thử",
        json!({ "variables": [{ "name": "a", "value": "1" }, { "name": "s", "value": null, "secret": true }] }),
    )
    .await;
    let set = |name: &str, value: &str, secret: bool| json!({ "scope": local, "name": name, "value": value, "secret": secret });
    for (name, value, secret) in [
        ("riêng", "giữ lại", false),
        ("kín", "giữ-lại-kín", true),
        ("s", "của-s", true),
        ("bản chép", "của-s", true),
    ] {
        bench.call("variables.set", set(name, value, secret)).await;
    }
    for (from, to) in [("a", "riêng"), ("a", "kín"), ("s", "kín")] {
        let seen = bench
            .call("variables.uses", ask(&local, from, to, json!({})))
            .await;
        assert_eq!(seen["taken"], json!(["Thử"]), "{from} -> {to}");
        let error = bench
            .fails("variables.rename", ask(&local, from, to, json!({})))
            .await;
        assert!(
            error.message.contains("already has a variable named"),
            "{}",
            error.message
        );
    }
    bench
        .call("variables.rename", ask(&local, "s", "bản chép", json!({})))
        .await;
    let kept = bench
        .call("variables.local", json!({ "scope": local }))
        .await;
    let names: Vec<_> = kept
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].clone())
        .collect();
    assert_eq!(names, ["riêng", "bản chép", "kín"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_proxy_of_a_folder_follows_the_new_name() {
    let bench = Bench::new().await;
    let shop = bench
        .add(
            None,
            json!({
                "kind": "collection", "name": "Kho",
                "variables": [{ "name": "cong", "value": "proxy.test:1" }],
            }),
        )
        .await;
    let folder = bench
        .add(
            Some(&shop),
            json!({
                "kind": "folder", "name": "Trong",
                "settings": { "proxy": { "mode": "custom", "url": "http://{{cong}}" } },
            }),
        )
        .await;
    bench
        .call("variables.rename", ask(&shop, "cong", "cong_ra", json!({})))
        .await;
    assert_eq!(
        doc_of(&bench, &folder).await["settings"]["proxy"]["url"],
        "http://{{cong_ra}}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_queries_of_a_dataset_follow_the_new_name() {
    let bench = Bench::new().await;
    let variables = json!({ "variables": [{ "name": "tinh", "value": "Huế" }] });
    let local = environment(&bench, "Thử", variables).await;
    let dataset = json!({ "kind": "dataset", "name": "tinh", "views": [
        { "id": "v1", "name": "tinh {{tinh}}", "query": "SELECT * FROM tinh WHERE o = {{tinh}}" }
    ] });
    let dataset = bench.add(None, dataset).await;
    let collection = json!({ "kind": "collection", "name": "A", "variables": [{ "name": "tinh", "value": "x" }] });
    let collection = bench.add(None, collection).await;

    let plan = ask(&local, "tinh", "noi", json!({}));
    let found = bench.call("variables.uses", plan.clone()).await;
    assert!(found.to_string().contains("/views/0/query"), "{found}");
    bench.call("variables.rename", plan).await;
    let doc = doc_of(&bench, &dataset).await;
    assert_eq!(
        doc["views"][0]["query"],
        "SELECT * FROM tinh WHERE o = {{noi}}"
    );
    assert_eq!(doc["views"][0]["name"], "tinh {{tinh}}");
    assert_eq!(doc["name"], "tinh");

    // Which run's variables a dataset query takes is unknown, so a collection variable does not
    // drag it along.
    let plan = ask(&collection, "tinh", "khac", json!({}));
    let found = bench.call("variables.uses", plan).await;
    assert!(!found.to_string().contains("/views/"), "{found}");
}
