//! File trên đĩa: gọn, đọc được bằng mắt, và không làm mất thứ gì.

mod support;

use s1post_store::{
    AuthDoc, BodyDoc, BodyKind, Doc, EnvironmentDoc, Field, Place, RequestDoc, Scripts, StoreError,
    VariableDoc, Workspace,
};
use serde_json::{Map, json};
use support::{Shop, request, text_of};

#[test]
fn request_file_shows_only_what_the_user_wrote() {
    let mut shop = Shop::new();
    let doc = Doc::Request(Box::new(RequestDoc {
        name: "Tạo khách hàng".into(),
        method: "POST".into(),
        url: "{{baseUrl}}/khach-hang".into(),
        params: vec![Field::new("nguon", "web")],
        headers: vec![
            Field::new("Accept", "application/json"),
            Field {
                enabled: false,
                ..Field::new("X-Debug", "1")
            },
        ],
        auth: Some(AuthDoc {
            kind: "bearer".into(),
            params: Map::from_iter([("token".to_owned(), json!("{{token}}"))]),
        }),
        body: BodyDoc {
            kind: BodyKind::Json,
            text: "{\n  \"ten\": \"Trần Văn Đức\"\n}".into(),
            ..BodyDoc::default()
        },
        scripts: Scripts {
            before_request: String::new(),
            after_response:
                "pm.test(\"tạo được\", () => {\n  pm.response.to.have.status(201);\n});".into(),
        },
        ..RequestDoc::default()
    }));
    let id = shop.add(doc);
    let path = &shop.workspace.get(&id).unwrap().path;
    assert!(path.ends_with("collections/cua-hang/tao-khach-hang.yaml"));
    let expected = format!(
        r#"kind: request
id: {id}
name: Tạo khách hàng
order: 1000
method: POST
url: "{{{{baseUrl}}}}/khach-hang"
params:
- name: nguon
  value: web
headers:
- name: Accept
  value: application/json
- name: X-Debug
  value: "1"
  enabled: false
auth:
  type: bearer
  token: "{{{{token}}}}"
body:
  type: json
  text: |-
    {{
      "ten": "Trần Văn Đức"
    }}
scripts:
  afterResponse: |-
    pm.test("tạo được", () => {{
      pm.response.to.have.status(201);
    }});
"#
    );
    assert_eq!(text_of(path), expected);
}

#[test]
fn hand_written_file_needs_no_id_order_or_quotes() {
    let mut shop = Shop::new();
    let path = shop.dir().join("viet-tay.yaml");
    std::fs::write(
        &path,
        "name: Viết tay\nurl: https://a.test/1.10\nheaders:\n  - name: X-Ban\n    value: 1.10\n  - name: X-Trong\n",
    )
    .unwrap();
    shop.workspace.reload().unwrap();
    let id = shop.child("Viết tay");
    let doc = shop.request(&id);
    assert_eq!(doc.method, "GET");
    assert_eq!(doc.headers[0].value.as_deref(), Some("1.10"));
    assert_eq!(doc.headers[1].value, None);
    assert!(doc.headers.iter().all(|header| header.enabled));

    let again = Workspace::open(shop.workspace.root()).unwrap();
    assert!(again.get(&id).is_ok(), "mở lại vẫn phải ra cùng một ID");
}

#[test]
fn secret_values_never_reach_the_disk() {
    let mut shop = Shop::new();
    let secret = VariableDoc {
        secret: true,
        ..VariableDoc::new("apiKey", "rat-bi-mat")
    };
    let environment = Doc::Environment(EnvironmentDoc {
        name: "Thật".into(),
        variables: vec![secret.clone(), VariableDoc::new("host", "a.test")],
        ..EnvironmentDoc::default()
    });
    let id = shop.workspace.add(environment, &Place::default()).unwrap();
    let written = text_of(&shop.workspace.get(&id).unwrap().path);
    assert!(!written.contains("rat-bi-mat"), "{written}");
    assert!(
        written.contains("- name: apiKey\n  secret: true\n"),
        "{written}"
    );

    let root = shop.collection().to_owned();
    let entry = shop.workspace.get(&root).unwrap().clone();
    let Doc::Collection(mut collection) = entry.doc.as_ref().clone() else {
        panic!("không phải collection");
    };
    collection.variables = vec![secret];
    shop.workspace
        .save(&root, Doc::Collection(collection), None)
        .unwrap();
    assert!(!text_of(&entry.path).contains("rat-bi-mat"));
}

#[test]
fn unknown_keys_survive_a_save() {
    let mut shop = Shop::new();
    let id = shop.add(request("Giữ khóa lạ"));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    let text = text_of(&path) + "ghiChuCuaToi:\n  nguoiSua: Lan\n";
    std::fs::write(&path, text).unwrap();
    shop.workspace.reload().unwrap();
    let mut doc = shop.request(&id);
    doc.method = "PUT".into();
    shop.workspace
        .save(&id, Doc::Request(Box::new(doc)), None)
        .unwrap();
    let saved = text_of(&path);
    assert!(saved.contains("method: PUT"), "{saved}");
    assert!(
        saved.contains("ghiChuCuaToi:\n  nguoiSua: Lan\n"),
        "{saved}"
    );
}

#[test]
fn broken_file_is_reported_with_its_line_and_hides_nothing_else() {
    let mut shop = Shop::new();
    let good = shop.add(request("Vẫn chạy"));
    std::fs::write(
        shop.dir().join("hong.yaml"),
        "name: Hỏng\nurl: {{baseUrl}}/x\n",
    )
    .unwrap();
    shop.workspace.reload().unwrap();
    assert!(shop.workspace.get(&good).unwrap().problem.is_none());
    let broken = shop.child("hong");
    let problem = shop
        .workspace
        .get(&broken)
        .unwrap()
        .problem
        .clone()
        .unwrap();
    assert_eq!(problem.line, Some(2));
    assert_eq!(
        problem.message,
        "giá trị bắt đầu bằng {{ phải đặt trong dấu nháy"
    );
    let refused = shop.workspace.save(&broken, request("Hỏng"), None);
    assert!(matches!(refused, Err(StoreError::Broken(_))));
    let root = shop.collection().to_owned();
    assert_eq!(shop.workspace.tree(&root).unwrap().children.len(), 1);
}

#[test]
fn any_text_survives_the_round_trip() {
    let mut shop = Shop::new();
    let texts = [
        "",
        " ",
        "yes",
        "null",
        "~",
        "1.0",
        "0x1F",
        "2024-01-01",
        "a: b",
        "a #b",
        "- a",
        "{{x}}",
        "a\nb",
        "a\n",
        "\n\n",
        " a\n  b\nc ",
        "a\r\nb",
        "\ttab",
        "\u{0}\u{7}",
        "\u{feff}x",
        "\u{2028}",
        "tiếng Việt 😀",
        "---\na",
        "\\n",
        "'\"",
    ];
    for text in texts {
        let id = shop.add(Doc::Request(Box::new(RequestDoc {
            name: format!("Chữ {text}"),
            url: text.into(),
            description: text.into(),
            headers: vec![Field::new(text, text)],
            body: BodyDoc {
                kind: BodyKind::Text,
                text: text.into(),
                ..BodyDoc::default()
            },
            scripts: Scripts {
                before_request: text.into(),
                after_response: text.into(),
            },
            ..RequestDoc::default()
        })));
        let before = shop.request(&id);
        let again = Workspace::open(shop.workspace.root()).unwrap();
        let after = again.get(&id).unwrap();
        assert_eq!(*after.doc, Doc::Request(Box::new(before)), "chữ {text:?}");
    }
}

#[test]
fn newer_format_is_refused_instead_of_damaged() {
    let shop = Shop::new();
    let root = shop.workspace.root().to_owned();
    std::fs::write(root.join("s1post.yaml"), "s1post: 99\nid: a\nname: b\n").unwrap();
    assert!(matches!(Workspace::open(root), Err(StoreError::Newer(99))));
}
