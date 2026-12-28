use s1post_store::{BodyKind, PartKind};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::testing::*;

const COLLECTION: &str = include_str!("../../tests/fixtures/thunder/thunder-collection_shop.json");
const ENVIRONMENT: &str =
    include_str!("../../tests/fixtures/thunder/thunder-environment_staging.json");

fn repo_folder() -> Files {
    Files::new(&[
        (
            "thunderCollection.json",
            include_str!("../../tests/fixtures/thunder/thunder-tests/thunderCollection.json"),
        ),
        (
            "thunderclient.json",
            include_str!("../../tests/fixtures/thunder/thunder-tests/thunderclient.json"),
        ),
        (
            "thunderEnvironment.json",
            include_str!("../../tests/fixtures/thunder/thunder-tests/thunderEnvironment.json"),
        ),
    ])
}

#[test]
fn an_exported_collection_keeps_folders_auth_and_bodies() {
    assert_eq!(
        format_of("x.json", COLLECTION.as_bytes()),
        Some("thunder-client")
    );
    let bundle = read("x.json", COLLECTION.as_bytes()).unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Kho Thunder",
            "Kho Thunder / Đơn",
            "Kho Thunder / Đơn / Danh sách",
            "Kho Thunder / Đăng nhập",
            "Kho Thunder / Tải lên",
            "Kho Thunder / Mất folder",
            "Kho Thunder / Đường dẫn ngắn",
        ]
    );
    assert_eq!(
        collection_variables(&bundle),
        [
            "password*=mat-khau-thunder-66",
            "token*=khoa-phien-thunder-55"
        ]
    );
    // The collection's base address comes before the short address.
    assert_eq!(
        request(&bundle, "Đường dẫn ngắn").url,
        "{{base_url}}/health"
    );
    let list = request(&bundle, "Danh sách");
    assert_eq!(list.url, "{{base_url}}/orders");
    assert!(!list.params[1].enabled);
    assert_eq!(list.headers[0].value.as_deref(), Some("{{$guid}}"));
    assert_eq!(list.auth, None);
    let after = &list.scripts.after_response;
    for words in [
        "pm.test('res-code equal 200', () => pm.expect(String(pm.response.code)).to.equal('200'));",
        "pm.environment.set('firstId', pm.response.json()?.items?.[0]?.id);",
        "thunderTest('script'",
        "thunderTest('đọc header'",
        "pm.test('res-body isjson true', () => pm.expect(() => JSON.parse(pm.response.text())).to.not.throw());",
        "pm.expect(pm.response.json()?.items?.[0]?.name).to.be.a('string')",
        "pm.expect(pm.response.headers.get('Content-Type')).to.include('json')",
        "pm.collectionVariables.set('kieu', pm.response.headers.get('content-type'));",
        "pm.environment.set('than', pm.response.text());",
        "pm.globals.set('phien', pm.cookies.get('sid'));",
        "pm.environment.set(\"so_don\", json.items.length);",
    ] {
        assert!(after.contains(words), "{words}: {after}");
    }
    let before = &list.scripts.before_request;
    for words in [
        "if (!pm.variables.get('token')) await pm.execution.runRequest(",
        "pm.collectionVariables.set('dau', 'có');",
    ] {
        assert!(before.contains(words), "{words}: {before}");
    }
    let upload = request(&bundle, "Tải lên");
    assert_eq!(upload.path_params[0].value.as_deref(), Some("7"));
    assert_eq!(upload.body.kind, BodyKind::Multipart);
    assert_eq!(upload.body.parts[1].kind, PartKind::File);
    assert_eq!(upload.body.parts[1].files, ["/tmp/x.png"]);
    let notes = notes(&bundle).join("\n");
    for words in [
        "Đơn / Danh sách: some {{#…}} variables have no equivalent",
        "Đơn / Danh sách: could not convert the test row `json-schema",
        "Mất folder: the request to run before sending is not in this collection",
        "Hỏng: a request without an address was skipped",
    ] {
        assert!(notes.contains(words), "{words}: {notes}");
    }
}

#[test]
fn environments_keep_secrets_out_of_the_file() {
    let bundle = read("x.json", ENVIRONMENT.as_bytes()).unwrap();
    assert_eq!(bundle.environments[0].name, "Thử");
    assert_eq!(
        variables(&bundle.environments[0].variables),
        [
            "base_url=__BASE__",
            "token*=",
            "db_password*=mat-khau-db-thunder-9"
        ]
    );
    assert!(notes(&bundle)[0].contains("variable token is encrypted by Thunder Client"));
}

#[test]
fn the_thunder_tests_folder_joins_requests_to_their_collection() {
    let files = repo_folder();
    let bundle = files
        .read("thunderCollection.json", "thunderCollection.json")
        .unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Trong repo",
            "Trong repo / Ping",
            "Rỗng",
            "Thunder Client",
            "Thunder Client / Lạc"
        ]
    );
    assert!(notes(&bundle)[0].contains("requests in no listed collection were gathered here: 1"));
    let bundle = files
        .read("thunderEnvironment.json", "thunderEnvironment.json")
        .unwrap();
    assert_eq!(bundle.environments[0].name, "Local");
    assert_eq!(variables(&bundle.globals), ["who=lan"]);
}

#[test]
fn a_collection_file_of_the_data_folder_holds_its_own_requests() {
    let file = r#"{"_id":"c1","colName":"Tách riêng","folders":[],"requests":[
        {"_id":"r1","colId":"c1","containerId":"","name":"Ping","method":"GET","url":"https://a.test"}
    ]}"#
    .as_bytes();
    assert_eq!(format_of("tc_col_a.json", file), Some("thunder-client"));
    let bundle = read("tc_col_a.json", file).unwrap();
    assert_eq!(places(&bundle), ["Tách riêng", "Tách riêng / Ping"]);
}

#[test]
fn scripts_written_the_way_the_extension_writes_them_are_never_dropped() {
    let file = r#"{"client":"Thunder Client","collectionName":"C","folders":[],"requests":[
        {"_id":"r1","name":"A","method":"GET","url":"https://a.test",
         "preReq":{"inlineScripts":[{"script":["const a = 1;","tc.setVar('a', a);"]}],"scriptFiles":["x.js"]}}
    ]}"#;
    let bundle = read("x.json", file.as_bytes()).unwrap();
    assert_eq!(
        request(&bundle, "A").scripts.before_request,
        "const a = 1;\npm.environment.set('a', a);"
    );
    let notes = notes(&bundle).join("\n");
    assert!(notes.contains("scriptFiles"), "{notes}");
}

#[test]
fn a_path_in_a_test_row_never_breaks_the_script() {
    let row = |path: &str| json!({"type": "set-env-var", "custom": path, "action": "setto", "value": "{{v}}"});
    let file = json!({"client": "Thunder Client", "collectionName": "C", "requests": [{
        "name": "A", "url": "https://a.test",
        "tests": [row("json."), row("json.data-id.0.name"), row("json[0]['a b']"), row("json.a..b")]
    }]})
    .to_string();
    let bundle = read("x.json", file.as_bytes()).unwrap();
    assert_eq!(
        request(&bundle, "A").scripts.after_response,
        "pm.environment.set('v', pm.response.json());\n\
         pm.environment.set('v', pm.response.json()?.['data-id']?.[0]?.name);\n\
         pm.environment.set('v', pm.response.json()?.[0]?.['a b']);"
    );
    assert!(
        notes(&bundle)[0].contains("json.a..b"),
        "{:?}",
        notes(&bundle)
    );
}

#[test]
fn a_collection_saved_under_the_name_of_the_data_file_is_still_read() {
    let bundle = read("thunderclient.json", COLLECTION.as_bytes()).unwrap();
    assert_eq!(places(&bundle)[0], "Kho Thunder");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_run_before_another_one_is_still_run() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({ "token": "phien-thunder" })));
    server.reply(
        "/orders",
        Reply::json(&json!({ "items": [{ "id": 3, "name": "Cà phê" }] })),
    );
    let mut bundle = read("x.json", COLLECTION.as_bytes()).unwrap();
    // The folder comes first, so "Danh sách" is sent before anyone has signed in.
    bundle.collections[0].children.truncate(2);
    bundle.environments = read("e.json", ENVIRONMENT.as_bytes()).unwrap().environments;
    run(&bundle, &server).await;
    let paths: Vec<String> = server
        .requests()
        .iter()
        .map(|one| one.target().to_owned())
        .collect();
    assert!(
        paths[0] == "/login" && paths[1].starts_with("/orders"),
        "{paths:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_imported_tests_pass_against_a_server() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({ "token": "phien-thunder" })));
    server.reply(
        "/orders",
        Reply::json(&json!({ "items": [{ "id": 3, "name": "Cà phê" }] })),
    );
    let mut bundle = read("x.json", COLLECTION.as_bytes()).unwrap();
    bundle.collections[0].children.truncate(2);
    // The cookie a test row reads.
    server.reply(
        "/orders",
        Reply::json(&json!({ "items": [{ "id": 3, "name": "Cà phê" }] }))
            .header("Set-Cookie", "sid=abc; Path=/"),
    );
    bundle.collections[0].children.reverse();
    bundle.environments = read("e.json", ENVIRONMENT.as_bytes()).unwrap().environments;
    let results = run(&bundle, &server).await;
    assert!(
        results.iter().all(|one| one.starts_with('+')),
        "{results:#?}"
    );
    assert_eq!(results.len(), 12, "{results:#?}");
    let sent = &server.requests()[1];
    assert_eq!(sent.header("Authorization"), Some("Bearer phien-thunder"));
    assert_eq!(sent.header("X-Folder"), Some("có"));
}
