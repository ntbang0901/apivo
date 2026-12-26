use s1post_store::{BodyKind, Doc, PartKind};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::testing::*;

const V4: &str = include_str!("../../tests/fixtures/insomnia/export-v4.json");
const V5: &str = include_str!("../../tests/fixtures/insomnia/export-v5.yaml");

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
            "Cửa hàng 🛒 / Chưa đặt tên",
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
        "Lạ: giá trị api nằm trong vault",
        "Lạ: chưa có kiểu xác thực netrc",
        "gRPC: request gRPC chưa nhập được",
        "1 cookie trong cookie jar",
        "biến page của folder được chuyển lên collection",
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
            "Kho v5 / Folder sâu / Tồn kho"
        ]
    );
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
    assert!(
        notes(&bundle)
            .join("\n")
            .contains("Trực tiếp: request WebSocket")
    );
}

#[test]
fn the_data_folder_of_the_app_is_read_with_the_latest_line_winning() {
    let files = Files::new(&[
        (
            "insomnia.Workspace.db",
            include_str!("../../tests/fixtures/insomnia/data/insomnia.Workspace.db"),
        ),
        (
            "insomnia.RequestGroup.db",
            include_str!("../../tests/fixtures/insomnia/data/insomnia.RequestGroup.db"),
        ),
        (
            "insomnia.Request.db",
            include_str!("../../tests/fixtures/insomnia/data/insomnia.Request.db"),
        ),
        (
            "insomnia.Environment.db",
            include_str!("../../tests/fixtures/insomnia/data/insomnia.Environment.db"),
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
    assert!(notes(&bundle)[0].contains("1 dòng hỏng trong insomnia.Request.db"));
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
