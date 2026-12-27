use serde_json::json;

use crate::{
    collection::tests::{collection, import_with, notes, outline, requests, rows},
    testing::Folder,
};

const API: &[(&str, &str)] = &[
    (
        "api.raml",
        include_str!("../../tests/fixtures/raml/api.raml"),
    ),
    (
        "kho.raml",
        include_str!("../../tests/fixtures/raml/inventory.raml"),
    ),
    (
        "oauth.raml",
        include_str!("../../tests/fixtures/raml/oauth.raml"),
    ),
    (
        "bat-dau.md",
        include_str!("../../tests/fixtures/raml/getting-started.md"),
    ),
    (
        "schemas/cu.json",
        include_str!("../../tests/fixtures/raml/schemas/legacy.json"),
    ),
];

fn compact(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join("")
}

#[test]
fn libraries_types_traits_and_resource_types_come_together() {
    let bundle = import_with(&Folder::new(API), "api.raml", json!({}));
    assert_eq!(
        notes(&bundle),
        [
            ": Có nhiều cách xác thực. Đang dùng oauth, ngoài ra còn khóa",
            ": OAuth 2.0 (oauth) có nhiều cách lấy token. Đang dùng Authorization Code, ngoài ra còn Implicit",
        ]
    );
    assert_eq!(
        outline(&bundle.collections[0].children),
        "songs[/songs, Thêm bài hát, /songs/{songId}, /songs/{songId}/file.{đuôi} (deprecated)], /old"
    );
    let doc = collection(&bundle);
    assert_eq!(
        doc.description,
        "## Bắt đầu\n\nXin khóa ở trang tài khoản.\n\nv2"
    );
    assert_eq!(
        doc.variables[0].value,
        Some(json!("https://{{vùng}}.nhac.example.com/v2"))
    );
    assert_eq!(doc.variables[1].value, Some(json!("hn")));
    let auth = doc.auth.as_ref().unwrap();
    assert_eq!(
        (auth.kind.as_str(), &auth.params["scope"]),
        ("oauth2", &json!("đọc"))
    );
    let client = doc.variables.iter().find(|one| one.name == "clientId");
    assert_eq!(
        client.unwrap().description,
        "Tạo app ở trang nhà phát triển"
    );

    let found = requests(&bundle);
    let [list, add, one, file, old] = &found[..] else {
        panic!()
    };
    assert_eq!(
        rows(&list.params),
        ["q=string (tắt)", "page=1", "size=1 (tắt)"]
    );
    assert_eq!(list.params[2].description, "Tối đa 50 cho song");
    let song = "{\"mã\":1,\"tên\":\"Nắngấm\",\"dài\":30,\"casĩ\":[{\"tên\":\"string\",\"tuổi\":1.5}],\"pháthành\":\"2026-01-01\"}";
    assert_eq!(
        compact(&list.examples[0].response.body),
        format!("[{song}]")
    );
    assert_eq!(compact(&add.body.text), song);
    assert_eq!(add.auth.as_ref().unwrap().params["key"], json!("X-Key"));
    assert_eq!(add.examples[0].name, "Đã thêm");
    assert_eq!(rows(&one.path_params), ["songId=100"]);
    let names: Vec<_> = one.examples.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["một", "hai"]);
    assert_eq!(
        compact(&one.examples[0].response.body),
        "{\"mã\":1,\"tên\":\"Một\",\"casĩ\":[],\"pháthành\":\"2026-01-02\"}"
    );
    assert_eq!(file.auth.as_ref().unwrap().kind, "none");
    assert_eq!(file.url, "{{baseUrl}}/songs/:songId/file.{{đuôi}}");
    let parts: Vec<_> = file
        .body
        .parts
        .iter()
        .map(|part| (part.name.as_str(), part.enabled))
        .collect();
    assert_eq!(parts, [("file", true), ("ghi chú", false)]);
    assert_eq!(compact(&old.body.text), "{\"a\":3}");
}

#[test]
fn the_older_version_has_its_own_defaults() {
    let text = "#%RAML 0.8\ntitle: Cũ\nbaseUri: http://a.vn/{version}\nversion: 1\nmediaType: application/json\n\
        schemas:\n  - thú: '{\"type\":\"object\",\"properties\":{\"tên\":{\"type\":\"string\"}}}'\n\
        traits:\n  - paged:\n      queryParameters: { page: { type: integer } }\n\
        securitySchemes:\n  - cũ: { type: OAuth 1.0 }\nsecuredBy: [cũ]\n\
        /pets:\n  is: [paged]\n  get:\n    queryParameters: { sort: { required: true }, tag: { repeat: true, example: a } }\n\
        \x20   responses: { 200: { body: { schema: thú } } }\n\
        \x20 post:\n    body:\n      application/x-www-form-urlencoded:\n\
        \x20       formParameters: { name: { required: true, example: Mèo }, note: }\n";
    let bundle = import_with(&Folder::new(&[("a.raml", text)]), "a.raml", json!({}));
    let auth = collection(&bundle).auth.as_ref().unwrap();
    assert_eq!(auth.kind, "oauth1");
    assert_eq!(auth.params["consumerSecret"], json!("{{consumerSecret}}"));
    let found = requests(&bundle);
    assert_eq!(
        rows(&found[0].params),
        ["sort=string", "tag=a (tắt)", "page=1 (tắt)"]
    );
    assert_eq!(
        compact(&found[0].examples[0].response.body),
        "{\"tên\":\"string\"}"
    );
    assert_eq!(rows(&found[1].body.form), ["name=Mèo", "note=string (tắt)"]);
    assert_eq!(notes(&bundle), [""; 0]);
}

#[test]
fn what_is_missing_is_told_and_the_rest_still_comes() {
    let text = "#%RAML 1.0\ntitle: A\nbaseUri: http://a.vn\ntypes:\n  X: !include mất.raml\n\
        /a:\n  type: lạ\n  get:\n    is: [không có]\n    body: { type: Y }\n/b: { get: }\n";
    let bundle = import_with(&Folder::new(&[("a.raml", text)]), "a.raml", json!({}));
    assert_eq!(outline(&bundle.collections[0].children), "/a, /b");
    let notes = notes(&bundle);
    assert_eq!(
        notes,
        [
            ": Không đọc được mất.raml: không có file mất.raml (dòng 5)",
            ": Không có resourceType nào tên là lạ (dòng 7)",
            ": Không có trait nào tên là không có (dòng 9)",
            ": Không có kiểu nào tên là Y (dòng 10)",
        ]
    );
}

#[test]
fn an_overlay_is_laid_over_the_file_it_extends() {
    let folder = Folder::new(&[
        (
            "a.raml",
            "#%RAML 1.0\ntitle: Books\nbaseUri: http://a.vn\n/books: { get: { displayName: List } }\n",
        ),
        (
            "vi.raml",
            "#%RAML 1.0 Overlay\nextends: a.raml\ntitle: Sách\n/books: { get: { displayName: Danh sách } }\n",
        ),
    ]);
    let bundle = import_with(&folder, "vi.raml", json!({}));
    assert_eq!(collection(&bundle).name, "Sách");
    assert_eq!(outline(&bundle.collections[0].children), "Danh sách");
}
