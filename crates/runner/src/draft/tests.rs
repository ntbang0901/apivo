use s1post_core::Headers;
use s1post_http::SendOptions;
use s1post_model::{BodyDef, BodyMode, Param, Settings, UrlDef};
use serde_json::{Value, json};

use super::*;

fn header(key: &str, value: &str) -> Param {
    Param {
        key: key.to_owned(),
        value: Some(value.to_owned()),
        ..Param::default()
    }
}

fn request(method: &str, headers: Vec<Param>, body: Option<BodyDef>) -> RequestDef {
    RequestDef {
        method: method.to_owned(),
        url: UrlDef::parse("http://h.test/x"),
        headers,
        body,
        ..RequestDef::default()
    }
}

fn body(mode: BodyMode) -> Option<BodyDef> {
    Some(BodyDef {
        mode: Some(mode),
        raw: Some("x".to_owned()),
        urlencoded: vec![header("a", "1")],
        ..BodyDef::default()
    })
}

/// Runs a request all the way through, with a fake signature in the middle.
fn finished(def: &RequestDef, settings: Value, identity: &Identity) -> Request {
    let settings = Settings(settings.as_object().unwrap().clone());
    let settings = RequestSettings::read(&settings, SendOptions::default());
    let draft = Draft::new(def, &settings, &FileAccess::new(".")).unwrap();
    let mut request = draft.unsigned();
    request.headers.push("X-Signature", "s");
    draft.finish(&mut request, identity);
    request
}

fn identity() -> Identity {
    Identity {
        user_agent: "s1post/test".to_owned(),
        request_id_header: None,
    }
}

fn names(headers: &Headers) -> String {
    let names: Vec<_> = headers.iter().map(|header| header.name.as_str()).collect();
    names.join(" ")
}

#[test]
fn header_order_matches_postman() {
    let typed = || vec![header("A", "1")];
    let raw = finished(
        &request("POST", typed(), body(BodyMode::Raw)),
        json!({}),
        &identity(),
    );
    assert_eq!(
        names(&raw.headers),
        "A X-Signature Content-Type User-Agent Accept Cache-Control Host Accept-Encoding Connection"
    );
    let mut json = body(BodyMode::Raw);
    json.as_mut().unwrap().language = Some("json".to_owned());
    let json = finished(&request("POST", typed(), json), json!({}), &identity());
    assert!(names(&json.headers).starts_with("A Content-Type X-Signature User-Agent"));
    let form = finished(
        &request("POST", typed(), body(BodyMode::UrlEncoded)),
        json!({}),
        &identity(),
    );
    assert!(names(&form.headers).ends_with("Connection Content-Type"));
}

#[test]
fn typed_headers_replace_the_automatic_ones() {
    let typed = vec![
        header("user-agent", "mine"),
        header("HOST", "other"),
        header("accept", ""),
    ];
    let sent = finished(&request("GET", typed, None), json!({}), &identity());
    assert_eq!(
        names(&sent.headers),
        "user-agent HOST accept X-Signature Cache-Control Accept-Encoding Connection"
    );
    assert_eq!(sent.headers.get("Host"), Some("other"));
}

#[test]
fn hidden_headers_are_not_added() {
    let settings = json!({"disabledSystemHeaders": {"user-agent": true, "content-type": true}});
    let sent = finished(
        &request("POST", vec![], body(BodyMode::Raw)),
        settings,
        &identity(),
    );
    assert_eq!(
        names(&sent.headers),
        "X-Signature Accept Cache-Control Host Accept-Encoding Connection"
    );
}

#[test]
fn disabled_and_nameless_headers_are_dropped_but_duplicates_stay() {
    let mut off = header("Off", "1");
    off.disabled = true;
    let typed = vec![
        off,
        header(" ", "x"),
        header("X", "1"),
        header("x", "2"),
        header(" T ", "3"),
    ];
    let sent = finished(&request("GET", typed, None), json!({}), &identity());
    assert!(names(&sent.headers).starts_with("X x T X-Signature"));
}

#[test]
fn a_wrong_typed_content_type_is_replaced_in_place() {
    let typed = vec![header("Content-Type", "x/y"), header("Z", "1")];
    let sent = finished(
        &request("POST", typed, body(BodyMode::UrlEncoded)),
        json!({}),
        &identity(),
    );
    assert!(names(&sent.headers).starts_with("Content-Type Z X-Signature"));
    assert_eq!(
        sent.headers.get("Content-Type"),
        Some("application/x-www-form-urlencoded")
    );
}

#[test]
fn a_typed_content_type_stays_when_the_automatic_one_is_off() {
    let typed = vec![header("Content-Type", "x/y")];
    let sent = finished(
        &request("POST", typed, body(BodyMode::UrlEncoded)),
        json!({"disabledSystemHeaders": {"content-type": true}}),
        &identity(),
    );
    assert_eq!(sent.headers.get("Content-Type"), Some("x/y"));
}

#[test]
fn get_loses_its_body_unless_asked_to_keep_it() {
    for method in ["GET", "get", "HEAD", "COPY", "PURGE", "UNLOCK", ""] {
        let def = request(method, vec![], body(BodyMode::Raw));
        let sent = finished(&def, json!({}), &identity());
        assert!(
            sent.body.is_empty() && !sent.headers.contains("Content-Type"),
            "{method}"
        );
        let kept = finished(&def, json!({"disableBodyPruning": true}), &identity());
        assert_eq!(kept.body.len(), 1, "{method}");
    }
    let options = finished(
        &request("OPTIONS", vec![], body(BodyMode::Raw)),
        json!({}),
        &identity(),
    );
    assert_eq!(options.body.len(), 1);
}

#[test]
fn method_is_upper_case_and_defaults_to_get() {
    let sent = |method| finished(&request(method, vec![], None), json!({}), &identity()).method;
    assert_eq!(sent("post"), "POST");
    assert_eq!(sent(" "), "GET");
    assert_eq!(sent("Foo"), "FOO");
}

#[test]
fn request_id_is_added_only_when_named() {
    let identity = Identity {
        request_id_header: Some("X-Request-Id".to_owned()),
        ..identity()
    };
    let sent = || finished(&request("GET", vec![], None), json!({}), &identity);
    let first = sent().headers.get("x-request-id").unwrap().to_owned();
    assert_eq!(first.len(), 36);
    assert_ne!(sent().headers.get("x-request-id"), Some(first.as_str()));
}

#[test]
fn credentials_in_the_url_become_basic_auth() {
    let mut def = request("GET", vec![], None);
    def.url = UrlDef::parse("http://us%20er:p%40ss@h.test/x");
    let sent = finished(&def, json!({}), &identity());
    assert_eq!(
        sent.headers.get("Authorization"),
        Some("Basic dXMgZXI6cEBzcw==")
    );
    def.headers = vec![header("Authorization", "mine")];
    let sent = finished(&def, json!({}), &identity());
    assert_eq!(sent.headers.get("Authorization"), Some("mine"));
}
