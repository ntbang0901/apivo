//! Find and replace across the whole workspace.

use std::time::{Duration, Instant};

use s1post_service::ErrorCode;
use serde_json::{Value, json};

use crate::support::{Bench, request};

fn scope(text: &str, more: Value) -> Value {
    let mut scope = json!({
        "query": { "text": text, "case": false, "marks": false, "word": false, "regex": false },
        "filter": {},
        "drafts": [],
    });
    for (key, value) in more.as_object().unwrap() {
        match key.as_str() {
            "query" => {
                for (key, value) in value.as_object().unwrap() {
                    scope["query"][key] = value.clone();
                }
            }
            _ => scope[key] = value.clone(),
        }
    }
    scope
}

async fn find(bench: &Bench, text: &str, more: Value) -> Value {
    let params = json!({ "search": "tim", "scope": scope(text, more) });
    bench.call("search.find", params).await
}

/// `item name: field` of every match, in order.
fn places(result: &Value) -> Vec<String> {
    let mut places = vec![];
    for item in result["items"].as_array().unwrap() {
        for hit in item["hits"].as_array().unwrap() {
            let pointer = hit["pointer"].as_str().unwrap();
            places.push(format!("{}: {pointer}", item["name"].as_str().unwrap()));
        }
    }
    places
}

fn replace_params(found: &Value, text: &str, more: Value, with: &str, skip: Value) -> Value {
    json!({
        "scope": scope(text, more),
        "with": with,
        "stamp": found["stamp"],
        "skip": skip,
    })
}

async fn doc_of(bench: &Bench, id: &str) -> Value {
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

/// A collection with text in every kind of place.
async fn shop(bench: &Bench) -> (String, String, String) {
    let shop = json!({
        "kind": "collection",
        "name": "Cửa hàng v1",
        "description": "Bản v1",
        "tags": ["v1"],
        "headers": [{ "name": "X-Ban", "value": "v1" }],
        "auth": { "type": "bearer", "token": "khoa-v1" },
        "variables": [
            { "name": "base_v1", "value": "http://a/v1", "description": "gốc v1" },
            { "name": "cong", "value": 8080 },
            { "name": "mat", "secret": true, "value": "bi-mat-v1" },
        ],
    });
    let shop = bench.add(None, shop).await;
    let folder = json!({ "kind": "folder", "name": "Sách" });
    let folder = bench.add(Some(&shop), folder).await;
    let list = json!({
        "kind": "request",
        "name": "Danh sách",
        "method": "POST",
        "url": "{{base}}/v1/books/:id",
        "tags": ["đọc"],
        "params": [{ "name": "ban", "value": "v1", "description": "của v1" }],
        "pathParams": [{ "name": "id", "value": "v1" }],
        "headers": [{ "name": "Referer", "value": "/v1/", "enabled": false }],
        "auth": { "type": "basic", "username": "nam-v1", "password": "{{mat_v1}}" },
        "body": { "type": "json", "text": "{\n  \"to\": \"/v1/x\"\n}", "form": [{ "name": "v1" }] },
        "savedBodies": [{ "name": "Cũ", "body": { "type": "text", "text": "/v1/" } }],
        "scripts": { "beforeRequest": "", "afterResponse": "// một\n// hai\n  pm.test('/v1/')\n" },
        "examples": [{
            "id": "vd",
            "name": "Thành công",
            "request": { "method": "POST", "url": "/v1/books" },
            "response": { "status": 200, "headers": [{ "name": "Location", "value": "/v1/1" }], "body": "v1" },
        }],
    });
    let list = bench.add(Some(&folder), list).await;
    (shop, folder, list)
}

#[tokio::test(flavor = "multi_thread")]
async fn every_place_that_holds_text_is_searched() {
    let bench = Bench::new().await;
    shop(&bench).await;
    let environment = json!({
        "kind": "environment",
        "name": "Máy v1",
        "variables": [{ "name": "base", "value": "http://localhost/v1" }],
    });
    bench.add(None, environment).await;
    let result = find(&bench, "v1", json!({})).await;
    assert_eq!(
        places(&result),
        [
            "Cửa hàng v1: /name",
            "Cửa hàng v1: /tags/0",
            "Cửa hàng v1: /description",
            "Cửa hàng v1: /headers/0/value",
            "Cửa hàng v1: /auth/token",
            "Cửa hàng v1: /variables/0/name",
            "Cửa hàng v1: /variables/0/value",
            "Cửa hàng v1: /variables/0/description",
            "Danh sách: /url",
            "Danh sách: /params/0/value",
            "Danh sách: /params/0/description",
            "Danh sách: /pathParams/0/value",
            "Danh sách: /auth/username",
            "Danh sách: /auth/password",
            "Danh sách: /headers/0/value",
            "Danh sách: /body/text",
            "Danh sách: /savedBodies/0/body/text",
            "Danh sách: /scripts/afterResponse",
            "Danh sách: /examples/0/request/url",
            "Danh sách: /examples/0/response/headers/0/value",
            "Danh sách: /examples/0/response/body",
            "Máy v1: /name",
            "Máy v1: /variables/0/value",
        ]
    );
    assert_eq!(result["total"], 23);
    assert_eq!(result["totalItems"], 3);
    assert_eq!(result["replaceable"], 22);
    let list = &result["items"][1];
    assert_eq!(list["path"], json!(["Cửa hàng v1", "Sách"]));
    let script = &list["hits"][9];
    assert_eq!(script["line"], 3);
    assert_eq!(script["before"], "pm.test('/");
    assert_eq!(script["text"], "v1");
    assert_eq!(script["after"], "/')");
    assert_eq!(script["from"], 26);
    let header = &list["hits"][11];
    assert_eq!(header["names"], json!(["Thành công", "Location"]));
    // Non-text values are found too.
    let port = find(&bench, "8080", json!({})).await;
    assert_eq!(places(&port), ["Cửa hàng v1: /variables/1/value"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn secret_values_never_leave_the_engine() {
    let bench = Bench::new().await;
    let (shop, ..) = shop(&bench).await;
    let set = json!({ "scope": shop, "name": "mat", "value": "bi-mat-v1", "secret": true });
    bench.call("variables.set", set).await;
    let result = find(&bench, "bi-mat", json!({})).await;
    assert_eq!(result["total"], 0);
    let result = find(&bench, "khoa", json!({})).await;
    assert_eq!(places(&result), ["Cửa hàng v1: /auth/token"]);
    let hit = &result["items"][0]["hits"][0];
    assert_eq!(hit["secret"], true);
    assert_eq!((&hit["text"], &hit["from"]), (&json!(""), &json!(0)));
    assert!(!result.to_string().contains("khoa"), "{result}");
    assert_eq!(result["replaceable"], 0);
    // Replace does not touch secret fields either.
    let params = replace_params(&result, "khoa", json!({}), "lộ", json!([]));
    let done = bench.call("search.replace", params).await;
    assert_eq!(done["hits"], 0);
    assert!(bench.files().contains("khoa-v1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_earlier_auth_type_left_behind_is_not_a_result() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let mut doc = request("A", "/a");
    doc["auth"] = json!({
        "type": "bearer", "key": "X-Khoa", "value": "khoa-that-1", "username": "that-2",
        "oLa": "that-3", "token": "{{that_4}}",
    });
    bench.add(Some(&shop), doc.clone()).await;
    let result = find(&bench, "that", json!({})).await;
    // Fields the app cannot show yet are still searched, since a type change did not create them.
    assert_eq!(places(&result), ["A: /auth/oLa", "A: /auth/token"]);
    assert!(!result.to_string().contains("khoa-that"), "{result}");
    doc["auth"] = json!({ "type": "kieu-la", "value": "khoa-that-1" });
    bench.add(Some(&shop), doc).await;
    let result = find(&bench, "khoa-that", json!({})).await;
    assert_eq!(result["items"][0]["hits"][0]["secret"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn extra_token_params_are_found_by_name_and_their_secrets_stay_hidden() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let mut doc = request("A", "/a");
    doc["auth"] = json!({
        "type": "oauth2", "grant_type": "tim", "authUrl": "https://tim.vn",
        "tokenRequestParams": [
            { "key": "tim", "value": "x", "send_as": "tim" },
            { "key": "client_secret", "value": "tim-khoa" },
        ],
    });
    bench.add(Some(&shop), doc).await;
    let result = find(&bench, "tim", json!({})).await;
    assert_eq!(
        places(&result),
        [
            "A: /auth/authUrl",
            "A: /auth/tokenRequestParams/0/key",
            "A: /auth/tokenRequestParams/1/value",
        ]
    );
    assert!(!result.to_string().contains("tim-khoa"), "{result}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_form_part_is_searched_as_it_is_shown() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let mut doc = request("A", "/a");
    let part = json!({ "value": "tim", "files": ["tim.png"], "fileName": "tim.jpg" });
    let mut file = part.clone();
    file["type"] = json!("file");
    doc["body"] = json!({ "type": "multipart", "parts": [part, file] });
    bench.add(Some(&shop), doc).await;
    assert_eq!(
        places(&find(&bench, "tim", json!({})).await),
        [
            "A: /body/parts/0/value",
            "A: /body/parts/1/fileName",
            "A: /body/parts/1/files/0"
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_file_of_global_variables_has_no_name_to_replace() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "environment", "name": "globals", "variables": [{ "name": "global_url", "value": "/a" }] });
    bench
        .call("item.save", json!({ "id": "globals", "doc": doc }))
        .await;
    let result = find(&bench, "global", json!({})).await;
    assert_eq!(places(&result), ["globals: /variables/0/name"]);
    let params = replace_params(&result, "global", json!({}), "chung", json!([]));
    assert_eq!(bench.call("search.replace", params).await["hits"], 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn unreadable_files_are_named_instead_of_ignored() {
    let bench = Bench::new().await;
    let (_, _, list) = shop(&bench).await;
    let mut waiting = vec![bench.root()];
    while let Some(path) = waiting.pop() {
        if path.is_dir() {
            waiting.extend(
                std::fs::read_dir(path)
                    .unwrap()
                    .map(|one| one.unwrap().path()),
            );
        } else if path.ends_with("danh-sach.yaml") {
            let text = std::fs::read_to_string(&path).unwrap();
            std::fs::write(&path, text + "\n  : [").unwrap();
        }
    }
    bench.call("workspace.reload", json!({})).await;
    let result = find(&bench, "v1", json!({})).await;
    assert_eq!(result["totalItems"], 1);
    assert_eq!(result["unread"], json!([list]));
    let environment = json!({ "filter": { "within": "khong-co" } });
    assert_eq!(find(&bench, "v1", environment).await["unread"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn filters_narrow_the_search() {
    let bench = Bench::new().await;
    let (shop, folder, list) = shop(&bench).await;
    let other = json!({ "kind": "request", "name": "Khác", "method": "GET", "url": "/v1/" });
    bench.add(Some(&shop), other).await;
    let by = |filter: Value| json!({ "filter": filter });
    let scripts = find(&bench, "v1", by(json!({ "places": ["scripts"] }))).await;
    assert_eq!(places(&scripts), ["Danh sách: /scripts/afterResponse"]);
    let posts = find(&bench, "/v1/", by(json!({ "methods": ["GET"] }))).await;
    assert_eq!(places(&posts), ["Khác: /url"]);
    let tagged = find(
        &bench,
        "/v1/books",
        by(json!({ "tags": ["đọc"], "places": ["address"] })),
    );
    assert_eq!(places(&tagged.await), ["Danh sách: /url"]);
    let inside = by(json!({ "within": folder, "places": ["address"] }));
    assert_eq!(
        places(&find(&bench, "v1", inside).await),
        ["Danh sách: /url"]
    );
    let gone = by(json!({ "within": "khong-co" }));
    assert_eq!(find(&bench, "v1", gone).await["total"], 0);
    // An unsaved request counts where it will go.
    let draft = json!([{ "id": "moi", "doc": request("Nháp", "/v1/moi"), "parent": folder }]);
    let more = json!({ "drafts": draft, "filter": { "within": folder, "places": ["address"] } });
    let result = find(&bench, "/v1/moi", more).await;
    assert_eq!(result["items"][0]["path"], json!(["Cửa hàng v1", "Sách"]));
    assert_eq!(result["items"][0]["unsaved"], true);
    let more = json!({ "drafts": draft, "filter": { "within": list } });
    assert_eq!(find(&bench, "/v1/moi", more).await["total"], 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn drafts_are_searched_instead_of_files() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let id = bench.add(Some(&shop), request("A", "/cu")).await;
    let drafts = json!({ "drafts": [{ "id": id, "doc": request("A", "/moi") }] });
    assert_eq!(find(&bench, "/cu", drafts.clone()).await["total"], 0);
    let result = find(&bench, "/moi", drafts.clone()).await;
    assert_eq!(result["items"][0]["unsaved"], true);
    let params = replace_params(&result, "/moi", drafts, "/hon", json!([]));
    let done = bench.call("search.replace", params).await;
    assert_eq!(done["drafts"][0]["doc"]["url"], "/hon");
    assert_eq!(done["undo"], json!([]));
    assert_eq!(doc_of(&bench, &id).await["url"], "/cu");
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_patterns_point_at_the_mistake() {
    let bench = Bench::new().await;
    let params =
        json!({ "search": "x", "scope": scope("a(", json!({ "query": { "regex": true } })) });
    let error = bench.fails("search.find", params).await;
    assert_eq!(error.code, ErrorCode::Invalid);
    assert_eq!(error.message, "dấu ( này chưa được đóng");
    assert_eq!(error.detail, Some(json!({ "at": 1 })));
}

#[tokio::test(flavor = "multi_thread")]
async fn replacing_can_be_undone_in_one_step() {
    let bench = Bench::new().await;
    let (_, _, list) = shop(&bench).await;
    let before = doc_of(&bench, &list).await;
    let all = json!({ "query": { "regex": true } });
    let found = find(&bench, "/v(\\d)/", all.clone()).await;
    let items = found["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    // Uncheck one line: the one in an example.
    let skip =
        json!([{ "id": list, "hits": [{ "pointer": "/examples/0/request/url", "from": 0 }] }]);
    let params = replace_params(&found, "/v(\\d)/", all, "/v$1.0/", skip);
    let plan = bench.call("search.plan", params.clone()).await;
    assert_eq!((&plan["hits"], &plan["saved"]), (&json!(6), &json!(1)));
    assert_eq!(plan["warnings"], json!([]));
    let done = bench.call("search.replace", params).await;
    assert_eq!(done["hits"], 6);
    let after = doc_of(&bench, &list).await;
    assert_eq!(after["url"], "{{base}}/v1.0/books/:id");
    assert_eq!(after["body"]["text"], "{\n  \"to\": \"/v1.0/x\"\n}");
    assert_eq!(after["examples"][0]["request"]["url"], "/v1/books");
    let back = json!({ "items": done["undo"], "skipChanged": false });
    let restored = bench.call("search.restore", back.clone()).await;
    assert_eq!(restored, json!({ "restored": 1, "changed": [] }));
    assert_eq!(doc_of(&bench, &list).await, before);
    // Undoing again, the item already differs from the replaced version.
    let again = bench.call("search.restore", back).await;
    assert_eq!(again, json!({ "restored": 0, "changed": [list] }));
}

#[tokio::test(flavor = "multi_thread")]
async fn text_a_request_takes_from_its_origin_is_replaced_at_the_origin() {
    let bench = Bench::new().await;
    let group = |name: &str| json!({ "kind": "collection", "name": name });
    let shop = bench.add(None, group("Cửa hàng")).await;
    let store = bench.add(None, group("Kho")).await;
    let doc = request("Gốc", "http://cu.test/a");
    let origin = bench.add(Some(&shop), doc).await;
    let params = json!({ "ids": [origin], "place": { "parent": store } });
    let copy = bench.call("item.link", params).await["ids"][0].clone();
    let copy = copy.as_str().unwrap();
    let before = doc_of(&bench, copy).await;
    assert_eq!(before["link"], json!({ "to": origin, "own": [] }));

    let found = find(&bench, "cu.test", json!({})).await;
    assert_eq!(found["total"], 1);
    assert_eq!(found["items"][0]["id"], json!(origin));
    let params = replace_params(&found, "cu.test", json!({}), "moi.test", json!([]));
    let done = bench.call("search.replace", params).await;
    let after = doc_of(&bench, copy).await;
    assert_eq!(after["url"], "http://moi.test/a");
    assert_eq!(after["link"], before["link"]);
    let back = json!({ "items": done["undo"], "skipChanged": false });
    bench.call("search.restore", back).await;
    assert_eq!(doc_of(&bench, copy).await, before);

    // When the original is outside the search scope the text must show on the linked copy, and
    // replacing there writes its own.
    let within = json!({ "filter": { "within": store } });
    let found = find(&bench, "cu.test", within.clone()).await;
    assert_eq!(found["items"][0]["id"], copy);
    let params = replace_params(&found, "cu.test", within, "rieng.test", json!([]));
    let done = bench.call("search.replace", params).await;
    assert_eq!(doc_of(&bench, &origin).await["url"], "http://cu.test/a");
    let after = doc_of(&bench, copy).await;
    assert_eq!(after["url"], "http://rieng.test/a");
    assert_eq!(after["link"]["own"], json!(["address"]));
    let back = json!({ "items": done["undo"], "skipChanged": false });
    bench.call("search.restore", back).await;
    assert_eq!(doc_of(&bench, copy).await, before);
}

#[tokio::test(flavor = "multi_thread")]
async fn rows_that_belong_to_the_address_follow_it() {
    let bench = Bench::new().await;
    let shop = bench
        .add(
            None,
            json!({ "kind": "collection", "name": "Kho", "tags": ["v1", "v2"] }),
        )
        .await;
    let doc = json!({
        "kind": "request", "name": "A", "method": "GET", "url": "http://a.test/:shop/books/:id#cuoi",
        "params": [{ "name": "page", "value": "1" }],
        "pathParams": [{ "name": "shop", "value": "hn" }, { "name": "id", "value": "7", "description": "mã" }],
    });
    let id = bench.add(Some(&shop), doc).await;
    let swap = async |text: &str, with: &str| {
        let more = json!({ "filter": { "places": ["address", "tags"] } });
        let found = find(&bench, text, more.clone()).await;
        let params = replace_params(&found, text, more, with, json!([]));
        bench.call("search.replace", params).await
    };
    swap(":id", ":bookId").await;
    let after = doc_of(&bench, &id).await;
    assert_eq!(after["url"], "http://a.test/:shop/books/:bookId#cuoi");
    let rows = after["pathParams"].as_array().unwrap();
    let rows: Vec<_> = rows
        .iter()
        .map(|row| (&row["name"], &row["value"]))
        .collect();
    assert_eq!(
        rows,
        [
            (&json!("shop"), &json!("hn")),
            (&json!("bookId"), &json!("7"))
        ]
    );
    swap("/:shop", "").await;
    let after = doc_of(&bench, &id).await;
    assert_eq!(after["pathParams"].as_array().unwrap().len(), 1);
    assert_eq!(after["pathParams"][0]["description"], "mã");
    // The part after ? of the address lives in the params table, as when typing in the address
    // field.
    swap("/:bookId", "?sort={{a?b}}&all").await;
    let after = doc_of(&bench, &id).await;
    assert_eq!(after["url"], "http://a.test/books#cuoi");
    let names: Vec<_> = after["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| &row["name"])
        .collect();
    assert_eq!(names, ["sort", "all", "page"]);
    assert_eq!(after["pathParams"], json!([]));
    swap("v1", "v2").await;
    assert_eq!(doc_of(&bench, &shop).await["tags"], json!(["v2"]));
    swap("v2", "").await;
    assert_eq!(doc_of(&bench, &shop).await["tags"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_seen_with_other_options_cannot_be_replaced() {
    let bench = Bench::new().await;
    bench
        .add(None, json!({ "kind": "collection", "name": "Kho kho" }))
        .await;
    let found = find(&bench, "kho", json!({})).await;
    assert_eq!(found["total"], 2);
    let case = json!({ "query": { "case": true } });
    let params = replace_params(&found, "kho", case, "nhà", json!([]));
    assert_eq!(
        bench.fails("search.replace", params).await.code,
        ErrorCode::Conflict
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_leaves_later_edits_alone() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let first = bench.add(Some(&shop), request("A", "/cu")).await;
    let second = bench.add(Some(&shop), request("B", "/cu")).await;
    let found = find(&bench, "/cu", json!({})).await;
    let params = replace_params(&found, "/cu", json!({}), "/moi", json!([]));
    let done = bench.call("search.replace", params).await;
    let save = json!({ "id": first, "doc": request("A", "/sua-tiep") });
    bench.call("item.save", save).await;
    let mut back = json!({ "items": done["undo"], "skipChanged": false });
    let result = bench.call("search.restore", back.clone()).await;
    assert_eq!(result, json!({ "restored": 0, "changed": [first] }));
    assert_eq!(doc_of(&bench, &second).await["url"], "/moi");
    back["skipChanged"] = json!(true);
    let result = bench.call("search.restore", back).await;
    assert_eq!(result, json!({ "restored": 1, "changed": [first] }));
    assert_eq!(doc_of(&bench, &first).await["url"], "/sua-tiep");
    assert_eq!(doc_of(&bench, &second).await["url"], "/cu");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_replaced_when_the_workspace_moved_on() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench.add(Some(&shop), request("A", "/cu")).await;
    let found = find(&bench, "/cu", json!({})).await;
    bench.add(Some(&shop), request("B", "/cu/nua")).await;
    let params = replace_params(&found, "/cu", json!({}), "/moi", json!([]));
    let error = bench.fails("search.replace", params).await;
    assert_eq!(error.code, ErrorCode::Conflict);
    assert!(!bench.files().contains("/moi"));
}

#[tokio::test(flavor = "multi_thread")]
async fn damage_is_announced_before_it_happens() {
    let bench = Bench::new().await;
    let (shop, _, _) = shop(&bench).await;
    let plan = async |text: &str, with: &str| {
        let found = find(&bench, text, json!({})).await;
        let params = replace_params(&found, text, json!({}), with, json!([]));
        bench.call("search.plan", params).await
    };
    let problems = |plan: &Value| -> Vec<String> {
        let warnings = plan["warnings"].as_array().unwrap().iter();
        warnings
            .map(|warning| warning["problem"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(problems(&plan("\"to\":", "").await), ["brokenJson"]);
    assert_eq!(problems(&plan("Danh sách", " ").await), ["emptyName"]);
    let renamed = plan("base_v1", "").await;
    assert_eq!(problems(&renamed), ["emptyVariable"]);
    assert_eq!(renamed["renamed"][0]["from"], "base_v1");
    assert_eq!(renamed["renamed"][0]["to"], "");
    assert_eq!(problems(&plan("base_v1", "cong").await), ["sameVariable"]);
    let url = plan("{{base}}/v1/books/:id", "").await;
    assert_eq!(problems(&url), ["emptyAddress"]);
    // A number stays a number when replaced by a number, and becomes text otherwise.
    for (text, with, wanted) in [("8080", "9090", json!(9090)), ("9090", "09x", json!("09x"))] {
        let found = find(&bench, text, json!({})).await;
        let params = replace_params(&found, text, json!({}), with, json!([]));
        bench.call("search.replace", params).await;
        assert_eq!(doc_of(&bench, &shop).await["variables"][1]["value"], wanted);
    }
}

/// Requests of a large workspace.
const MANY: usize = 5000;

async fn crowded() -> Bench {
    let bench = Bench::new().await;
    let children: Vec<Value> = (0..MANY)
        .map(|number| {
            let doc = json!({
                "kind": "request",
                "name": format!("Lấy đơn hàng số {number}"),
                "method": "POST",
                "url": format!("https://api.example.com/v1/orders/{number}"),
                "headers": [
                    { "name": "Accept", "value": "application/json" },
                    { "name": "X-Request", "value": format!("{number}") },
                ],
                "body": { "type": "json", "text": "{ \"khachHang\": \"Nguyễn Văn An\", \"soLuong\": 12 }" },
                "scripts": { "beforeRequest": "", "afterResponse":
                    "pm.test('Trả về 200', () => {\n  pm.response.to.have.status(200);\n});" },
            });
            json!({ "id": "", "doc": doc })
        })
        .collect();
    let doc = json!({ "kind": "collection", "name": "Lớn" });
    let tree = json!({ "id": "", "doc": doc, "children": children });
    bench
        .call("item.insert", json!({ "tree": tree, "place": {} }))
        .await;
    bench
}

#[tokio::test(flavor = "multi_thread")]
async fn large_workspaces_are_searched_while_typing() {
    let bench = crowded().await;
    let time = async |text: &str, regex: bool| {
        // Takes the fastest run, since the test machine does other work.
        let mut best = Duration::MAX;
        let mut result = Value::Null;
        for _ in 0..3 {
            let started = Instant::now();
            result = find(&bench, text, json!({ "query": { "regex": regex } })).await;
            best = best.min(started.elapsed());
        }
        (result, best)
    };
    let (result, rare) = time("nguyen van an", false).await;
    assert_eq!(result["total"], MANY);
    assert_eq!(result["items"].as_array().unwrap().len(), 2000);
    let (result, one) = time("orders/4321", false).await;
    assert_eq!(result["total"], 1);
    let (_, pattern) = time(r"orders/\d+1$", true).await;
    // Unoptimised builds are slower and run alongside other tests.
    let limit = Duration::from_millis(if cfg!(debug_assertions) { 500 } else { 100 });
    assert!(rare < limit && one < limit && pattern < limit);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_search_stops_when_asked() {
    let bench = crowded().await;
    let heavy = json!({ "query": { "regex": true } });
    let params = json!({ "search": "nang", "scope": scope(r"((a|n|h|.)*)*\1!!", heavy) });
    let work = bench
        .app
        .call(Some(&bench.workspace), "search.find", params);
    let stop = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        while bench
            .call("search.cancel", json!({ "search": "nang" }))
            .await
            != true
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let started = Instant::now();
    let (result, ()) = tokio::join!(work, stop);
    assert_eq!(result.unwrap_err().message, "search stopped");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_proxy_is_searched_but_a_typed_password_is_not_printed() {
    let bench = Bench::new().await;
    let proxy = json!({
        "mode": "custom", "url": "kho-proxy.test:3128",
        "username": "{{kho_nguoi}}", "password": "kho-mat-khau",
    });
    bench
        .add(
            None,
            json!({ "kind": "collection", "name": "Cửa", "settings": { "proxy": proxy } }),
        )
        .await;
    let result = find(&bench, "kho", json!({})).await;
    assert_eq!(
        places(&result),
        [
            "Cửa: /settings/proxy/url",
            "Cửa: /settings/proxy/username",
            "Cửa: /settings/proxy/password",
        ]
    );
    assert_eq!(result["items"][0]["hits"][2]["secret"], true);
    assert!(!result.to_string().contains("kho-mat"), "{result}");
}
