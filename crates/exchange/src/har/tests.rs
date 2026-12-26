use s1post_store::{BodyKind, PartKind};
use serde_json::json;

use super::*;
use crate::{Alone, testing::*};

const SHOP: &str = include_str!("../../tests/fixtures/har/shop.har");

fn shop() -> String {
    SHOP.replace("__BASE__", "https://shop.test")
}

fn read_with(text: &str, options: Value) -> Bundle {
    let Value::Object(options) = options else {
        panic!("phải là object")
    };
    let source = Source {
        name: "Cửa hàng.har",
        bytes: text.as_bytes(),
    };
    Har.read(&source, &Chosen::new(OPTIONS, &options), &Alone)
        .unwrap()
}

#[test]
fn api_calls_come_in_without_browser_noise() {
    assert_eq!(format_of("x.har", b"{}"), Some("har"));
    assert_eq!(format_of("", shop().as_bytes()), Some("har"));
    let bundle = read_with(&shop(), json!({}));
    assert_eq!(
        places(&bundle),
        [
            "Cửa hàng",
            "Cửa hàng / /",
            "Cửa hàng / /api/login",
            "Cửa hàng / /api/orders",
            "Cửa hàng / /api/avatar",
            "Cửa hàng / /api/search",
            "Cửa hàng / /graphql",
        ]
    );
    let login = request(&bundle, "/api/login");
    let headers: Vec<_> = login.headers.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(headers, ["Content-Type"]);
    let orders = request(&bundle, "/api/orders");
    assert_eq!(orders.url, "https://shop.test/api/orders");
    assert_eq!(
        orders.params[1].value.as_deref(),
        Some("c%C3%A0%20ph%C3%AA")
    );
    let avatar = request(&bundle, "/api/avatar");
    assert_eq!(avatar.body.kind, BodyKind::Multipart);
    assert_eq!(avatar.body.parts[0].value, "ảnh 😀");
    assert_eq!(avatar.body.parts[1].kind, PartKind::File);
    assert_eq!(avatar.body.parts[1].file_name, "a.png");
    assert!(avatar.headers.is_empty());
    assert!(avatar.examples[0].response.base64);
    let search = request(&bundle, "/api/search");
    assert_eq!(search.body.form[0].value.as_deref(), Some("cà phê"));
    assert!(search.examples.is_empty());
    let graphql = request(&bundle, "/graphql");
    assert_eq!(graphql.body.kind, BodyKind::GraphQl);
    assert_eq!(graphql.body.operation_name, "Q");
    let example = &orders.examples[0].response;
    assert_eq!((example.status, example.cut), (200, false));
    assert!(example.body.contains("9007199254740993"));
    let notes = notes(&bundle).join("\n");
    for words in [
        "3 tài nguyên tĩnh",
        "1 lượt gọi giống hệt",
        "2 mục không có địa chỉ",
    ] {
        assert!(notes.contains(words), "{words}: {notes}");
    }
}

#[test]
fn secrets_never_stay_in_what_is_written_to_files() {
    let bundle = read_with(&shop(), json!({}));
    let written = written(&bundle);
    for secret in [
        "tok-Zq8-phien-lam-viec",
        "phien-bi-mat-77aa",
        "khoa-api-2b9c1d",
        "mat-khau-cua-Lan-8x",
    ] {
        assert!(!written.contains(secret), "{secret}");
    }
    assert_eq!(
        collection_variables(&bundle),
        [
            "password*=mat-khau-cua-Lan-8x",
            "token*=tok-Zq8-phien-lam-viec",
            "cookie*=sid=phien-bi-mat-77aa",
            "apiKey*=khoa-api-2b9c1d",
        ]
    );
    let orders = request(&bundle, "/api/orders");
    assert_eq!(orders.headers[0].value.as_deref(), Some("Bearer {{token}}"));
    let avatar = request(&bundle, "/api/avatar");
    assert_eq!(avatar.params[0].value.as_deref(), Some("{{token}}"));
    let login = request(&bundle, "/api/login");
    assert!(login.body.text.contains(r#""password":"{{password}}""#));
    let response = &login.examples[0].response;
    assert_eq!(
        response.headers[1].value.as_deref(),
        Some("sid=[đã giấu]; Path=/; HttpOnly")
    );
    assert!(response.body.contains("{{token}}"), "{}", response.body);
}

#[test]
fn a_secret_written_with_json_escapes_is_hidden_too() {
    let body = r#"{"token": "ab\/cd-1234567", "password": "m\u1eadt-kh\u1ea9u", "note": "a\"b"}"#;
    let entry = json!({ "request": {
        "method": "POST", "url": "https://a.test/login",
        "headers": [{ "name": "Content-Type", "value": "application/json" }],
        "postData": { "mimeType": "application/json", "text": body },
    } });
    let bundle = read(
        "x.har",
        json!({ "log": { "entries": [entry] } })
            .to_string()
            .as_bytes(),
    );
    let bundle = bundle.unwrap();
    assert_eq!(
        request(&bundle, "/login").body.text,
        r#"{"token": "{{token}}", "password": "{{password}}", "note": "a\"b"}"#
    );
}

#[test]
fn the_options_keep_everything_group_by_page_or_drop_responses() {
    let all = read_with(&shop(), json!({ "apiOnly": false, "responses": false }));
    assert_eq!(places(&all).len(), 1 + 9);
    assert!(request(&all, "/api/login").examples.is_empty());
    let paged = read_with(&shop(), json!({ "groupBy": "page" }));
    let folders: Vec<_> = paged.collections[0]
        .children
        .iter()
        .map(|folder| folder.doc.name().to_owned())
        .collect();
    assert_eq!(folders, ["Cửa hàng", "page_2", "Ngoài trang"]);
}

#[test]
fn several_hosts_become_folders_and_a_long_body_is_cut() {
    let long = "é".repeat(700_000);
    let entry = |url: &str, body: &str| {
        json!({ "request": { "method": "GET", "url": url, "headers": [] },
                "response": { "status": 200, "content": { "mimeType": "text/plain", "text": body } } })
    };
    let file = json!({ "log": { "entries": [
        entry("https://a.test/x", &long), entry("https://u:mật-khẩu-dài-lắm@b.test:8443/y", ""),
    ] } });
    let bundle = read_with(&file.to_string(), json!({}));
    assert_eq!(bundle.collections[0].children[0].doc.name(), "a.test");
    assert_eq!(bundle.collections[0].children[1].doc.name(), "b.test:8443");
    let example = &request(&bundle, "/x").examples[0].response;
    assert!(example.cut);
    assert_eq!(example.body.len(), 1024 * 1024);
    assert_eq!(
        request(&bundle, "/y").url,
        "https://u:{{password}}@b.test:8443/y"
    );
}

#[test]
fn a_file_without_entries_says_why() {
    let error = crate::testing::read("a.har", b"{\"log\": {}}").unwrap_err();
    assert!(error.message.contains("log.entries"), "{error}");
    let error = crate::testing::read("a.har", b"{\n  \"log\": {").unwrap_err();
    assert_eq!(error.at.map(|(line, _)| line), Some(2));
}
