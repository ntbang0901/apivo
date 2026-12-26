use serde_json::json;

use super::*;

fn operations(paths: &[(&str, &[&str])]) -> Value {
    let mut all = serde_json::Map::new();
    for (path, tags) in paths {
        all.insert(
            (*path).to_owned(),
            json!({ "get": { "tags": tags, "summary": path } }),
        );
    }
    Value::Object(all)
}

fn shape(document: &Value, folders: &str) -> String {
    let bundle = import_json(
        document.clone(),
        json!({ "folders": folders, "names": "address" }),
    );
    outline(&bundle.collections[0].children)
}

#[test]
fn folders_follow_tags_or_paths_or_neither() {
    let document = json!({
        "openapi": "3.2.0",
        "tags": [
            { "name": "trống" }, { "name": "con", "parent": "cha", "summary": "Con 🐣" }, { "name": "cha" },
            { "name": "vòng1", "parent": "vòng2" }, { "name": "vòng2", "parent": "vòng1" },
        ],
        "paths": operations(&[
            ("/api/v1/a", &["cha"]),
            ("/api/v1/a/{id}", &["con", "cha"]),
            ("/api/v1/b/c", &[]),
            ("/api/v1/d/e/f", &["không khai"]),
            ("/api/v1/d/e/g", &["vòng1"]),
        ]),
    });
    assert_eq!(
        shape(&document, "tags"),
        "cha[Con 🐣[/api/v1/a/{id}], /api/v1/a], vòng1[/api/v1/d/e/g], \
         không khai[/api/v1/d/e/f], /api/v1/b/c"
    );
    assert_eq!(
        shape(&document, "paths"),
        "a[/api/v1/a, /api/v1/a/{id}], d/e[/api/v1/d/e/f, /api/v1/d/e/g], /api/v1/b/c"
    );
    assert_eq!(
        shape(&document, "none"),
        "/api/v1/a, /api/v1/a/{id}, /api/v1/b/c, /api/v1/d/e/f, /api/v1/d/e/g"
    );
}

#[test]
fn an_api_without_tags_is_sorted_by_path() {
    let document = json!({
        "openapi": "3.0.0", "paths": operations(&[("/a/1", &[]), ("/a/2", &[]), ("/b", &[])]),
    });
    assert_eq!(shape(&document, "tags"), "a[/a/1, /a/2], /b");
}

#[test]
fn many_servers_become_environments() {
    let document = json!({
        "openapi": "3.0.0",
        "servers": [
            { "url": "https://{vùng}.a.vn:{port}/", "description": "Thật", "variables": {
                "vùng": { "default": "hn", "enum": ["hn", "sg"] }, "port": { "default": 443 },
            } },
            { "url": "http://localhost:8080" },
            { "url": "test.a.vn/v1", "description": "Thật" },
        ],
        "paths": { "/a": { "get": {} }, "/b": { "servers": [{ "url": "https://tải.a.vn" }], "get": {} } },
    });
    let bundle = import_json(document, json!({}));
    let doc = collection(&bundle);
    let variables = |list: &[s1post_store::VariableDoc]| -> Vec<String> {
        let one = |one: &s1post_store::VariableDoc| {
            format!(
                "{}={}",
                one.name,
                one.value.as_ref().and_then(Value::as_str).unwrap_or("∅")
            )
        };
        list.iter().map(one).collect()
    };
    assert_eq!(
        variables(&doc.variables),
        [
            "baseUrl=https://{{vùng}}.a.vn:{{port}}",
            "vùng=hn",
            "port=443",
            "baseUrl2=https://tải.a.vn"
        ]
    );
    assert_eq!(doc.variables[1].description, "(hn | sg)");
    let found: Vec<_> = bundle
        .environments
        .iter()
        .map(|one| (one.name.as_str(), variables(&one.variables)))
        .collect();
    let list =
        |list: &[&str]| -> Vec<String> { list.iter().map(|one| (*one).to_owned()).collect() };
    assert_eq!(
        found,
        [
            (
                "Thật",
                list(&[
                    "baseUrl=https://{{vùng}}.a.vn:{{port}}",
                    "vùng=hn",
                    "port=443"
                ])
            ),
            ("localhost:8080", list(&["baseUrl=http://localhost:8080"])),
            ("Thật 2", list(&["baseUrl=https://test.a.vn/v1"])),
        ]
    );
    let ids = bundle
        .environments
        .iter()
        .map(|one| one.extra["id"].as_str().unwrap().to_owned());
    assert_eq!(doc.environments, ids.collect::<Vec<_>>());
    assert_eq!(requests(&bundle)[1].url, "{{baseUrl2}}/b");
}

#[test]
fn a_relative_server_is_joined_with_where_the_spec_came_from() {
    let text = json!({ "openapi": "3.0.0", "servers": [{ "url": "../v2" }], "paths": { "/a": { "get": {} } } });
    let text = text.to_string();
    let mut folder = Folder::new(&[("a.json", &text)]);
    let base = |folder: &Folder| {
        let bundle = import_with(folder, "a.json", json!({}));
        let value = collection(&bundle).variables[0].value.clone().unwrap();
        (value, bundle.notes.len())
    };
    assert_eq!(base(&folder), (json!("http://localhost/v2"), 1));
    folder.address = Some("https://a.vn/docs/openapi.json".into());
    assert_eq!(base(&folder), (json!("https://a.vn/v2"), 0));
}

#[test]
fn calls_the_api_makes_itself_stand_apart() {
    let callback = json!({ "{$request.body#/địa_chỉ}/xong?id={$response.body#/id}": {
        "post": { "summary": "Báo xong", "requestBody": { "content": { "application/json": { "example": { "a": 1 } } } } },
    } });
    let bundle = import_json(
        json!({
            "openapi": "3.1.0",
            "components": { "securitySchemes": { "s": { "type": "http", "scheme": "bearer" } } },
            "security": [{ "s": [] }],
            "paths": { "/a": {
                "post": { "summary": "Một", "callbacks": { "xong": callback } },
                "put": { "summary": "Hai", "callbacks": { "xong": callback } },
            } },
            "webhooks": { "đơn mới": { "post": {} } },
        }),
        json!({ "folders": "none" }),
    );
    let children = &bundle.collections[0].children;
    assert_eq!(
        outline(children),
        "Một, Hai, Webhooks[đơn mới], Callbacks[Báo xong]"
    );
    let found = requests(&bundle);
    assert_eq!(found[2].url, "{{webhookUrl}}");
    assert_eq!(found[3].url, "{{địa_chỉ}}/xong");
    assert_eq!(rows(&found[3].params), ["id={{id}}"]);
    assert_eq!(found[3].auth.as_ref().unwrap().kind, "none");
}

#[test]
fn callbacks_to_one_address_are_all_kept() {
    let callback = |event: &str| {
        json!({ "{$request.body#/url}": { "post": { "requestBody": { "content": {
            "application/json": { "example": { "event": event } },
        } } } } })
    };
    let bundle = import_paths(json!({ "/a": {
        "post": { "callbacks": { "xong": callback("xong"), "hỏng": callback("hỏng") } },
        "put": { "callbacks": { "xong": callback("xong") } },
    } }));
    let children = &bundle.collections[0].children;
    assert_eq!(outline(children), "/a, /a, Callbacks[xong, hỏng]");
    let ids: std::collections::HashSet<_> =
        children[2].children.iter().map(|one| &one.id).collect();
    assert_eq!(ids.len(), 2);
}

#[test]
fn a_spec_of_webhooks_alone_has_no_server_to_miss() {
    let document = json!({ "openapi": "3.1.0", "webhooks": { "đơn mới": { "post": {} } } });
    let bundle = import_json(document, json!({}));
    let notes = notes(&bundle);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("webhookUrl"));
}

#[test]
fn importing_again_gives_exactly_the_same_thing() {
    let document = json!({
        "openapi": "3.0.0", "info": { "title": "A" }, "servers": [{ "url": "/a" }, { "url": "/b" }],
        "paths": operations(&[("/a/1", &["x"]), ("/a/1#hai", &["x"]), ("/a/2", &[])]),
    });
    let first = import_json(document.clone(), json!({}));
    assert_eq!(first, import_json(document.clone(), json!({})));
    let moved = import_json(document, json!({ "folders": "paths", "names": "address" }));
    let ids = |bundle: &Bundle| {
        let mut ids = vec![];
        bundle.collections[0].visit(&mut |tree| {
            if matches!(tree.doc.as_ref(), Doc::Request(_)) {
                ids.push(tree.id.clone());
            }
        });
        ids.sort();
        ids
    };
    assert_eq!(ids(&first), ids(&moved));
}

#[test]
fn what_is_broken_is_told_with_its_line_and_place() {
    let bundle = import(
        "openapi: 3.0.0\npaths:\n  /a:\n    get:\n      tags: [Thú]\n      summary: Xem\n\
         \x20     parameters: [{name: x}]\n\
         \x20     responses: {'200': {content: {application/json: {schema: {$ref: '#/không'}}}}}\n\
         \x20   post: [1]\n",
    );
    assert_eq!(outline(&bundle.collections[0].children), "Thú[Xem]");
    let notes = notes(&bundle);
    assert_eq!(
        notes[0],
        ": POST /a bị bỏ qua vì nội dung của nó không phải một nhóm (dòng 9)"
    );
    assert_eq!(
        notes[2..],
        [
            "Thú / Xem: Tham số thứ 1 bị bỏ qua: thiếu mục in cho biết nó nằm ở đâu (dòng 7)",
            "Thú / Xem: #/không không có trong đặc tả (dòng 8)",
        ]
    );
}

#[test]
fn deprecated_operations_can_stay_out() {
    let document = json!({ "openapi": "3.0.0", "paths": { "/a": {
        "get": { "deprecated": true, "operationId": "x", "summary": "Cũ" }, "put": { "operationId": "y" },
    } } });
    let names =
        |options: Value| outline(&import_json(document.clone(), options).collections[0].children);
    assert_eq!(names(json!({})), "Cũ (deprecated), y");
    assert_eq!(
        names(json!({ "names": "operationId" })),
        "x (deprecated), y"
    );
    assert_eq!(
        names(json!({ "names": "address", "deprecated": false })),
        "/a"
    );
}

#[test]
fn versions_that_cannot_be_read_say_so() {
    for (text, expected) in [
        (
            "{\"swaggerVersion\":\"1.2\",\"apis\":[]}",
            "app chưa đọc được Swagger 1.2, chỉ đọc được 2.0",
        ),
        (
            "openapi: 4.0.0",
            "app chưa đọc được OpenAPI 4.0.0, chỉ đọc được 3.0, 3.1 và 3.2",
        ),
        (
            "openapi: 3.0.0\npaths: {}",
            "đặc tả này không khai request nào",
        ),
        (
            "openapi: 3.0.0\npaths:\n  /a: 1",
            "đặc tả này không có request nào dùng được: /a không có request nào vì nội dung của nó \
             không phải một nhóm (dòng 3)",
        ),
    ] {
        let source = Source {
            name: "",
            bytes: text.as_bytes(),
        };
        let format = crate::formats()
            .iter()
            .find(|one| one.recognizes(&source))
            .unwrap();
        let values = Map::new();
        let chosen = Chosen::new(format.options(), &values);
        let error = format
            .read(&source, &chosen, &s1post_exchange::Alone)
            .unwrap_err();
        assert_eq!(error.message, expected);
    }
}
