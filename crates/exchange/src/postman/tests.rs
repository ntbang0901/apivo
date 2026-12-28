use s1post_store::{BodyKind, Doc, RequestDoc, Tree};
use serde_json::{Value, json};

use crate::{
    Bundle,
    testing::{Files, format_of, read},
};

fn read_value(name: &str, value: &Value) -> Bundle {
    read(name, value.to_string().as_bytes()).unwrap()
}

/// Names of the items in tree order, folders ending with `/`.
pub(super) fn outline(tree: &Tree) -> Vec<String> {
    let mut names = vec![];
    tree.visit(&mut |tree| {
        let name = tree.doc.name();
        names.push(match &*tree.doc {
            Doc::Folder(_) => format!("{name}/"),
            _ => name.to_owned(),
        });
    });
    names
}

fn request<'a>(tree: &'a Tree, name: &str) -> &'a RequestDoc {
    fn find<'a>(tree: &'a Tree, name: &str) -> Option<&'a RequestDoc> {
        match &*tree.doc {
            Doc::Request(doc) if doc.name == name => Some(doc),
            _ => tree.children.iter().find_map(|child| find(child, name)),
        }
    }
    find(tree, name).unwrap_or_else(|| panic!("no request {name}"))
}

fn notes(bundle: &Bundle) -> Vec<(&str, &str)> {
    bundle
        .notes
        .iter()
        .map(|note| (note.place.as_str(), note.text.as_str()))
        .collect()
}

fn small() -> Value {
    json!({
        "info": { "_postman_id": "c1", "name": "Cửa hàng 😀", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
        "item": [
            { "name": "Sách", "item": [{ "name": "Tìm", "id": "r1", "request": "https://a.vn/tim?q=1" }] },
            { "name": "", "request": { "method": "POST", "url": "https://a.vn", "body": { "mode": "raw", "raw": "{\"n\": 9007199254740993}" } } },
        ],
        "variable": [{ "key": "số", "value": 9_007_199_254_740_993_i64 }],
    })
}

#[test]
fn a_v2_collection_keeps_its_ids_and_its_order() {
    let bundle = read_value("a.json", &small());
    let tree = &bundle.collections[0];
    assert_eq!(tree.id, "c1");
    assert_eq!(outline(tree), ["Cửa hàng 😀", "Sách/", "Tìm", ""]);
    assert_eq!(request(tree, "Tìm").params[0].name, "q");
    assert_eq!(request(tree, "").body.text, "{\"n\": 9007199254740993}");
    let Doc::Collection(doc) = &*tree.doc else {
        panic!()
    };
    assert_eq!(
        doc.variables[0].value,
        Some(json!(9_007_199_254_740_993_i64))
    );
    assert_eq!(bundle.notes, []);
}

#[test]
fn the_wrapper_of_the_web_api_and_other_encodings_are_accepted() {
    let wrapped = json!({ "collection": small() });
    assert_eq!(read_value("", &wrapped).collections[0].id, "c1");
    let utf16: Vec<u8> = format!("\u{feff}{}", small())
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(
        outline(&read("a.json", &utf16).unwrap().collections[0]).len(),
        4
    );
}

#[test]
fn a_truncated_collection_says_where_it_breaks() {
    let text = "{\n  \"info\": { \"name\": \"a\" },\n  \"item\": [\n    { \"name\": ";
    let error = read("hỏng.json", text.as_bytes()).unwrap_err();
    assert_eq!(error.at, Some((4, 14)));
}

#[test]
fn things_that_cannot_be_carried_over_are_listed_with_their_place() {
    let bundle = read_value(
        "a.json",
        &json!({
            "info": { "name": "C" },
            "variable": [
                { "key": "apiKey", "value": "abc" },
                { "key": "token", "value": "x", "type": "secret" },
                { "key": "password", "value": "{{vault}}" },
            ],
            "item": [{
                "name": "F",
                "variable": [{ "key": "a", "value": "1" }],
                "item": [
                    {
                        "name": "R",
                        "event": [
                            { "listen": "test", "disabled": true, "script": { "exec": "cũ()" } },
                            { "listen": "lạ", "script": { "exec": "x()" } },
                        ],
                        "request": {
                            "url": "https://a.vn",
                            "auth": { "type": "bearer", "bearer": [{ "key": "token", "value": "abc" }] },
                            "body": { "mode": "tương-lai" },
                        },
                    },
                    {
                        "name": "OAuth",
                        "request": {
                            "url": "https://a.vn",
                            "auth": { "type": "oauth2", "oauth2": [{ "key": "addTokenTo", "value": "header" }, { "key": "accessToken", "value": "{{t}}" }] },
                        },
                    },
                ],
            }],
        }),
    );
    let places: Vec<&str> = notes(&bundle).iter().map(|(place, _)| *place).collect();
    assert_eq!(places, ["F", "F / R", "F / R", "F / R", "F / R", "C"]);
    let all = format!("{:?}", bundle.notes);
    assert!(all.contains("auth settings: 1"), "{all}");
    assert!(all.contains("variable apiKey looks"), "{all}");
    assert!(
        !all.contains("abc"),
        "the note must not repeat the value: {all}"
    );
}

fn first_generation() -> Value {
    json!({
        "id": "v1",
        "name": "Đời đầu",
        "order": ["r2"],
        "folders_order": ["f1"],
        "folders": [
            { "id": "f2", "name": "Con", "order": ["r1"], "folders_order": ["f1"] },
            { "id": "f1", "name": "Cha", "order": [], "folders_order": ["f2"], "auth": { "type": "noauth" } },
            { "id": "f3", "name": "Không ai nhắc tới", "order": [] },
        ],
        "requests": [
            {
                "id": "r1", "name": "Gửi đơn", "method": "POST",
                "url": "https://a.vn/don/:ma?x=1",
                "queryParams": [{ "key": "x", "value": "1", "enabled": true }, { "key": "tắt", "value": "2", "enabled": false }],
                "pathVariables": { "ma": "42" },
                "headers": "Accept: text/plain\n//X-Cu: 1\n",
                "dataMode": "raw", "rawModeData": "{\"a\": 1}",
                "dataOptions": { "raw": { "language": "json" } },
                "preRequestScript": "trước()", "tests": "sau()",
                "currentHelper": "basicAuth",
                "helperAttributes": { "id": "basic", "username": "lan", "password": "{{mk}}" },
                "responses_order": ["m2", "m1"],
                "responses": [
                    { "id": "m1", "name": "Hỏng", "responseCode": { "code": 500, "name": "Lỗi" }, "text": "" },
                    {
                        "id": "m2", "name": "Được", "responseCode": { "code": 201, "name": "Created" },
                        "headers": [{ "key": "X", "value": "y" }], "text": "xong", "language": "json",
                        "request": "{\"url\": \"https://a.vn/cu\", \"method\": \"PUT\", \"dataMode\": \"params\", \"data\": []}",
                    },
                ],
            },
            {
                "id": "r2", "name": "Tải lên", "method": "PUT", "url": "https://a.vn/anh",
                "headerData": [{ "key": "A", "value": "b", "enabled": false }],
                "dataMode": "params",
                "data": [{ "key": "anh", "value": ["a.png"], "type": "file" }, { "key": "ghi chú", "value": "x", "type": "text", "enabled": false }],
                "events": [{ "listen": "test", "script": { "exec": ["a()", "b()"] } }],
            },
            { "id": "r3", "name": "Lạc", "method": "GET", "url": "", "folder": "f3" },
            { "id": "r4", "name": "Rất cũ", "method": "POST", "url": "a.vn", "dataMode": "raw", "data": "thân" },
        ],
        "variables": [{ "key": "mk", "value": "1", "type": "any" }],
    })
}

#[test]
fn a_v1_collection_becomes_the_same_shape_as_v2() {
    let bundle = read_value("cu.json", &first_generation());
    let tree = &bundle.collections[0];
    assert_eq!(tree.id, "v1");
    assert_eq!(
        outline(tree),
        [
            "Đời đầu",
            "Cha/",
            "Con/",
            "Gửi đơn",
            "Tải lên",
            "Không ai nhắc tới/",
            "Lạc",
            "Rất cũ"
        ]
    );

    let sent = request(tree, "Gửi đơn");
    assert_eq!(
        (sent.method.as_str(), sent.url.as_str()),
        ("POST", "https://a.vn/don/:ma")
    );
    let params: Vec<_> = sent
        .params
        .iter()
        .map(|one| (one.name.as_str(), one.enabled))
        .collect();
    assert_eq!(params, [("x", true), ("tắt", false)]);
    assert_eq!(sent.path_params[0].value.as_deref(), Some("42"));
    let headers: Vec<_> = sent
        .headers
        .iter()
        .map(|one| (one.name.as_str(), one.enabled))
        .collect();
    assert_eq!(headers, [("Accept", true), ("X-Cu", false)]);
    assert_eq!(
        (sent.body.kind, sent.body.text.as_str()),
        (BodyKind::Json, "{\"a\": 1}")
    );
    assert_eq!(sent.scripts.before_request, "trước()");
    assert_eq!(sent.scripts.after_response, "sau()");
    let auth = sent.auth.as_ref().unwrap();
    assert_eq!(
        (auth.kind.as_str(), &auth.params["username"]),
        ("basic", &json!("lan"))
    );

    let examples: Vec<_> = sent
        .examples
        .iter()
        .map(|one| (one.name.as_str(), one.response.status))
        .collect();
    assert_eq!(examples, [("Được", 201), ("Hỏng", 500)]);
    assert_eq!(sent.examples[0].request.as_ref().unwrap().method, "PUT");
    assert_eq!(sent.examples[0].response.body, "xong");

    let upload = request(tree, "Tải lên");
    assert_eq!(upload.body.kind, BodyKind::Multipart);
    assert_eq!(upload.body.parts[0].files, ["a.png"]);
    assert!(!upload.body.parts[1].enabled);
    assert!(!upload.headers[0].enabled);
    assert_eq!(upload.scripts.after_response, "a()\nb()");
    assert_eq!(request(tree, "Rất cũ").body.text, "thân");
}

#[test]
fn environments_and_globals_are_told_apart() {
    let environment = json!({
        "id": "e1", "name": "Thử 😀",
        "values": [
            { "key": "host", "value": "a.vn", "type": "default", "enabled": true },
            { "key": "mật khẩu", "value": "s3", "type": "secret", "enabled": false },
        ],
        "_postman_variable_scope": "environment",
    });
    for value in [environment.clone(), json!({ "environment": environment })] {
        let bundle = read_value("moi-truong.json", &value);
        let doc = &bundle.environments[0];
        assert_eq!(
            (doc.name.as_str(), &doc.extra[crate::ENVIRONMENT_ID]),
            ("Thử 😀", &json!("e1"))
        );
        assert_eq!(
            (doc.variables[1].secret, doc.variables[1].enabled),
            (true, false)
        );
        assert_eq!(bundle.globals, []);
    }

    let values = json!([{ "key": "a", "value": "1" }]);
    let globals = json!({ "values": values, "_postman_variable_scope": "globals" });
    for value in [globals, values] {
        let bundle = read_value("globals.json", &value);
        assert_eq!(bundle.globals[0].name, "a");
        assert_eq!(bundle.environments, []);
    }

    let yaml = "name: Thử\nvalues:\n  - key: host\n    value: a.vn\n    enabled: true\n";
    let bundle = read("thu.environment.yaml", yaml.as_bytes()).unwrap();
    assert_eq!(bundle.environments[0].variables[0].name, "host");
    let bundle = read("workspace.globals.yaml", yaml.as_bytes()).unwrap();
    assert_eq!(bundle.globals[0].name, "host");
}

#[test]
fn a_data_dump_brings_everything_and_reports_the_rest() {
    let bundle = read_value(
        "Backup.postman_dump.json",
        &json!({
            "version": 1,
            "collections": [small(), first_generation(), { "name": "Hỏng" }],
            "environments": [{ "name": "E", "values": [] }],
            "headerPresets": [
                { "id": "h", "name": "Bộ chung", "headers": [] },
                { "id": "k", "name": "Đăng nhập", "headers": [
                    { "key": "Authorization", "value": "Bearer ghi-thang", "enabled": true },
                    { "key": "X-Kênh", "value": "web", "description": "kênh", "enabled": false },
                    { "key": "", "value": "" },
                ] },
            ],
            "globals": [{ "key": "g", "value": "1", "enabled": true }],
        }),
    );
    let names: Vec<&str> = bundle
        .collections
        .iter()
        .map(|tree| tree.doc.name())
        .collect();
    assert_eq!(names, ["Cửa hàng 😀", "Đời đầu"]);
    assert_eq!((bundle.environments.len(), bundle.globals.len()), (1, 1));
    let places: Vec<&str> = notes(&bundle).iter().map(|(place, _)| *place).collect();
    assert_eq!(places, ["Hỏng", "Bộ chung", "Đăng nhập"]);
    let [preset] = &bundle.header_presets[..] else {
        panic!("{:?}", bundle.header_presets);
    };
    assert_eq!(preset.name, "Đăng nhập");
    let rows: Vec<_> = preset
        .headers
        .iter()
        .map(|row| (row.name.as_str(), row.value.as_deref(), row.enabled))
        .collect();
    assert_eq!(
        rows,
        [
            ("Authorization", Some("Bearer ghi-thang"), true),
            ("X-Kênh", Some("web"), false),
        ]
    );
}

/// An environment in the same file overrides collection variables, so a pasted token must not share a name with it.
#[test]
fn a_token_in_a_dump_avoids_the_environments_of_the_dump() {
    let bundle = read_value(
        "Backup.postman_dump.json",
        &json!({
            "version": 1,
            "collections": [{
                "info": { "name": "A", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
                "item": [],
                "auth": { "type": "oauth2", "oauth2": [{ "key": "accessToken", "value": "tu-file" }] },
            }],
            "environments": [{ "name": "E", "values": [{ "key": "oauth_token", "value": "của tôi" }] }],
        }),
    );
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    let names: Vec<&str> = doc.variables.iter().map(|one| &*one.name).collect();
    assert_eq!(names, ["oauth_token_2"]);
}

#[test]
fn a_folder_of_yaml_files_becomes_one_collection() {
    let files = Files::new(&[
        (
            ".resources/definition.yaml",
            "$kind: collection\nname: Người dùng\nvariables:\n  - key: baseUrl\n    value: https://a.vn\n  - key: token\n    secret: true\nauth:\n  type: bearer\n  credentials:\n    - key: token\n      value: '{{token}}'\n",
        ),
        (
            "Chat.request.yaml",
            "$kind: websocket-request\nurl: wss://a.vn\n",
        ),
        ("Hỏng.request.yaml", "$kind: http-request\nurl: [\n"),
        (
            "Users/.resources/definition.yaml",
            "$kind: collection\norder: 2\n",
        ),
        (
            "Users/Tạo.request.yaml",
            "$kind: http-request\nmethod: POST\nurl: '{{baseUrl}}/users?a=1'\norder: 2\nqueryParams:\n  a: '1'\nheaders:\n  - key: A\n    value: b\n    disabled: true\nauth:\n  type: inherit\nbody:\n  type: json\n  content: '{\"tên\":\"Lan\"}'\nscripts:\n  - type: afterResponse\n    code: |-\n      pm.test('được', () => {});\nsettings:\n  strictSSL: false\n  disabledSystemHeaders: [Accept]\n",
        ),
        (
            "Users/.resources/Tạo.resources/examples/Xong.example.yaml",
            "$kind: http-example\nresponse:\n  statusCode: 201\n  statusText: Created\n  headers:\n    X: y\n  body:\n    type: json\n    content: '{}'\n",
        ),
        (
            "Users/Hỏi.request.yaml",
            "$kind: graphql-request\nname: Hỏi gì đó\nurl: https://a.vn/g\norder: 1\nquery: '{ a }'\n",
        ),
        ("README.md", "không liên quan"),
    ]);
    let bundle = files
        .read("definition.yaml", ".resources/definition.yaml")
        .unwrap();
    let tree = &bundle.collections[0];
    assert_eq!(outline(tree), ["Người dùng", "Users/", "Hỏi gì đó", "Tạo"]);
    let created = request(tree, "Tạo");
    assert_eq!(
        (created.method.as_str(), created.url.as_str()),
        ("POST", "{{baseUrl}}/users")
    );
    assert_eq!(created.params.len(), 1);
    assert!(!created.headers[0].enabled);
    assert_eq!(created.auth, None);
    assert_eq!(created.body.kind, BodyKind::Json);
    assert!(created.scripts.after_response.starts_with("pm.test"));
    assert_eq!(created.settings.verify_tls, Some(false));
    assert_eq!(created.settings.hidden_headers, ["accept"]);
    assert_eq!(
        (
            created.examples[0].name.as_str(),
            created.examples[0].response.status
        ),
        ("Xong", 201)
    );
    assert_eq!(request(tree, "Hỏi gì đó").body.query, "{ a }");
    let places: Vec<&str> = notes(&bundle).iter().map(|(place, _)| *place).collect();
    assert_eq!(places, ["token", "Chat", "Hỏng.request.yaml"]);
}

#[test]
fn a_token_pasted_into_a_folder_of_yaml_files_does_not_stay_in_the_workspace() {
    let files = Files::new(&[
        (
            ".resources/definition.yaml",
            "$kind: collection\nname: Người dùng\n",
        ),
        (
            "Xem.request.yaml",
            "$kind: http-request\nurl: https://a.vn\nauth:\n  type: oauth2\n  credentials:\n    - key: accessToken\n      value: song-cua-toi-77\n",
        ),
    ]);
    let bundle = files
        .read("definition.yaml", ".resources/definition.yaml")
        .unwrap();
    let auth = request(&bundle.collections[0], "Xem").auth.clone().unwrap();
    assert_eq!(auth.params["accessToken"], "{{oauth_token}}");
}

#[test]
fn one_yaml_request_stands_alone() {
    let text = "$kind: http-request\nurl: https://a.vn\n";
    let bundle = read("Lấy sách.request.yaml", text.as_bytes()).unwrap();
    assert_eq!(bundle.requests[0].name, "Lấy sách");
    assert_eq!(bundle.collections, []);
}

#[test]
fn files_of_other_programs_are_left_alone() {
    for (name, text) in [
        (
            "package.json",
            r#"{"name": "a", "version": "1", "scripts": {}}"#,
        ),
        (
            "openapi.json",
            r#"{"openapi": "3.1.0", "info": {"title": "a"}, "paths": {}}"#,
        ),
        ("tsconfig.json", r#"{"compilerOptions": {}}"#),
        ("list.json", "[1, 2, 3]"),
        ("data.json", r#"[{"id": 1, "name": "a"}]"#),
        ("other.json", r#"{"collection": "sách", "requests": 3}"#),
        ("deploy.yaml", "kind: Deployment\nmetadata:\n  name: a\n"),
        ("notes.txt", "xin chào"),
        ("", "wget https://a.vn"),
        ("", ""),
    ] {
        assert_eq!(format_of(name, text.as_bytes()), None, "{name}");
    }
}

#[test]
fn rare_ways_of_writing_do_not_lose_data_or_expose_secrets() {
    let bundle = read_value(
        "a.json",
        &json!({
            "info": { "name": "C" },
            "variable": [{ "key": "mk", "value": "x", "secret": true }],
            "item": [{
                "name": "R",
                "request": { "url": {
                    "raw": "{{h}}/a?next=https://b.vn/",
                    "protocol": "{{h}}/a?next=https",
                    "host": ["b", "vn"],
                    "path": [""],
                    "query": [{ "key": "next", "value": "https://b.vn/" }],
                } },
                "response": [{ "name": "E", "body": { "mode": "raw", "raw": "xong" } }],
            }],
        }),
    );
    let tree = &bundle.collections[0];
    let Doc::Collection(doc) = &*tree.doc else {
        panic!()
    };
    assert!(doc.variables[0].secret);
    let request = request(tree, "R");
    assert_eq!(request.url, "{{h}}/a");
    assert_eq!(request.params.len(), 1);
    assert_eq!(request.examples[0].response.body, "xong");
}

#[test]
fn settings_of_other_apps_are_not_mistaken_for_variables() {
    for text in [
        r#"{"values": {"image": "nginx"}}"#,
        r#"{"values": ["a", "b"]}"#,
        r#"{"environment": "production"}"#,
        r#"{"environment": {"PATH": "/bin"}}"#,
        r#"{"globals": {"window": true}}"#,
        r#"[1, 2]"#,
    ] {
        assert_eq!(format_of("x.json", text.as_bytes()), None, "{text}");
    }
    for text in [
        r#"{"id": "e", "name": "Thử", "values": [{"key": "a", "enabled": true}]}"#,
        r#"{"name": "Trống", "values": []}"#,
        r#"{"environment": {"name": "Thử", "values": [{"key": "a", "value": "1"}]}}"#,
        r#"[{"key": "a", "value": "1"}, {"key": "b", "value": {}}]"#,
    ] {
        let format = format_of("x.json", text.as_bytes());
        assert_eq!(format, Some("postman-environment"), "{text}");
    }
}

#[test]
fn broken_globals_do_not_take_the_whole_dump_with_them() {
    let bundle = read_value(
        "dump.json",
        &json!({ "collections": [small()], "environments": [], "globals": 1 }),
    );
    assert_eq!(bundle.collections.len(), 1);
    assert!(notes(&bundle)[0].1.contains("global variables"));
}
