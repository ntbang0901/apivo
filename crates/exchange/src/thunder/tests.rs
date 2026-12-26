use s1post_store::{BodyKind, PartKind};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::testing::*;

const COLLECTION: &str = include_str!("../../tests/fixtures/thunder/thunder-collection_kho.json");
const ENVIRONMENT: &str = include_str!("../../tests/fixtures/thunder/thunder-environment_thu.json");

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
        ]
    );
    assert_eq!(
        collection_variables(&bundle),
        ["password*=mat-khau-thunder-66"]
    );
    let list = request(&bundle, "Danh sách");
    assert_eq!(list.url, "{{base_url}}/orders");
    assert!(!list.params[1].enabled);
    assert_eq!(list.headers[0].value.as_deref(), Some("{{$guid}}"));
    assert_eq!(list.auth, None);
    let after = &list.scripts.after_response;
    for words in [
        "pm.test('res-code equal 200', () => pm.expect(String(pm.response.code)).to.equal('200'));",
        "pm.environment.set('firstId', pm.response.json()?.items[0]?.id);",
        "thunderTest('script'",
    ] {
        assert!(after.contains(words), "{words}: {after}");
    }
    let upload = request(&bundle, "Tải lên");
    assert_eq!(upload.path_params[0].value.as_deref(), Some("7"));
    assert_eq!(upload.body.kind, BodyKind::Multipart);
    assert_eq!(upload.body.parts[1].kind, PartKind::File);
    assert_eq!(upload.body.parts[1].files, ["/tmp/x.png"]);
    let notes = notes(&bundle).join("\n");
    for words in [
        "Đơn / Danh sách: còn biến {{#…}}",
        "Đơn / Danh sách: chưa chuyển được dòng test `json-schema",
        "Mất folder: “chạy request khác trước khi gửi”",
        "Hỏng: request không có địa chỉ",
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
    assert!(notes(&bundle)[0].contains("biến token được Thunder Client mã hóa"));
}

#[test]
fn the_thunder_tests_folder_joins_requests_to_their_collection() {
    let files = repo_folder();
    let bundle = files
        .read("thunderCollection.json", "thunderCollection.json")
        .unwrap();
    assert_eq!(places(&bundle), ["Trong repo", "Trong repo / Ping", "Rỗng"]);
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
    bundle.collections[0].children.reverse();
    bundle.environments = read("e.json", ENVIRONMENT.as_bytes()).unwrap().environments;
    let results = run(&bundle, &server).await;
    assert!(
        results.iter().all(|one| one.starts_with('+')),
        "{results:#?}"
    );
    assert_eq!(results.len(), 6, "{results:#?}");
    let sent = &server.requests()[1];
    assert_eq!(sent.header("Authorization"), Some("Bearer phien-thunder"));
    assert_eq!(sent.header("X-Folder"), Some("có"));
}
