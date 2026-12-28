use s1post_store::{BodyKind, Doc, PartKind};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::testing::*;

const COLLECTION: &str = include_str!("../../tests/fixtures/hoppscotch/collection.json");
const GRAPHQL: &str = include_str!("../../tests/fixtures/hoppscotch/graphql.json");
const ENVIRONMENTS: &str = include_str!("../../tests/fixtures/hoppscotch/environments.json");

#[test]
fn a_collection_keeps_folders_variables_auth_and_bodies() {
    assert_eq!(
        format_of("x.json", COLLECTION.as_bytes()),
        Some("hoppscotch")
    );
    let bundle = read("x.json", COLLECTION.as_bytes()).unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Cửa hàng Hopp",
            "Cửa hàng Hopp / Đơn",
            "Cửa hàng Hopp / Đơn / Chi tiết",
            "Cửa hàng Hopp / Đăng nhập",
            "Cửa hàng Hopp / Form",
            "Cửa hàng Hopp / Tải",
            "Cửa hàng Hopp / Ký",
            "Cửa hàng Hopp / Tắt",
        ]
    );
    assert_eq!(
        collection_variables(&bundle),
        [
            "host=__BASE__",
            "password*=mat-khau-hopp-thu-33",
            "clientSecret*=bi-mat-oauth-hopp-7",
        ]
    );
    let Doc::Collection(collection) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection")
    };
    assert_eq!(
        collection.auth.as_ref().unwrap().params["token"],
        "{{token}}"
    );

    let detail = request(&bundle, "Chi tiết");
    assert_eq!(detail.url, "{{host}}/orders/:orderId");
    assert_eq!(detail.path_params[0].value.as_deref(), Some("42"));
    assert_eq!(detail.params[0].value.as_deref(), Some("{{ver}}"));
    assert_eq!(detail.params[1].description, "đủ");
    assert!(!detail.params[2].enabled);
    assert_eq!(detail.headers[1].value.as_deref(), Some("{{$guid}}"));
    assert_eq!(detail.auth, None);
    assert_eq!(
        detail.scripts.before_request,
        "pm.variables.set('ver', '2');"
    );
    assert!(
        detail
            .scripts
            .after_response
            .starts_with("pm.test('mã 200'")
    );
    assert_eq!(detail.examples[0].name, "Có đơn");

    let form = request(&bundle, "Form");
    let rows: Vec<_> = form
        .body
        .form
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
        rows,
        [
            ("a", "1", true),
            ("b", "2", false),
            ("c", "{{host}}: x", true)
        ]
    );
    let upload = request(&bundle, "Tải");
    assert_eq!(upload.body.kind, BodyKind::Multipart);
    assert_eq!(upload.body.parts[1].kind, PartKind::File);
    let auth = &upload.auth.as_ref().unwrap().params;
    assert_eq!(auth["grant_type"], "client_credentials");
    assert_eq!(auth["client_authentication"], "body");
    let signed = &request(&bundle, "Ký").auth.as_ref().unwrap().params;
    assert_eq!(signed["secretKey"], "{{sk}}");
    assert_eq!(signed["addAuthDataToQuery"], true);
    assert_eq!(request(&bundle, "Tắt").auth.as_ref().unwrap().kind, "none");

    let notes = notes(&bundle).join("\n");
    for words in [
        "Không địa chỉ: a request without an address was skipped",
        "Tải: Hoppscotch does not export attached files",
    ] {
        assert!(notes.contains(words), "{words}: {notes}");
    }
}

#[test]
fn graphql_collections_and_environments_are_read() {
    let bundle = read("g.json", GRAPHQL.as_bytes()).unwrap();
    let me = request(&bundle, "Me");
    assert_eq!(
        (me.method.as_str(), me.body.kind),
        ("POST", BodyKind::GraphQl)
    );

    assert_eq!(
        format_of("e.json", ENVIRONMENTS.as_bytes()),
        Some("hoppscotch")
    );
    let bundle = read("e.json", ENVIRONMENTS.as_bytes()).unwrap();
    assert_eq!(
        variables(&bundle.environments[0].variables),
        [
            "host=__BASE__",
            "token*=",
            "url={{host}}/x",
            "api_key*=khoa-moi-truong-55x",
        ]
    );
    assert_eq!(bundle.environments[1].name, "Đời cũ");
    assert!(notes(&bundle)[0].contains("Thử: secret variable token"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_imported_requests_run_with_their_tests() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({ "token": "phien-hopp" })));
    server.reply("/orders/42", Reply::json(&json!({ "name": "Lan" })));
    let mut bundle = read("x.json", COLLECTION.as_bytes()).unwrap();
    bundle.collections[0].children.truncate(2);
    bundle.collections[0].children.reverse();
    let results = run(&bundle, &server).await;
    assert_eq!(results, ["+mã 200", "+tên"]);
    let sent = &server.requests()[1];
    assert_eq!(sent.header("Authorization"), Some("Bearer phien-hopp"));
    assert_eq!(sent.header("X-Folder"), Some("có"));
    assert_eq!(sent.header("X-App"), Some("hopp"));
    assert!(sent.line.contains("/orders/42?v=2&full=1"), "{}", sent.line);
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_written_by_the_first_releases_are_still_read() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({})));
    let old = |name: &str, more: serde_json::Value| {
        let mut request = json!({ "name": name, "url": server.url(""), "path": "/login", "method": "POST",
            "headers": [], "params": [{ "key": "v", "value": "2", "active": true }],
            "preRequestScript": "", "testScript": "", "auth": "None" });
        let fields = request.as_object_mut().unwrap();
        fields.extend(more.as_object().unwrap().clone());
        request
    };
    let export = json!({ "v": 1, "name": "Cũ", "folders": [], "requests": [
        old("Form", json!({ "contentType": "application/x-www-form-urlencoded", "rawInput": false,
            "bodyParams": [{ "key": "a", "value": "1", "active": true }],
            "auth": "Basic Auth", "httpUser": "lan", "httpPassword": "mk-hopp-doi-dau" })),
        old("JSON", json!({ "contentType": "application/json", "rawInput": false,
            "bodyParams": [{ "key": "a", "value": "1", "active": true },
                { "key": "b", "value": "2", "active": false }] })),
        old("Thô", json!({ "contentType": "text/plain", "rawInput": true, "rawParams": "xin chào",
            "auth": "Bearer Token", "bearerToken": "khoa-hopp-doi-dau-1" })),
    ]})
    .to_string();
    let bundle = read("x.json", export.as_bytes()).unwrap();
    assert_eq!(
        notes(&bundle)
            .iter()
            .filter(|note| note.contains("skipped"))
            .count(),
        0
    );
    assert!(
        !written(&bundle).contains("doi-dau"),
        "{}",
        written(&bundle)
    );
    run(&bundle, &server).await;
    let sent = server.requests();
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[0].target(), "/login?v=2");
    assert_eq!(sent[0].text(), "a=1");
    assert!(
        sent[0]
            .header("authorization")
            .unwrap()
            .starts_with("Basic ")
    );
    assert_eq!(sent[1].text(), r#"{"a":"1"}"#);
    assert_eq!(sent[2].text(), "xin chào");
    assert_eq!(
        sent[2].header("authorization").unwrap(),
        "Bearer khoa-hopp-doi-dau-1"
    );
}

/// Extra params of the token request sit in a list, and a key written there is a real key too.
#[test]
fn a_secret_in_an_extra_token_parameter_is_not_written() {
    let file = json!([{"v": 8, "name": "OAuth", "folders": [], "requests": [{
        "v": "11", "name": "Máy", "method": "GET", "endpoint": "https://api.test",
        "auth": {"authType": "oauth-2", "authActive": true, "grantTypeInfo": {
            "grantType": "CLIENT_CREDENTIALS",
            "authEndpoint": "https://a.test/token",
            "tokenRequestParams": [
                {"key": "client_secret", "value": "khoa-them-vao-5512", "active": true},
            ],
        }},
    }]}]);
    let bundle = read("o.json", file.to_string().as_bytes()).unwrap();
    let written = written(&bundle);
    assert!(!written.contains("khoa-them-vao-5512"), "{written}");
    assert_eq!(
        request_auth(&bundle, "Máy")["tokenRequestParams"][0]["value"],
        "{{client_secret}}"
    );
}

/// Field names must be exactly those the token fetch reads, or "Get new token" reports a missing address.
#[test]
fn oauth_fields_land_where_the_token_request_reads_them() {
    let request = |name: &str, info: serde_json::Value| {
        json!({
            "v": "11", "name": name, "method": "GET", "endpoint": "https://api.test",
            "auth": {"authType": "oauth-2", "authActive": true, "addTo": "HEADERS", "grantTypeInfo": info},
        })
    };
    let file = json!([{"v": 8, "name": "OAuth", "folders": [], "requests": [
        request("Máy", json!({
            "grantType": "CLIENT_CREDENTIALS",
            "authEndpoint": "https://a.test/token",
            "clientAuthentication": "IN_BODY",
            "tokenRequestParams": [
                {"key": "audience", "value": "kho", "active": true, "sendIn": "body"},
                {"key": "x-vung", "value": "vn", "active": false, "sendIn": "headers"},
            ],
        })),
        request("Mật khẩu", json!({"grantType": "PASSWORD", "authEndpoint": "https://a.test/pw"})),
        request("Mã", json!({
            "grantType": "AUTHORIZATION_CODE",
            "authEndpoint": "https://a.test/login",
            "tokenEndpoint": "https://a.test/code",
            "isPKCE": true,
            "codeVerifierMethod": "plain",
            "authRequestParams": [{"key": "prompt", "value": "consent", "active": true}],
        })),
    ]}]);
    let bundle = read("o.json", file.to_string().as_bytes()).unwrap();
    let params = |name: &str| request_auth(&bundle, name);
    let machine = params("Máy");
    assert_eq!(machine["accessTokenUrl"], "https://a.test/token");
    assert_eq!(machine.get("authUrl"), None);
    assert_eq!(
        machine["tokenRequestParams"],
        json!([
            {"key": "audience", "value": "kho", "enabled": true, "send_as": "request_body"},
            {"key": "x-vung", "value": "vn", "enabled": false, "send_as": "request_header"},
        ])
    );
    assert_eq!(params("Mật khẩu")["accessTokenUrl"], "https://a.test/pw");
    let code = params("Mã");
    assert_eq!(code["authUrl"], "https://a.test/login");
    assert_eq!(code["accessTokenUrl"], "https://a.test/code");
    assert_eq!(code["challengeAlgorithm"], "plain");
    assert_eq!(code["authRequestParams"][0]["key"], "prompt");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_that_rewrites_its_own_request_still_does() {
    let server = Server::start();
    server.reply("/sau", Reply::json(&json!({ "ok": true })));
    let script = format!(
        "hopp.request.setUrl('{}?bo=1&giu=2'); hopp.request.setMethod('PUT'); \
         hopp.request.setParam('moi', 'a b'); hopp.request.removeParam('bo'); \
         hopp.request.removeHeader('X-Bo');",
        server.url("/sau")
    );
    let file = json!([{"v": 8, "name": "Sửa", "folders": [], "requests": [{
        "v": "11", "name": "Đổi", "method": "GET", "endpoint": server.url("/truoc"),
        "headers": [{"key": "X-Bo", "value": "1", "active": true}],
        "preRequestScript": script, "testScript": "",
    }]}]);
    let bundle = read("s.json", file.to_string().as_bytes()).unwrap();
    assert_eq!(notes(&bundle), Vec::<String>::new());
    assert_eq!(run(&bundle, &server).await, Vec::<String>::new());
    let sent = &server.requests()[0];
    assert_eq!(sent.method(), "PUT");
    assert_eq!(sent.target(), "/sau?giu=2&moi=a%20b");
    assert_eq!(sent.header("X-Bo"), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_variable_wins_over_the_collection_only_inside_the_folder() {
    let server = Server::start();
    let request = |name: &str| {
        json!({ "v": "5", "name": name, "method": "GET", "params": [], "headers": [],
            "endpoint": format!("{}/{name}/<<kho>>", server.url("")) })
    };
    let variable = |value: &str| json!([{ "key": "kho", "initialValue": value, "currentValue": "", "secret": false }]);
    let export = json!({ "v": 9, "name": "K", "variables": variable("chung"), "requests": [request("b")],
        "folders": [{ "v": 9, "name": "F", "variables": variable("<<rieng>>-1"), "folders": [], "requests": [request("a")] }] });
    let bundle = read("k.json", export.to_string().as_bytes()).unwrap();
    assert_eq!(run(&bundle, &server).await, Vec::<String>::new());
    let sent = server.requests();
    assert_eq!(sent[0].target(), "/a/%7B%7Brieng%7D%7D-1");
    assert_eq!(sent[1].target(), "/b/chung");
}

#[test]
fn a_request_on_a_websocket_address_becomes_a_websocket() {
    let file = json!({
        "v": 9, "name": "Live", "folders": [], "variables": [],
        "requests": [{
            "v": "1", "name": "Feed", "method": "GET", "endpoint": "wss://<<host>>/feed",
            "headers": [{ "key": "X-Api-Key", "value": "fake-fixture-key-6611", "active": true }],
            "params": [], "auth": { "authType": "none", "authActive": true },
            "preRequestScript": "", "testScript": "",
            "body": { "contentType": "application/json", "body": "{\"join\": true}" },
        }],
    });
    let bundle = read("x.json", file.to_string().as_bytes()).unwrap();
    let feed = socket(&bundle, "Feed");
    assert_eq!(feed.url, "wss://{{host}}/feed");
    assert_eq!(saved_messages(feed), ["Message 1 (Json): {\"join\": true}"]);
    assert!(
        !written(&bundle).contains("fake-fixture-key"),
        "{}",
        written(&bundle)
    );
}
