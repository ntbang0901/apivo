use s1post_model::{
    BodyMode, Collection, FileSource, FormContent, Listen, Node, RequestDef, Settings,
};
use serde_json::{Value, json};

/// Every key and value of `part` must be in `whole`. Arrays must have the same length.
fn contains(whole: &Value, part: &Value, at: &str) {
    match (whole, part) {
        (Value::Object(whole), Value::Object(part)) => {
            for (key, value) in part {
                let found = whole
                    .get(key)
                    .unwrap_or_else(|| panic!("{at}.{key} was lost"));
                contains(found, value, &format!("{at}.{key}"));
            }
        }
        (Value::Array(whole), Value::Array(part)) => {
            assert_eq!(whole.len(), part.len(), "{at}");
            for (index, (whole, part)) in whole.iter().zip(part).enumerate() {
                contains(whole, part, &format!("{at}[{index}]"));
            }
        }
        _ => assert_eq!(whole, part, "{at}"),
    }
}

fn round_trip(value: &Value) -> Collection {
    let read = Collection::from_value(value).unwrap();
    let written = read.to_value();
    assert_eq!(Collection::from_value(&written).unwrap(), read);
    assert_eq!(
        Collection::parse(written.to_string().as_bytes()).unwrap(),
        read
    );
    read
}

fn item(collection: &Collection, at: usize) -> &s1post_model::Item {
    match &collection.nodes[at] {
        Node::Item(item) => item,
        Node::Folder(folder) => panic!("{} is a folder", folder.name),
    }
}

/// `x…` keys are unknown keys, placed at every level.
fn full() -> Value {
    json!({
        "info": {
            "_postman_id": "c-1", "name": "Đủ mọi thứ", "xinfo": 1, "version": {"major": 1},
            "description": {"content": "mô tả", "type": "text/markdown"},
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "xroot": {"a": [1, null]},
        "auth": {
            "type": "basic", "xauth": true,
            "basic": [
                {"key": "username", "value": "u", "type": "string", "xparam": 1},
                {"key": "password", "value": "{{p}}", "type": "string"}
            ],
            "bearer": [{"key": "token", "value": "t", "type": "string"}]
        },
        "event": [{
            "listen": "prerequest", "id": "e1", "xevent": 1,
            "script": {"id": "s1", "type": "text/javascript", "exec": ["a", "", "b"], "packages": {}}
        }],
        "variable": [
            {"key": "a", "value": "1", "type": "string", "description": "biến a", "xvar": 1},
            {"key": "a", "value": 2, "disabled": true, "xvar": 2},
            {"id": "old", "value": true}
        ],
        "protocolProfileBehavior": {"strictSSL": false, "xppb": null},
        "item": [
            {
                "name": "Folder", "id": "f-1", "description": "d", "xfolder": 1,
                "variable": [{"key": "v"}],
                "auth": {"type": "noauth"},
                "event": [{"listen": "test", "disabled": true, "script": {"exec": "một dòng", "src": "x.js"}}],
                "protocolProfileBehavior": {"followRedirects": false},
                "item": [{"name": "Rỗng", "item": [], "_postman_isSubFolder": true}]
            },
            {
                "name": "Request", "_postman_id": "i-1", "xitem": 1,
                "description": null,
                "protocolProfileBehavior": {"maxRedirects": 2},
                "response": [{"name": "200", "originalRequest": {"url": "x"}, "body": "{}"}],
                "request": {
                    "method": "purge", "xrequest": 1, "description": "d",
                    "header": [
                        {"key": "A", "value": "1", "type": "text", "description": "h", "xh": 1},
                        {"key": "B", "value": "", "disabled": true}
                    ],
                    "proxy": {"host": "p", "port": 1},
                    "certificate": {"name": "c", "xcert": 1},
                    "url": {
                        "raw": "https://u:p@h.com:444/a/:id?x=1&y#z", "protocol": "https",
                        "auth": {"user": "u", "password": "p"},
                        "host": ["h", "com"], "port": "444", "path": ["a", ":id"], "hash": "z",
                        "query": [
                            {"key": "x", "value": "1", "description": "q", "xq": 1},
                            {"key": "y", "value": null}
                        ],
                        "variable": [{"key": "id", "value": "5", "type": "string", "description": "mã", "xv": 1}],
                        "xurl": 1
                    },
                    "body": {
                        "mode": "formdata", "xbody": 1, "raw": "còn giữ",
                        "options": {"raw": {"language": "json", "xraw": 1}, "xoptions": 1},
                        "urlencoded": [{"key": "a", "value": "b", "xu": 1}],
                        "formdata": [
                            {"key": "t", "value": "v", "type": "text", "contentType": "text/csv", "xf": 1},
                            {"key": "f", "type": "file", "src": "/a.txt", "fileName": "b.txt"},
                            {"key": "g", "type": "file", "src": ["/a", "/b"], "uuid": "1"}
                        ],
                        "file": {"src": "/a.bin", "xfile": 1},
                        "graphql": {"query": "{a}", "variables": "{}", "operationName": "O", "xg": 1}
                    }
                }
            }
        ]
    })
}

#[test]
fn unknown_keys_survive_at_every_level() {
    let source = full();
    let written = round_trip(&source).to_value();
    let mut want = source.clone();
    // Three places are rewritten in the standard form, with the same meaning.
    want["item"][0]["event"][0]["script"]["exec"] = json!(["một dòng"]);
    want["item"][1]
        .as_object_mut()
        .unwrap()
        .remove("description");
    want["variable"][1]["key"] = json!("a");
    contains(&written, &want, "$");
    assert_eq!(written["variable"][2]["key"], json!("old"));
}

#[test]
fn reads_the_parts_of_a_full_collection() {
    let c = Collection::from_value(&full()).unwrap();
    assert_eq!(
        (c.id.as_deref(), c.name.as_str()),
        (Some("c-1"), "Đủ mọi thứ")
    );
    assert_eq!(c.events[0].listen, Listen::PreRequest);
    assert_eq!(c.events[0].source, "a\n\nb");
    assert_eq!(
        c.auth.as_ref().unwrap().text("username").as_deref(),
        Some("u")
    );
    assert_eq!(c.variables[2].key, "old");
    assert!(c.variables[1].disabled);
    let Node::Folder(folder) = &c.nodes[0] else {
        panic!()
    };
    assert_eq!(folder.auth.as_ref().unwrap().kind, "noauth");
    assert!(folder.events[0].disabled);
    assert!(matches!(&folder.nodes[0], Node::Folder(inner) if inner.nodes.is_empty()));
    let item = item(&c, 1);
    assert_eq!(item.id.as_deref(), Some("i-1"));
    assert_eq!(item.responses.len(), 1);
    assert_eq!(item.settings.0["maxRedirects"], json!(2));
    let body = item.request.body.as_ref().unwrap();
    assert_eq!(body.mode, Some(BodyMode::FormData));
    assert_eq!(body.language.as_deref(), Some("json"));
    assert_eq!(body.formdata[0].content, FormContent::Text("v".into()));
    assert_eq!(body.formdata[0].content_type.as_deref(), Some("text/csv"));
    assert_eq!(body.formdata[1].file_name.as_deref(), Some("b.txt"));
    assert_eq!(
        body.formdata[2].content,
        FormContent::Files(vec!["/a".into(), "/b".into()])
    );
    assert_eq!(body.file, Some(FileSource::Path("/a.bin".into())));
    assert_eq!(
        body.graphql.as_ref().unwrap().operation_name.as_deref(),
        Some("O")
    );
}

#[test]
fn accepts_every_shape_seen_in_real_files() {
    let c = round_trip(&json!({
        "name": "Thiếu info",
        "id": "root-id",
        "event": {"listen": "prerequest", "script": {"exec": "một chuỗi"}},
        "variable": {"a": "1"},
        "item": [
            {"name": "chuỗi URL", "request": "http://h.com/a"},
            {"name": "v2.0", "request": {
                "method": "POST", "url": "http://h.com/b?x=1",
                "header": "A: 1\nB:2\r\nkhông có dấu hai chấm\nC: x: y",
                "auth": {"type": "basic", "basic": {"username": "u", "password": 5, "showPassword": false}},
                "body": {"mode": "urlencoded", "urlencoded": "a=1&b&c=%20"}
            }},
            {"name": "header là object", "request": {
                "url": {"raw": "http://h.com", "host": "h.com", "path": "/x/y", "port": 81},
                "header": {"A": "1", "B": 2}, "body": "chỉ là chữ", "method": null
            }},
            {"name": "toàn null", "description": null, "event": null, "response": null, "request": {
                "url": null, "header": null, "body": null, "auth": null, "description": null
            }},
            {"name": "không có request"},
            {"name": "script", "request": "x", "event": [
                {"listen": "test", "script": "chuỗi"},
                {"listen": "test", "script": ["mảng", "dòng"]},
                {"listen": "lạ", "script": null}
            ]},
            {"name": "item là object", "item": {"name": "con", "request": "x"}},
            null
        ]
    }));
    assert_eq!(
        (c.id.as_deref(), c.name.as_str()),
        (Some("root-id"), "Thiếu info")
    );
    assert_eq!(c.events[0].source, "một chuỗi");
    assert_eq!(c.variables[0].key, "a");
    assert_eq!(c.nodes.len(), 7);

    assert_eq!(item(&c, 0).request.method, "GET");
    assert_eq!(item(&c, 0).request.url.text(), "http://h.com/a");

    let v2 = &item(&c, 1).request;
    let headers: Vec<_> = v2
        .headers
        .iter()
        .map(|h| (h.key.as_str(), h.value.as_deref()))
        .collect();
    assert_eq!(
        headers,
        [("A", Some("1")), ("B", Some("2")), ("C", Some("x: y"))]
    );
    assert_eq!(
        v2.auth.as_ref().unwrap().text("password").as_deref(),
        Some("5")
    );
    let form = &v2.body.as_ref().unwrap().urlencoded;
    assert_eq!(
        (form[1].key.as_str(), form[1].value.as_deref()),
        ("b", None)
    );
    assert_eq!(form[2].value.as_deref(), Some("%20"));

    let object = &item(&c, 2).request;
    assert_eq!(object.url.text(), "h.com:81/x/y");
    assert_eq!(object.headers[1].value.as_deref(), Some("2"));
    assert_eq!(object.method, "GET");
    let body = object.body.as_ref().unwrap();
    assert_eq!(
        (body.mode.clone(), body.raw.as_deref()),
        (Some(BodyMode::Raw), Some("chỉ là chữ"))
    );

    assert_eq!(item(&c, 3).request.body, None);
    assert_eq!(item(&c, 4).request.url.text(), "");
    let sources: Vec<_> = item(&c, 5)
        .events
        .iter()
        .map(|e| e.source.as_str())
        .collect();
    assert_eq!(sources, ["chuỗi", "mảng\ndòng", ""]);
    assert_eq!(item(&c, 5).events[2].listen, Listen::Other("lạ".into()));
    assert!(matches!(&c.nodes[6], Node::Folder(folder) if folder.nodes.len() == 1));
}

#[test]
fn values_of_a_known_key_in_an_unknown_shape_are_kept() {
    let source = json!({
        "info": {"name": "c", "description": "d"},
        "auth": {"basic": []}, "event": "gì đó", "protocolProfileBehavior": [1],
        "item": [{"name": "r", "response": "x", "request": {"url": "h", "header": 5, "body": 7}}]
    });
    let written = round_trip(&source).to_value();
    for key in ["auth", "event", "protocolProfileBehavior"] {
        assert_eq!(written[key], source[key]);
    }
    assert_eq!(written["item"][0]["response"], json!("x"));
    assert_eq!(written["item"][0]["request"]["header"], json!(5));
    assert_eq!(written["item"][0]["request"]["body"], json!(7));
}

#[test]
fn id_wins_over_the_old_id_in_any_order() {
    for text in [
        r#"{"item": [{"id": "new", "_postman_id": "old", "request": "h"}]}"#,
        r#"{"item": [{"_postman_id": "old", "id": "new", "request": "h"}]}"#,
    ] {
        let collection = Collection::parse(text.as_bytes()).unwrap();
        assert_eq!(item(&collection, 0).id.as_deref(), Some("new"));
        let written = collection.to_value();
        assert_eq!(written["item"][0]["_postman_id"], json!("old"));
    }
}

#[test]
fn never_rejects_an_unknown_auth_kind() {
    let request = RequestDef::from_value(&json!({
        "url": "h", "auth": {"type": "kiểu-lạ", "kiểu-lạ": [{"key": "a", "value": {"b": [1]}}]}
    }))
    .unwrap();
    let auth = request.auth.clone().unwrap();
    assert_eq!(
        (auth.kind.as_str(), &auth.params["a"]),
        ("kiểu-lạ", &json!({"b": [1]}))
    );
    assert_eq!(
        RequestDef::from_value(&request.to_value()).unwrap(),
        request
    );
}

#[test]
fn reads_both_schema_hosts_wrappers_and_encodings() {
    let make = |schema: &str| json!({"info": {"name": "Tên", "schema": schema}, "item": [{"name": "a", "request": "h"}]});
    let plain = make("https://schema.getpostman.com/json/collection/v2.1.0/collection.json");
    let want = Collection::from_value(&plain).unwrap();
    for schema in [
        "https://schema.postman.com/collection/v2.1.0/collection.json",
        "https://schema.getpostman.com/json/collection/v2.0.0/collection.json",
        "",
    ] {
        assert_eq!(Collection::from_value(&make(schema)).unwrap(), want);
    }
    assert_eq!(
        Collection::from_value(&json!({ "collection": plain })).unwrap(),
        want
    );

    let text = plain.to_string();
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let files: Vec<Vec<u8>> = vec![
        text.clone().into_bytes(),
        ["\u{feff}", &text].concat().into_bytes(),
        [0xfeff]
            .iter()
            .chain(&utf16)
            .flat_map(|u: &u16| u.to_le_bytes())
            .collect(),
        [0xfeff]
            .iter()
            .chain(&utf16)
            .flat_map(|u: &u16| u.to_be_bytes())
            .collect(),
        utf16.iter().flat_map(|u| u.to_le_bytes()).collect(),
    ];
    for (index, file) in files.iter().enumerate() {
        assert_eq!(Collection::parse(file).unwrap(), want, "file {index}");
    }
    assert!(
        want.to_value()["info"]["schema"]
            .as_str()
            .unwrap()
            .contains("v2.1.0")
    );
}

#[test]
fn explains_files_of_another_kind() {
    let error = |value: Value| Collection::from_value(&value).unwrap_err().to_string();
    assert!(error(json!({"name": "e", "values": []})).contains("environment"));
    assert!(error(json!({"id": "1", "name": "v1", "requests": [], "order": []})).contains("v1"));
    assert!(
        error(json!({"openapi": "3.0.0", "info": {"title": "x"}, "paths": {}})).contains("OpenAPI")
    );
    assert!(error(json!([1])).contains("collection"));
    assert!(error(json!({})).contains("collection"));
    assert!(Collection::parse(b"").is_err());
    assert!(
        Collection::parse(b"{")
            .unwrap_err()
            .to_string()
            .contains("JSON")
    );
}

#[test]
fn settings_are_inherited_key_by_key() {
    let settings = |value: Value| Settings(value.as_object().unwrap().clone());
    let child = settings(json!({"a": 1, "b": false}));
    let parent = settings(json!({"b": true, "c": 3}));
    let got = child.over(&parent);
    assert_eq!(got, settings(json!({"b": false, "c": 3, "a": 1})));
    assert_eq!(child.0.len(), 2);
}

#[test]
fn a_request_edited_by_a_script_reads_back_the_same() {
    let bodies = [
        json!(null),
        json!({}),
        json!({"mode": "raw", "raw": ""}),
        json!({"mode": "none"}),
        json!({"mode": "raw", "raw": {"a": 1}}),
        json!({"mode": "raw", "options": {"raw": {}}}),
        json!({"mode": "file", "file": {"content": "x"}}),
        json!({"mode": "file", "file": "/p"}),
        json!({"mode": "file", "file": {"src": null}}),
        json!({"mode": "file"}),
        json!({"mode": "graphql", "graphql": {"query": null, "variables": {"a": 1}}}),
        json!({"mode": "formdata", "formdata": [{"key": "f", "type": "file", "src": null}, {"key": "t"}]}),
        json!({"mode": "raw", "raw": "x", "disabled": true}),
    ];
    for body in bodies {
        let request =
            RequestDef::from_value(&json!({"url": "h.com/:id", "method": "", "body": body}))
                .unwrap();
        let again = RequestDef::from_value(&request.to_value()).unwrap();
        assert_eq!(again, request, "{body}");
    }
    assert!(RequestDef::from_value(&json!(5)).is_err());
}

#[test]
fn hand_built_values_survive_a_round_trip() {
    use s1post_model::*;
    let request = RequestDef {
        method: "get".into(),
        url: UrlDef {
            port: Some("{{p}}".into()),
            path: Some(vec![]),
            ..Default::default()
        },
        body: Some(BodyDef {
            mode: Some(BodyMode::Other("lạ".into())),
            graphql: Some(GraphQl::default()),
            ..Default::default()
        }),
        auth: Some(s1post_core::Auth::new("bearer")),
        ..Default::default()
    };
    assert_eq!(
        RequestDef::from_value(&request.to_value()).unwrap(),
        request
    );
    let empty = RequestDef::default();
    assert_eq!(RequestDef::from_value(&empty.to_value()).unwrap(), empty);
    let collection = Collection {
        name: "c".into(),
        nodes: vec![Node::Folder(Folder::default()), Node::Item(Box::default())],
        events: vec![Event {
            listen: Listen::Test,
            source: "a\r\nb\n".into(),
            disabled: false,
            extra: Extra::new(),
        }],
        ..Default::default()
    };
    assert_eq!(
        Collection::from_value(&collection.to_value()).unwrap(),
        collection
    );
}

#[test]
fn reading_time_grows_with_the_size_only() {
    let request = |i: usize| {
        json!({
            "name": format!("Request {i}"), "id": format!("{i}"),
            "event": [{"listen": "test", "script": {"type": "text/javascript", "exec": [
                "pm.test('ok', () => pm.response.to.have.status(200));", "// ghi chú", ""
            ]}}],
            "request": {
                "method": "POST",
                "header": [{"key": "Content-Type", "value": "application/json"}, {"key": "X", "value": "{{x}}"}],
                "url": {"raw": "{{base}}/a/:id?x=1", "host": ["{{base}}"], "path": ["a", ":id"],
                    "query": [{"key": "x", "value": "1"}], "variable": [{"key": "id", "value": "1"}]},
                "body": {"mode": "raw", "raw": "{\"a\": \"{{v}}\"}".repeat(4), "options": {"raw": {"language": "json"}}}
            },
            "response": [{"name": "ok", "code": 200, "header": [{"key": "a", "value": "b"}], "body": "x".repeat(500)}]
        })
    };
    let time_for = |folders: usize| {
        let folder =
            |f| json!({"name": format!("F{f}"), "item": (0..100).map(request).collect::<Vec<_>>()});
        let items: Vec<_> = (0..folders).map(folder).collect();
        let text = json!({"info": {"name": "to"}, "item": items}).to_string();
        let start = std::time::Instant::now();
        let collection = Collection::parse(text.as_bytes()).unwrap();
        let took = start.elapsed();
        assert_eq!(collection.nodes.len(), folders);
        (text.len(), took)
    };
    let ((_, few), (size, many)) = (time_for(6), time_for(48));
    assert!(size > 5 << 20, "{size}");
    // Eight times the size. Comparing the two sizes keeps a slow or busy machine from failing the test.
    assert!(many < few * 24, "{few:?} then {many:?}");
}

#[test]
fn extra_keys_stay_with_their_own_duplicate_variable() {
    let source = json!({"info": {"name": "c"}, "item": [{"name": "r", "request": {"url": {
        "host": "h", "path": [":id", ":id"],
        "variable": [{"key": "id", "value": "1"}, {"key": "id", "value": "2", "description": "mã"}]
    }}}], "variable": [
        {"key": "a", "value": "cũ", "disabled": true},
        {"key": "a", "value": "mới", "description": "đang dùng"},
        {"key": "a", "value": "x"},
        {"key": "a", "value": "y", "description": "cuối"}
    ]});
    let written = round_trip(&source).to_value();
    assert_eq!(written["variable"], source["variable"]);
    assert_eq!(
        written["item"][0]["request"]["url"]["variable"],
        source["item"][0]["request"]["url"]["variable"]
    );
}

#[test]
fn deleted_variables_do_not_come_back() {
    let mut collection = round_trip(&json!({"item": [], "variable": [
        {"key": "a", "value": "1", "description": "biến a"}, {"key": "b", "value": "2"}
    ]}));
    collection.variables.remove(0);
    assert_eq!(
        collection.to_value()["variable"],
        json!([{"key": "b", "value": "2"}])
    );
    collection.variables.clear();
    assert_eq!(collection.to_value().get("variable"), None);
}

#[test]
fn deep_folders_are_read_or_explained_but_never_crash() {
    let nested = |depth: usize| {
        let open = r#"{"name": "f", "item": ["#.repeat(depth);
        let text = format!("{open}{}", "]}".repeat(depth));
        Collection::parse(text.as_bytes())
    };
    let collection = nested(60).unwrap();
    let again = Collection::parse(collection.to_value().to_string().as_bytes()).unwrap();
    assert_eq!(again, collection);
    for depth in [70, 100_000] {
        let error = nested(depth).unwrap_err().to_string();
        assert!(error.contains("too deeply"), "{error}");
    }
}

/// JavaScript can write half of an emoji surrogate pair, and turns it into U+FFFD when sending.
#[test]
fn half_an_emoji_does_not_block_the_whole_file() {
    let text = r#"{"info": {"name": "c"}, "item": [{"name": "a\\ud83d \ud83d\ude00", "request": "h",
        "response": [{"body": "x\ud83d"}, {"body": "\uDE00\uD83D\n"}, {"body": "\ud83d\ud83d\ude00"}]}]}"#;
    let collection = Collection::parse(text.as_bytes()).unwrap();
    let item = item(&collection, 0);
    assert_eq!(item.name, "a\\ud83d 😀");
    let bodies: Vec<_> = item.responses.iter().map(|r| r["body"].clone()).collect();
    assert_eq!(bodies, ["x\u{fffd}", "\u{fffd}\u{fffd}\n", "\u{fffd}😀"]);
}

#[test]
fn json_errors_say_where_in_vietnamese() {
    let error = Collection::parse(b"{\n \"item\": [,]}").unwrap_err();
    assert_eq!(
        error.to_string(),
        "the file is not valid JSON: error at line 2, column 11"
    );
}

/// ES modules and package scripts carry another `type`; changing it changes how they run.
#[test]
fn a_script_keeps_its_own_type() {
    let script = |kind: &str| {
        let event = json!({"listen": "test", "script": {"type": kind, "exec": ["a"]}});
        let file = json!({"info": {"name": "c"}, "item": [], "event": [event]});
        round_trip(&file).to_value()["event"][0]["script"]["type"].clone()
    };
    assert_eq!(script("text/x-khac"), json!("text/x-khac"));
    assert_eq!(script("text/javascript"), json!("text/javascript"));
}

#[test]
fn auth_values_are_written_with_their_type() {
    let request = json!({"url": "h", "auth": {"type": "oauth1", "oauth1": {
        "consumerKey": "k", "addParamsToHeader": true, "tokens": [1]
    }}});
    let written = RequestDef::from_value(&request).unwrap().to_value();
    let kinds: Vec<_> = written["auth"]["oauth1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["key"].as_str().unwrap(), p["type"].as_str().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("consumerKey", "string"),
            ("addParamsToHeader", "boolean"),
            ("tokens", "any")
        ]
    );
}

#[test]
fn a_form_part_without_a_type_is_a_file_only_when_it_has_just_a_path() {
    let part = |value: Value| {
        let body = json!({"mode": "formdata", "formdata": [value]});
        let request = RequestDef::from_value(&json!({"url": "h", "body": body})).unwrap();
        request.body.unwrap().formdata.remove(0).content
    };
    assert_eq!(
        part(json!({"key": "f", "src": "/a"})),
        FormContent::Files(vec!["/a".into()])
    );
    assert_eq!(
        part(json!({"key": "f", "src": null, "value": "v"})),
        FormContent::Text("v".into())
    );
}

#[test]
fn a_file_part_can_carry_its_content() {
    let read = |part: &Value| {
        let body = json!({"mode": "formdata", "formdata": [part]});
        RequestDef::from_value(&json!({"url": "h", "body": body})).unwrap()
    };
    let inline = json!({"key": "f", "type": "file", "value": "eGlu", "fileName": "x.txt"});
    let request = read(&inline);
    let part = &request.body.as_ref().unwrap().formdata[0];
    assert_eq!(part.content, FormContent::Inline("eGlu".into()));
    assert_eq!(request.to_value()["body"]["formdata"][0], inline);

    // When there is `src`, the chosen file wins.
    let both = read(&json!({"key": "f", "type": "file", "value": "eGlu", "src": "/a"}));
    let part = &both.body.unwrap().formdata[0];
    assert_eq!(part.content, FormContent::Files(vec!["/a".into()]));
    assert_eq!(part.extra["value"], "eGlu");
}

#[test]
fn an_empty_text_body_has_no_rows() {
    let request = json!({"url": "h?", "body": {"mode": "urlencoded", "urlencoded": ""}});
    let request = RequestDef::from_value(&request).unwrap();
    assert!(request.body.unwrap().urlencoded.is_empty());
}
