use s1post_store::{BodyDoc, PartKind};
use serde_json::json;

use super::*;

fn body_of(content: Value) -> RequestDoc {
    let body = json!({ "requestBody": { "content": content } });
    let bundle = import_paths(json!({ "/a": { "post": body } }));
    requests(&bundle)[0].clone()
}

#[test]
fn json_goes_first_and_other_bodies_stay_one_click_away() {
    let request = body_of(json!({
        "application/xml": { "example": "<a>1</a>" },
        "application/json": {
            "schema": { "type": "object", "required": ["n"], "properties": { "n": { "type": "integer" } } },
            "examples": {
                "sai": { "value": { "n": "x" } },
                "mèo": { "summary": "Mèo 🐱", "value": { "n": 1 } },
                "chó": { "value": { "n": 2 } },
            },
        },
    }));
    assert_eq!(request.body.text, "{\n  \"n\": 1\n}");
    let saved: Vec<_> = request
        .saved_bodies
        .iter()
        .map(|one| (one.name.as_str(), one.body.text.replace(['\n', ' '], "")))
        .collect();
    let text = |text: &str| text.to_owned();
    assert_eq!(
        saved,
        [
            ("JSON – Mèo 🐱", text("{\"n\":1}")),
            ("JSON – chó", text("{\"n\":2}")),
            ("JSON – sai", text("{\"n\":\"x\"}")),
            ("XML", text("<a>1</a>")),
        ]
    );
    // Switching to another body still allows going back to the first one.
    assert_eq!(request.saved_bodies[0].body, request.body);
    assert_eq!(rows(&request.headers), [""; 0]);
}

#[test]
fn an_unusual_content_type_is_written_down() {
    for (media, kind, expected) in [
        ("application/json", BodyKind::Json, None),
        ("application/json; charset=utf-8", BodyKind::Json, None),
        (
            "application/merge-patch+json",
            BodyKind::Json,
            Some("application/merge-patch+json"),
        ),
        ("application/xml", BodyKind::Xml, None),
        ("text/xml", BodyKind::Xml, Some("text/xml")),
        ("text/plain", BodyKind::Text, None),
        ("text/csv", BodyKind::Text, Some("text/csv")),
        (
            "application/x-yaml",
            BodyKind::Text,
            Some("application/x-yaml"),
        ),
        ("image/png", BodyKind::File, Some("image/png")),
        ("*/*", BodyKind::Json, None),
    ] {
        let request = body_of(json!({ media: { "schema": { "type": "string" } } }));
        assert_eq!(request.body.kind, kind, "{media}");
        let written = request
            .headers
            .iter()
            .find(|row| row.name == "Content-Type");
        assert_eq!(
            written.and_then(|row| row.value.as_deref()),
            expected,
            "{media}"
        );
    }
    let request = body_of(
        json!({ "application/octet-stream": { "schema": { "type": "string", "format": "binary" } } }),
    );
    assert_eq!(request.body.kind, BodyKind::File);
}

#[test]
fn one_body_under_many_types_is_not_repeated() {
    let schema =
        json!({ "schema": { "type": "object", "properties": { "a": { "type": "integer" } } } });
    let request = body_of(json!({
        "application/json": schema, "text/json": schema, "application/*+json": schema,
    }));
    assert_eq!(request.saved_bodies, []);
    let request = body_of(json!({
        "text/csv": { "example": "a,b" }, "application/vnd.a+csv": { "example": "a;b" },
    }));
    assert_eq!(request.saved_bodies.len(), 2);
    let header = &request.headers[0];
    assert_eq!(header.value.as_deref(), Some("text/csv"));
    assert!(
        header.description.contains("application/vnd.a+csv"),
        "{}",
        header.description
    );
}

#[test]
fn fields_of_a_form_become_rows() {
    let schema = json!({
        "type": "object",
        "required": ["tên", "nhãn"],
        "properties": {
            "tên": { "type": "string", "example": "Mèo", "description": "Tên thú" },
            "nhãn": { "type": "array", "items": { "type": "string" }, "example": ["a", "b"] },
            "chủ": { "type": "object", "properties": { "id": { "type": "integer" } } },
            "ảnh": { "type": "string", "format": "binary" },
            "mã": { "type": "string", "readOnly": true },
        },
    });
    let form = body_of(json!({ "application/x-www-form-urlencoded": {
        "schema": schema, "encoding": { "nhãn": { "explode": false } },
    }}));
    assert_eq!(form.body.kind, BodyKind::Form);
    assert_eq!(
        rows(&form.body.form),
        [
            "tên=Mèo",
            "nhãn=a,b",
            "chủ={\"id\":1} (off)",
            "ảnh=string (off)"
        ]
    );
    assert_eq!(form.body.form[0].description, "Tên thú");

    let multipart = body_of(json!({ "multipart/form-data": {
        "schema": schema, "encoding": { "ảnh": { "contentType": "image/png" } },
    }}));
    let BodyDoc { kind, parts, .. } = &multipart.body;
    assert_eq!(*kind, BodyKind::Multipart);
    let parts: Vec<_> = parts
        .iter()
        .map(|part| {
            (
                part.name.as_str(),
                part.value.as_str(),
                part.content_type.as_str(),
                part.enabled,
            )
        })
        .collect();
    assert_eq!(
        parts,
        [
            ("tên", "Mèo", "", true),
            ("nhãn", "a", "", true),
            ("nhãn", "b", "", true),
            ("chủ", "{\"id\":1}", "application/json", false),
            ("ảnh", "", "image/png", false),
        ]
    );
    assert_eq!(multipart.body.parts[4].kind, PartKind::File);
}

#[test]
fn a_form_without_fields_is_no_body() {
    let form = json!({ "schema": { "type": "object", "properties": {} } });
    let request = body_of(json!({ "application/x-www-form-urlencoded": form }));
    assert_eq!(request.body.kind, BodyKind::None);
}

#[test]
fn xml_uses_the_names_of_the_schema() {
    let request = body_of(json!({ "application/xml": { "schema": {
        "type": "object",
        "xml": { "name": "Thú", "namespace": "http://a.vn", "prefix": "t" },
        "properties": {
            "id": { "type": "integer", "xml": { "attribute": true } },
            "tên": { "type": "string", "example": "a < b & \"c\"" },
            "rời": { "type": "array", "items": { "type": "integer", "xml": { "name": "số" } }, "example": [1, 2] },
            "gói": { "type": "array", "xml": { "wrapped": true, "name": "nhãn" },
                     "items": { "type": "object", "properties": { "x": { "type": "boolean" } } } },
            "2 từ": { "type": "string", "example": "" },
        },
    }}}));
    assert_eq!(
        request.body.text,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <t:Thú xmlns:t=\"http://a.vn\" id=\"1\">\n\
         \x20 <tên>a &lt; b &amp; &quot;c&quot;</tên>\n\
         \x20 <số>1</số>\n  <số>2</số>\n\
         \x20 <nhãn>\n    <nhãn>\n      <x>true</x>\n    </nhãn>\n  </nhãn>\n\
         \x20 <_2_từ/>\n\
         </t:Thú>"
    );
}

#[test]
fn every_named_answer_becomes_an_example() {
    let bundle = import_paths(json!({ "/a": { "get": { "responses": {
        "200": {
            "description": "Xong\nDòng hai",
            "headers": { "X-Left": { "schema": { "type": "integer", "minimum": 7 } } },
            "content": {
                "text/csv": { "example": "a,b" },
                "application/json": { "examples": {
                    "một": { "value": [1] }, "hai": { "summary": "Hai cái", "value": [1, 2] },
                } },
            },
        },
        "4XX": { "description": "", "content": { "application/json": { "schema": {
            "type": "object", "properties": {
                "code": { "type": "integer" }, "secret": { "type": "string", "writeOnly": true },
            },
        } } } },
        "default": { "description": "Lỗi khác", "content": { "image/png": {} } },
    } } } }));
    let request = requests(&bundle)[0];
    let found: Vec<_> = request
        .examples
        .iter()
        .map(|one| {
            let body = one.response.body.replace(['\n', ' '], "");
            (one.name.as_str(), one.response.status, body)
        })
        .collect();
    let text = |text: &str| text.to_owned();
    assert_eq!(
        found,
        [
            ("một", 200, text("[1]")),
            ("Hai cái", 200, text("[1,2]")),
            ("Bad Request", 400, text("{\"code\":1}")),
            ("Lỗi khác", 0, text("")),
        ]
    );
    assert_eq!(
        rows(&request.examples[0].response.headers),
        ["Content-Type=application/json", "X-Left=7"]
    );
}
