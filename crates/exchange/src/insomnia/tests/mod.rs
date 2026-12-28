use s1post_store::{BodyKind, Doc, PartKind};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::testing::*;

const V4: &str = include_str!("../../../tests/fixtures/insomnia/export-v4.json");
const V5: &str = include_str!("../../../tests/fixtures/insomnia/export-v5.yaml");

#[test]
fn a_v4_export_keeps_folders_order_variables_and_auth() {
    assert_eq!(format_of("x.json", V4.as_bytes()), Some("insomnia"));
    let bundle = read("x.json", V4.as_bytes()).unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Cửa hàng 🛒",
            "Cửa hàng 🛒 / Đăng nhập",
            "Cửa hàng 🛒 / Đơn hàng",
            "Cửa hàng 🛒 / Đơn hàng / Danh sách",
            "Cửa hàng 🛒 / Đơn hàng / Tải ảnh",
            "Cửa hàng 🛒 / GraphQL",
            "Cửa hàng 🛒 / Lạ",
            "Cửa hàng 🛒 / Untitled",
        ]
    );
    assert_eq!(
        collection_variables(&bundle),
        [
            "base_url=__BASE__",
            "api.version=v1",
            "shared=chung",
            "page=2",
            "password*=mat-khau-kho-doan-55",
            "clientSecret*=bi-mat-cua-app-1234",
        ]
    );
    let environment = &bundle.environments[0];
    assert_eq!(environment.name, "Thử");
    assert_eq!(environment.color, "#ff0000");
    assert_eq!(
        variables(&environment.variables),
        ["token*=tok-moi-truong-thu-92x", "shared=thử"]
    );

    let login = request(&bundle, "Đăng nhập");
    assert_eq!(login.auth.as_ref().unwrap().kind, "none");
    assert_eq!(
        login.body.text,
        r#"{"user": "lan", "id": "{{$guid}}", "at": "{{$timestamp}}"}"#
    );
    let list = request(&bundle, "Danh sách");
    assert_eq!((list.method.as_str(), list.auth.as_ref()), ("GET", None));
    assert_eq!(list.url, "{{base_url}}/{{api.version}}/orders");
    let params: Vec<_> = list
        .params
        .iter()
        .map(|one| {
            (
                one.name.as_str(),
                one.value.as_deref().unwrap(),
                one.enabled,
            )
        })
        .collect();
    assert_eq!(
        params,
        [
            ("sort", "new", true),
            ("page", "{{page}}", true),
            ("off", "x", false)
        ]
    );
    let session = list.headers[0].value.as_deref().unwrap();
    assert!(
        session.starts_with("{{$response('Đăng nhập #")
            && session.ends_with("', '$.session', 'auto')}}"),
        "{session}"
    );
    assert!(list.scripts.after_response.contains("pm.test('mã 200'"));

    let upload = request(&bundle, "Tải ảnh");
    assert_eq!(upload.body.kind, BodyKind::Multipart);
    assert_eq!(upload.body.parts[0].value, "{{?Ghi chú=gấp}}");
    assert_eq!(upload.body.parts[1].kind, PartKind::File);
    assert_eq!(upload.body.parts[1].files, ["/tmp/a.png"]);
    assert_eq!(upload.path_params[0].name, "id");
    assert!(upload.headers.is_empty());
    assert_eq!(upload.settings.follow_redirects, Some(false));
    assert_eq!(upload.settings.use_cookies, Some(false));
    assert_eq!(
        upload.auth.as_ref().unwrap().params["password"],
        "{{password}}"
    );

    let graphql = request(&bundle, "GraphQL");
    assert_eq!(graphql.body.query, "query { me }");
    let auth = &graphql.auth.as_ref().unwrap().params;
    assert_eq!(auth["grant_type"], "client_credentials");
    assert_eq!(auth["clientSecret"], "{{clientSecret}}");

    let folder = outline(&bundle)
        .into_iter()
        .find_map(|(_, doc)| match doc {
            Doc::Folder(folder) => Some(folder.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(folder.auth.unwrap().params["token"], "{{token}}");
    assert_eq!(folder.headers[0].value.as_deref(), Some("{{shared}}"));
    assert_eq!(
        folder.scripts.before_request,
        "pm.environment.set('from_folder', 'có');"
    );
    assert!(!written(&bundle).contains("tok-moi-truong-thu-92x"));
}

#[test]
fn what_cannot_be_converted_is_kept_and_named() {
    let bundle = read("x.json", V4.as_bytes()).unwrap();
    let odd = request(&bundle, "Lạ");
    assert_eq!(
        odd.url,
        "{% os 'hostname' %}/{{vault:api}}/{{a | upper}}/{{ _.a + 1 }}"
    );
    assert_eq!(
        odd.headers[0].value.as_deref(),
        Some(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad|{{shared | base64}}"
        )
    );
    let notes = notes(&bundle).join("\n");
    for words in [
        "Lạ: “{% os 'hostname' %}”",
        "Lạ: “{{ _.a + 1 }}”",
        "Lạ: value api is in Insomnia's vault",
        "Lạ: auth type netrc is not supported",
        "gRPC: gRPC requests cannot be imported yet",
        "cookies in the cookie jar were not imported (1)",
        "folder variable page was moved up to the collection",
    ] {
        assert!(notes.contains(words), "{words}: {notes}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_imported_requests_run_with_their_tests() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({ "session": "s-1" })));
    server.reply("/v1/orders", Reply::json(&json!({ "items": [] })));
    let mut bundle = read("x.json", V4.as_bytes()).unwrap();
    bundle.collections[0].children.truncate(2);
    let results = run(&bundle, &server).await;
    assert_eq!(results, ["+mã 200", "+có đơn"]);
    let sent = &server.requests()[1];
    assert_eq!(
        sent.header("Authorization"),
        Some("Bearer tok-moi-truong-thu-92x")
    );
    assert_eq!(sent.header("X-Folder"), Some("thử"));
}

#[test]
fn a_v5_file_becomes_the_same_shape() {
    assert_eq!(format_of("x.yaml", V5.as_bytes()), Some("insomnia"));
    let bundle = read("x.yaml", V5.as_bytes()).unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Kho v5",
            "Kho v5 / Folder sâu",
            "Kho v5 / Folder sâu / Tồn kho",
            "Kho v5 / Trực tiếp"
        ]
    );
    assert_eq!(socket(&bundle, "Trực tiếp").url, "wss://kho.test/live");
    let stock = request(&bundle, "Tồn kho");
    assert_eq!(stock.url, "{{base_url}}/stock");
    assert_eq!(stock.params[0].value.as_deref(), Some("9007199254740993"));
    assert_eq!(stock.description, "Lấy tồn kho");
    assert_eq!(stock.settings.encode_url, Some(false));
    assert_eq!(stock.scripts.before_request, "pm.variables.set('x', '1');");
    assert_eq!(stock.examples[0].name, "Đủ hàng");
    assert_eq!(stock.examples[0].response.status, 200);
    let environment = &bundle.environments[0];
    assert_eq!(environment.name, "Máy thật");
    assert_eq!(
        variables(&environment.variables),
        ["kho*=sg", "db_password*=mat-khau-may-that-31"]
    );
}

#[test]
fn the_data_folder_of_the_app_is_read_with_the_latest_line_winning() {
    let files = Files::new(&[
        (
            "insomnia.Workspace.db",
            include_str!("../../../tests/fixtures/insomnia/data/insomnia.Workspace.db"),
        ),
        (
            "insomnia.RequestGroup.db",
            include_str!("../../../tests/fixtures/insomnia/data/insomnia.RequestGroup.db"),
        ),
        (
            "insomnia.Request.db",
            include_str!("../../../tests/fixtures/insomnia/data/insomnia.Request.db"),
        ),
        (
            "insomnia.Environment.db",
            include_str!("../../../tests/fixtures/insomnia/data/insomnia.Environment.db"),
        ),
    ]);
    let bundle = files
        .read("insomnia.Workspace.db", "insomnia.Workspace.db")
        .unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Trên máy",
            "Trên máy / Folder",
            "Trên máy / Folder / Tên mới"
        ]
    );
    assert_eq!(request(&bundle, "Tên mới").url, "{{base_url}}/ping");
    assert!(notes(&bundle)[0].contains("broken lines in insomnia.Request.db were skipped: 1"));
}

#[test]
fn what_is_set_on_the_whole_collection_comes_along() {
    let file = r#"type: collection.insomnia.rest/5.0
name: Chung
collection:
  - url: https://a.test
    name: A
    method: GET
headers:
  - name: X-Collection
    value: "{{ _.who }}"
scripts:
  preRequest: insomnia.environment.set("a", "1");
  afterResponse: console.log("sau");
authentication:
  type: basic
  username: an
  password: mat-khau-ca-bo-55
"#;
    let bundle = read("x.yaml", file.as_bytes()).unwrap();
    let Doc::Collection(collection) = bundle.collections[0].doc.as_ref() else {
        panic!("not a collection")
    };
    assert_eq!(collection.headers[0].value.as_deref(), Some("{{who}}"));
    assert_eq!(
        collection.scripts.before_request,
        "pm.environment.set(\"a\", \"1\");"
    );
    assert_eq!(collection.scripts.after_response, "console.log(\"sau\");");
    assert_eq!(
        collection.auth.as_ref().unwrap().params["password"],
        "{{password}}"
    );
}

#[test]
fn parts_that_do_not_come_along_are_named() {
    let v4 = json!({ "_type": "export", "__export_format": 4, "resources": [
        { "_id": "w", "_type": "workspace", "name": "Thiết kế", "scope": "design" },
        { "_id": "s", "_type": "api_spec", "parentId": "w", "contents": "openapi: 3.0.0" },
        { "_id": "t", "_type": "unit_test_suite", "parentId": "w", "name": "Bộ" },
        { "_id": "u", "_type": "unit_test", "parentId": "t", "name": "200", "code": "x" },
        { "_id": "p", "_type": "proto_file", "parentId": "w", "name": "a.proto" }
    ]})
    .to_string();
    let v5 = r#"type: spec.insomnia.rest/5.0
name: Thiết kế
collection: []
spec:
  contents:
    openapi: 3.0.0
testSuites:
  - name: Bộ
    tests:
      - name: "200"
        code: x
"#;
    for (name, file) in [("x.json", v4.as_str()), ("x.yaml", v5)] {
        let notes = notes(&read(name, file.as_bytes()).unwrap()).join("\n");
        for words in ["API spec", "Insomnia tests are not imported (1)"] {
            assert!(notes.contains(words), "{name} {words}: {notes}");
        }
    }
}

#[test]
fn broken_files_say_where() {
    let error = read(
        "x.json",
        b"{\"_type\": \"export\", \"__export_format\": 4,\n \"resources\": [",
    )
    .unwrap_err();
    assert_eq!(error.at.map(|(line, _)| line), Some(2));
    let error = read(
        "x.yaml",
        b"type: collection.insomnia.rest/5.0\ncollection: [\n",
    )
    .unwrap_err();
    assert!(error.at.is_some());
}

/// Two folders define one variable name with different values, and a folder shadows an environment variable: a request anywhere
/// has to go to that folder's address, and requests outside still use the shared value.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_overrides_a_variable_keeps_its_own_value() {
    let server = Server::start();
    let base = server.url("");
    let request = |id: &str, parent: &str| {
        json!({ "_id": id, "_type": "request", "parentId": parent, "name": id, "method": "GET",
            "url": format!("{base}/{id}/{{{{ _.kho }}}}/{{{{ _.hosts[1].ten }}}}?k={{{{ _.api_key }}}}") })
    };
    let mut last = request("r3", "w");
    last["metaSortKey"] = 3.into();
    let export = json!({ "_type": "export", "__export_format": 4, "resources": [
        { "_id": "w", "_type": "workspace", "name": "K", "scope": "collection" },
        { "_id": "b", "_type": "environment", "parentId": "w", "name": "Base",
          "data": { "kho": "chung", "api_key": "khoa-chung-101", "hosts": [{ "ten": "a" }, { "ten": "b" }] } },
        { "_id": "s", "_type": "environment", "parentId": "b", "name": "Thử", "data": { "kho": "thu" } },
        { "_id": "f1", "_type": "request_group", "parentId": "w", "name": "F1", "metaSortKey": 1,
          "environment": { "kho": "{{ _.api_key }}-f1" } },
        { "_id": "f2", "_type": "request_group", "parentId": "w", "name": "F2", "metaSortKey": 2,
          "environment": { "kho": "dòng một\nhai", "api_key": "khoa-rieng-202" } },
        request("r1", "f1"), request("r2", "f2"), last,
    ]})
    .to_string();
    let bundle = read("x.json", export.as_bytes()).unwrap();
    for secret in ["khoa-chung-101", "khoa-rieng-202"] {
        assert!(!written(&bundle).contains(secret), "{secret}");
    }
    assert_eq!(run(&bundle, &server).await, Vec::<String>::new());
    let sent: Vec<String> = server
        .requests()
        .iter()
        .map(|one| one.target().to_owned())
        .collect();
    assert_eq!(
        sent,
        [
            "/r1/khoa-chung-101-f1/b?k=khoa-chung-101",
            "/r2/d%C3%B2ng%20m%E1%BB%99t%0Ahai/b?k=khoa-rieng-202",
            "/r3/thu/b?k=khoa-chung-101",
        ]
    );
}

#[test]
fn a_websocket_brings_its_saved_payloads() {
    let file = include_bytes!("../../../tests/fixtures/insomnia/export-v4-socket.json");
    let bundle = read("x.json", file).unwrap();
    assert_eq!(places(&bundle), ["Live", "Live / Feed"]);
    let feed = socket(&bundle, "Feed");
    assert_eq!(feed.url, "wss://{{host}}/feed");
    assert_eq!(feed.params[0].name, "room");
    let saved = saved_messages(feed);
    assert_eq!(saved[0], "Say goodbye (Text): bye {{host}}");
    assert!(
        saved[1].starts_with("Subscribe (Json): {\"token\": \"{{"),
        "{saved:?}"
    );
    assert!(
        !written(&bundle).contains("fake-fixture-key"),
        "{}",
        written(&bundle)
    );
    assert!(
        notes(&bundle).join("\n").contains("Chat: Socket.IO"),
        "{:?}",
        notes(&bundle)
    );
}

#[test]
fn a_v5_websocket_with_a_templated_address_is_still_a_websocket() {
    let file = r#"type: collection.insomnia.rest/5.0
name: Live
collection:
  - name: Feed
    url: "{{ _.host }}/feed"
    meta:
      id: ws-req_0000000000000001
  - name: List
    url: "{{ _.host }}/list"
    method: GET
    meta:
      id: req_0000000000000002
"#;
    let bundle = read("x.yaml", file.as_bytes()).unwrap();
    assert_eq!(socket(&bundle, "Feed").url, "{{host}}/feed");
    assert_eq!(request(&bundle, "List").url, "{{host}}/list");
}
