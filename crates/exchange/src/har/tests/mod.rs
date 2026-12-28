use s1post_store::{BodyKind, PartKind};
use serde_json::json;

use super::*;
use crate::{Alone, testing::*};

const SHOP: &str = include_str!("../../../tests/fixtures/har/shop.har");

fn shop() -> String {
    SHOP.replace("__BASE__", "https://shop.test")
}

fn read_with(text: &str, options: Value) -> Bundle {
    let Value::Object(options) = options else {
        panic!("expected an object")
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
            "Cửa hàng / Q · /graphql",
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
    let graphql = request(&bundle, "Q · /graphql");
    assert_eq!(graphql.body.kind, BodyKind::GraphQl);
    assert_eq!(graphql.body.operation_name, "Q");
    let example = &orders.examples[0].response;
    assert_eq!((example.status, example.cut), (200, false));
    assert!(example.body.contains("9007199254740993"));
    let notes = notes(&bundle).join("\n");
    for words in [
        "include them: 3",
        "were merged: 1",
        "entries without an address were skipped: 2",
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
        Some("sid=[hidden]; Path=/; HttpOnly")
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
    assert_eq!(folders, ["Cửa hàng", "page_2", "No page"]);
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

/// A response kept as an example is in the file too, and tokens often come back as a form, XML or a redirect
/// address, not just JSON.
#[test]
fn saved_responses_hide_secrets_whatever_shape_they_come_in() {
    let entry = |path: &str, mime: &str, body: &str, location: &str| {
        json!({
            "request": {"method": "GET", "url": format!("https://shop.test{path}"), "headers": []},
            "response": {
                "status": 200,
                "statusText": "OK",
                "headers": [
                    {"name": "Content-Type", "value": mime},
                    {"name": "Location", "value": location},
                ],
                "content": {"mimeType": mime, "text": body},
            },
        })
    };
    let har = json!({"log": {"version": "1.2", "entries": [
        entry(
            "/form",
            "application/x-www-form-urlencoded",
            "access_token=gia-tri-form-81&scope=repo+user&token_type=bearer",
            "https://shop.test/cb?state=ok&access_token=gia-tri-cau-hoi-82",
        ),
        entry(
            "/xml",
            "text/xml",
            "<r a=\"1\"><token>gia-tri-xml-83</token><ten>Lan &amp; Ân</ten></r>",
            "/done#id_token=gia-tri-neo-84&expires_in=3600",
        ),
    ]}});
    let bundle = read_with(&har.to_string(), json!({}));
    let written = written(&bundle);
    for secret in [
        "gia-tri-form-81",
        "gia-tri-cau-hoi-82",
        "gia-tri-xml-83",
        "gia-tri-neo-84",
    ] {
        assert!(!written.contains(secret), "{secret}: {written}");
    }
    let form = &request(&bundle, "/form").examples[0].response;
    assert_eq!(
        form.body,
        "access_token=[hidden]&scope=repo+user&token_type=bearer"
    );
    assert_eq!(
        form.headers[1].value.as_deref(),
        Some("https://shop.test/cb?state=ok&access_token=[hidden]")
    );
    let xml = &request(&bundle, "/xml").examples[0].response;
    assert_eq!(
        xml.body,
        "<r a=\"1\"><token>[hidden]</token><ten>Lan &amp; Ân</ten></r>"
    );
    assert_eq!(collection_variables(&bundle), Vec::<String>::new());
}

#[test]
fn addresses_in_page_titles_and_headers_do_not_carry_tokens_into_files() {
    let har = json!({"log": {
        "version": "1.2",
        "pages": [{"id": "p1", "title": "https://shop.test/reset?token=gia-tri-trang-85&lang=vi"}],
        "entries": [{
            "pageref": "p1",
            "request": {"method": "GET", "url": "https://shop.test/api/me", "headers": [
                {"name": "X-Callback", "value": "https://shop.test/cb?access_token=gia-tri-referer-86"},
            ]},
        }, {
            "pageref": "p1",
            "request": {"method": "GET", "url": "https://shop.test/api/you", "headers": []},
        }, {
            "request": {"method": "GET", "url": "https://shop.test/api/it", "headers": []},
        }],
    }});
    let bundle = read_with(&har.to_string(), json!({"groupBy": "page"}));
    let written = written(&bundle);
    for secret in ["gia-tri-trang-85", "gia-tri-referer-86"] {
        assert!(!written.contains(secret), "{secret}: {written}");
    }
    let callback = &request(&bundle, "/api/me").headers[0];
    assert_eq!(
        callback.value.as_deref(),
        Some("https://shop.test/cb?access_token={{access_token}}")
    );
    assert!(places(&bundle).iter().any(|one| one.contains("lang=vi")));
}

fn one(request: &Value, response: &Value) -> Bundle {
    let entry = json!({ "request": request, "response": response });
    read_with(
        &json!({ "log": { "entries": [entry] } }).to_string(),
        json!({}),
    )
}

/// Chrome copies the encoded text into `params`; taking it from there would encode it twice on sending.
#[test]
fn a_form_is_read_from_what_was_sent_not_from_the_encoded_table() {
    let bundle = one(
        &json!({ "method": "POST", "url": "https://a.test/form", "headers": [], "postData": {
            "mimeType": "application/x-www-form-urlencoded",
            "text": "email=an%40shop.test&q=c%C3%A0+ph%C3%AA",
            "params": [
                { "name": "email", "value": "an%40shop.test" },
                { "name": "q", "value": "c%C3%A0+ph%C3%AA" },
            ],
        } }),
        &Value::Null,
    );
    let values: Vec<_> = request(&bundle, "/form")
        .body
        .form
        .iter()
        .map(|field| field.value.clone().unwrap())
        .collect();
    assert_eq!(values, ["an@shop.test", "cà phê"]);
}

/// A large body is cut so it is no longer valid JSON, while tokens usually sit at the start.
#[test]
fn a_response_cut_in_the_middle_still_hides_its_token() {
    let body = json!({ "access_token": "gia-tri-bi-cat-91", "items": "x".repeat(1_200_000) });
    let bundle = one(
        &json!({ "method": "GET", "url": "https://a.test/big", "headers": [] }),
        &json!({ "status": 200, "content": { "mimeType": "application/json", "text": body.to_string() } }),
    );
    let example = &request(&bundle, "/big").examples[0].response;
    assert!(example.cut);
    assert!(!written(&bundle).contains("gia-tri-bi-cat-91"));
}

#[test]
fn a_password_equal_to_its_own_field_name_keeps_the_field() {
    let bundle = one(
        &json!({ "method": "POST", "url": "https://a.test/login", "headers": [], "postData": {
            "mimeType": "application/json", "text": r#"{"password":"password","pin":1}"#,
        } }),
        &Value::Null,
    );
    assert_eq!(
        request(&bundle, "/login").body.text,
        r#"{"password":"{{password}}","pin":1}"#
    );
}

#[test]
fn what_is_left_out_is_always_said() {
    let entry = |url: &str, body: Value| json!({ "request": { "method": "POST", "url": url, "headers": [], "postData": body } });
    let broken =
        json!({ "mimeType": "text/plain", "text": "không phải base64", "encoding": "base64" });
    let file = json!({ "log": { "entries": [
        entry("wss://a.test/live", Value::Null),
        entry("https://a.test/up", broken),
    ] } });
    let notes = notes(&read_with(&file.to_string(), json!({}))).join("\n");
    assert!(
        notes.contains("blob:, extension addresses) were skipped: 1"),
        "{notes}"
    );
    assert!(notes.contains("a binary body cannot be kept"), "{notes}");
}

#[test]
fn graphql_calls_to_one_address_are_told_apart_by_name() {
    let entry = |query: &str| {
        let text = json!({ "query": query }).to_string();
        json!({ "request": { "method": "POST", "url": "https://a.test/graphql", "headers": [],
            "postData": { "mimeType": "application/json", "text": text } } })
    };
    let file = json!({ "log": { "entries": [
        entry("query LayDon($id: ID!) { don(id: $id) { ma } }"),
        entry("fragment F on Don { ma }\nmutation Huy { huy { ...F } }"),
        entry("{ don { ma } }"),
    ] } });
    let bundle = read_with(&file.to_string(), json!({}));
    let names: Vec<_> = bundle.collections[0]
        .children
        .iter()
        .map(|one| one.doc.name())
        .collect();
    assert_eq!(names, ["LayDon · /graphql", "Huy · /graphql", "/graphql"]);
}
