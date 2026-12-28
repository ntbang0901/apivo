use std::fs;

use s1post_model::{FormContent, FormPart};
use serde_json::json;

use super::*;

fn raw_body(text: &str, language: Option<&str>) -> BodyDef {
    BodyDef {
        mode: Some(BodyMode::Raw),
        raw: Some(text.to_owned()),
        language: language.map(str::to_owned),
        ..BodyDef::default()
    }
}

fn param(key: &str, value: Option<&str>) -> Param {
    Param {
        key: key.to_owned(),
        value: value.map(str::to_owned),
        ..Param::default()
    }
}

fn text_part(key: &str, value: &str) -> FormPart {
    FormPart {
        key: key.to_owned(),
        content: FormContent::Text(value.to_owned()),
        content_type: None,
        file_name: None,
        disabled: false,
        extra: Default::default(),
    }
}

fn build(def: &BodyDef, typed: Option<&str>) -> Payload {
    Payload::build(def, typed, &FileAccess::new(".")).unwrap()
}

fn sent(payload: &Payload) -> String {
    String::from_utf8(payload.body.read_all().unwrap().to_vec()).unwrap()
}

fn kind(payload: &Payload) -> Option<(&str, Place)> {
    let found = payload.content_type.as_ref()?;
    Some((found.value.as_str(), found.place))
}

#[test]
fn raw_type_follows_the_language() {
    for (language, expected) in [
        ("json", ("application/json", Place::BeforeSignature)),
        ("xml", ("application/xml", Place::AfterSignature)),
        ("html", ("text/html", Place::AfterSignature)),
        (
            "javascript",
            ("application/javascript", Place::AfterSignature),
        ),
        ("text", ("text/plain", Place::AfterSignature)),
        ("yaml", ("text/plain", Place::AfterSignature)),
    ] {
        let payload = build(&raw_body("x", Some(language)), None);
        assert_eq!(kind(&payload), Some(expected));
    }
    let plain = build(&raw_body("x", None), None);
    assert_eq!(kind(&plain), Some(("text/plain", Place::AfterSignature)));
}

#[test]
fn typed_content_type_wins_for_raw() {
    let payload = build(&raw_body("x", Some("json")), Some("x/y"));
    assert_eq!(kind(&payload), None);
    assert_eq!(sent(&payload), "x");
}

#[test]
fn nothing_is_sent_for_empty_disabled_or_unknown_bodies() {
    let mut disabled = raw_body("x", None);
    disabled.disabled = true;
    let unknown = BodyDef {
        mode: Some(BodyMode::Other("lạ".to_owned())),
        ..raw_body("x", None)
    };
    let no_file = BodyDef {
        mode: Some(BodyMode::File),
        ..BodyDef::default()
    };
    let no_fields = BodyDef {
        mode: Some(BodyMode::UrlEncoded),
        ..BodyDef::default()
    };
    for def in [
        raw_body("", None),
        disabled,
        unknown,
        no_file,
        no_fields,
        BodyDef::default(),
    ] {
        let payload = build(&def, None);
        assert!(
            payload.body.is_empty() && payload.content_type.is_none(),
            "{def:?}"
        );
    }
}

/// Expected results recorded from the reference engine.
#[test]
fn urlencoded_matches_postman() {
    let mut off = param("off", Some("1"));
    off.disabled = true;
    let def = BodyDef {
        mode: Some(BodyMode::UrlEncoded),
        urlencoded: vec![
            param("a b", Some("c&d=é+/~!*'()")),
            param("x", Some("")),
            param("y", None),
            off,
            param("", Some("z")),
            param("a%20b", Some("d%")),
        ],
        ..BodyDef::default()
    };
    let payload = build(&def, None);
    assert_eq!(
        sent(&payload),
        "a%20b=c%26d%3D%C3%A9%2B%2F~%21%2A%27%28%29&x=&y=&=z&a%2520b=d%25"
    );
    assert_eq!(kind(&payload), Some((FORM_URLENCODED, Place::Last)));
    let charset = "Application/X-WWW-Form-URLEncoded; charset=utf-8";
    assert_eq!(kind(&build(&def, Some(charset))), None);
    assert_eq!(
        kind(&build(&def, Some("x/y"))),
        Some((FORM_URLENCODED, Place::Last))
    );
}

/// Expected results recorded from the reference engine.
#[test]
fn graphql_matches_postman() {
    let body = |variables: Option<Value>, name: Option<&str>| {
        let def = BodyDef {
            mode: Some(BodyMode::GraphQl),
            graphql: Some(GraphQl {
                query: "{a(x:\"1\")}".to_owned(),
                variables,
                operation_name: name.map(str::to_owned),
            }),
            ..BodyDef::default()
        };
        sent(&build(&def, None))
    };
    let query = r#"{"query":"{a(x:\"1\")}""#;
    assert_eq!(body(None, None), format!("{query}}}"));
    assert_eq!(body(Some(json!("  ")), Some("")), format!("{query}}}"));
    assert_eq!(
        body(Some(json!("{\"x\": 7 }")), Some("A")),
        format!("{query},\"operationName\":\"A\",\"variables\":{{\"x\": 7 }}}}")
    );
    assert_eq!(
        body(Some(json!({"x": 1})), None),
        format!("{query},\"variables\":{{\"x\":1}}}}")
    );
}

#[test]
fn multipart_keeps_a_typed_boundary_and_adds_a_missing_one() {
    let def = BodyDef {
        mode: Some(BodyMode::FormData),
        formdata: vec![text_part("a", "1")],
        ..BodyDef::default()
    };
    let own = build(&def, Some("multipart/form-data; Boundary=\"abc\""));
    assert_eq!(kind(&own), None);
    assert!(sent(&own).starts_with("--abc\r\n"));
    for typed in [None, Some("x/y"), Some("multipart/form-data;")] {
        let payload = build(&def, typed);
        let (value, place) = kind(&payload).unwrap();
        let boundary = value
            .strip_prefix("multipart/form-data; boundary=")
            .unwrap();
        assert_eq!(place, Place::Last);
        assert!(
            sent(&payload).starts_with(&format!("--{boundary}\r\n")),
            "{typed:?}"
        );
    }
}

#[test]
fn boundaries_never_repeat() {
    assert_ne!(new_boundary(), new_boundary());
}

#[test]
fn file_body_takes_its_type_from_the_extension() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.json"), "{}").unwrap();
    let files = FileAccess::new(dir.path());
    let def = |path: &str| BodyDef {
        mode: Some(BodyMode::File),
        file: Some(FileSource::Path(path.to_owned())),
        ..BodyDef::default()
    };
    let payload = Payload::build(&def("a.json"), None, &files).unwrap();
    assert_eq!(
        kind(&payload),
        Some(("application/json", Place::AfterLength))
    );
    assert_eq!(sent(&payload), "{}");
    assert!(Payload::build(&def("mất.json"), None, &files).is_err());
}

#[test]
fn inline_file_content_is_base64() {
    let def = BodyDef {
        mode: Some(BodyMode::File),
        file: Some(FileSource::Content("Y2jhu68=".to_owned())),
        ..BodyDef::default()
    };
    assert_eq!(sent(&build(&def, None)), "chữ");
}
