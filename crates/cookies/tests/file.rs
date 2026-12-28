//! Sample file exported by `@postman/tough-cookie` 4.1.3-postman.1.

mod common;

use common::{NOW, url};
use s1post_cookies::{CookieError, Jar};
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("fixtures/tough-cookie.json");
/// After cookie `gone` in the sample file has expired.
const LATER: i64 = NOW;

#[test]
fn reads_what_tough_cookie_wrote() {
    let jar = Jar::from_json(SAMPLE).unwrap();
    assert_eq!(
        jar.header_for_at(&url("https://a.example.com/x/y"), LATER)
            .unwrap(),
        "first=1; second=1; long=1; exp=1; sid=\"a b\""
    );
    assert_eq!(
        jar.header_for_at(&url("http://localhost/"), LATER).unwrap(),
        "nameless"
    );

    let all = jar.all_at(LATER);
    let get = |name: &str| all.iter().find(|c| c.name == name).unwrap();
    let sid = get("sid");
    assert!(sid.secure && sid.http_only && !sid.host_only);
    assert_eq!(sid.same_site.as_deref(), Some("lax"));
    assert_eq!(sid.expires, None);
    assert_eq!(sid.created, 1_798_194_030);
    assert_eq!(get("long").expires, Some(1_798_194_030 + 2_000_000_000));
    assert_eq!(get("exp").expires, Some(4_039_372_800));
    assert!(get("second").host_only);
}

#[test]
fn writes_the_same_fields_tough_cookie_writes() {
    let written = Jar::from_json(SAMPLE).unwrap().to_json();
    let original: Value = serde_json::from_str(SAMPLE).unwrap();
    for key in [
        "version",
        "storeType",
        "enableLooseMode",
        "allowSpecialUseDomain",
        "prefixSecurity",
    ] {
        assert!(written.get(key).is_some(), "{key} is missing");
    }
    let by_name = |doc: &Value, name: &str| {
        doc["cookies"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["key"] == name)
            .unwrap()
            .clone()
    };
    for name in ["sid", "first", "second"] {
        let (got, mut want) = (by_name(&written, name), by_name(&original, name));
        want.as_object_mut().unwrap().remove("pathIsDefault");
        assert_eq!(got, want, "{name}");
    }
    assert_eq!(
        by_name(&written, "exp")["expires"],
        "2098-01-01T00:00:00.000Z"
    );
    let nameless = written["cookies"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (nameless.get("key"), &nameless["value"]),
        (None, &json!("nameless"))
    );
}

#[test]
fn round_trip_keeps_every_cookie() {
    let jar = Jar::from_json(SAMPLE).unwrap();
    let again = Jar::from_json(&jar.to_json().to_string()).unwrap();
    assert_eq!(again.all(), jar.all());
    assert!(!jar.all().is_empty());
}

#[test]
fn unlimited_and_already_expired_ages_are_understood() {
    let one = |fields: &str| {
        let text = format!(
            r#"{{"cookies":[{{"key":"a","value":"1","domain":"h.com","path":"/",{fields}}}]}}"#
        );
        Jar::from_json(&text)
            .unwrap()
            .all_at(LATER)
            .first()
            .map(|c| c.expires)
    };
    assert_eq!(one(r#""expires":"Infinity""#), Some(None));
    assert_eq!(one(r#""expires":null,"maxAge":null"#), Some(None));
    assert_eq!(one(r#""maxAge":"-Infinity""#), None);
    assert_eq!(
        one(r#""maxAge":0,"expires":"2098-01-01T00:00:00.000Z""#),
        None
    );
    assert_eq!(one(r#""expires":"2020-01-01T00:00:00.000Z""#), None);
    // Numbers larger than i64 must still be written as a valid date.
    assert_eq!(one(r#""maxAge":1e30"#), Some(Some(253_402_300_799)));
}

#[test]
fn a_byte_order_mark_is_ignored() {
    assert!(
        Jar::from_json("\u{feff}{\"cookies\":[]}")
            .unwrap()
            .all()
            .is_empty()
    );
}

#[test]
fn wrong_files_are_refused_and_say_where() {
    for text in ["", "not json", "[]", "{}", r#"{"cookies":{}}"#] {
        assert!(
            matches!(Jar::from_json(text), Err(CookieError::File(_))),
            "{text}"
        );
    }
    let error =
        Jar::from_json(r#"{"cookies":[{"key":"a","domain":"h.com"},{"key":"b"}]}"#).unwrap_err();
    assert!(error.to_string().contains("cookie 2"), "{error}");
}

/// `Domain=com` is accepted from a file but never sent.
#[test]
fn a_public_suffix_in_a_file_is_not_sent_to_every_site() {
    let jar = Jar::from_json(
        r#"{"cookies":[
            {"key":"a","value":"1","domain":"com","path":"/","hostOnly":false},
            {"key":"b","value":"2","domain":"com.vn","path":"/","hostOnly":false},
            {"key":"c","value":"3","domain":"shop.com.vn","path":"/","hostOnly":false}
        ]}"#,
    )
    .unwrap();
    assert_eq!(jar.header_for_at(&url("http://example.com/"), LATER), None);
    assert_eq!(
        jar.header_for_at(&url("http://a.shop.com.vn/"), LATER)
            .unwrap(),
        "c=3"
    );
}

#[test]
fn the_last_copy_of_a_cookie_in_a_file_wins() {
    let jar = Jar::from_json(
        r#"{"cookies":[
            {"key":"a","value":"1","domain":"h.com","path":"/","creation":"2026-01-01T00:00:00.000Z"},
            {"key":"a","value":"x","domain":"h.com","path":"/x","creation":"2026-01-01T00:00:00.000Z"},
            {"key":"a","value":"2","domain":"H.com","path":"/","creation":"2026-01-02T00:00:00.000Z"}
        ]}"#,
    )
    .unwrap();
    assert_eq!(
        jar.header_for_at(&url("http://h.com/x"), LATER).unwrap(),
        "a=x; a=2"
    );
}

/// A script calling `pm.cookies.jar().set(url, "a", 5)` makes the reference write `5`, not `"5"`.
#[test]
fn a_value_that_is_not_text_does_not_block_the_file() {
    let jar = Jar::from_json(
        r#"{"cookies":[
            {"key":"a","value":5,"domain":"h.com","path":"/"},
            {"key":"b","value":true,"domain":"h.com","path":"/"},
            {"key":"c","value":null,"domain":"h.com","path":"/"}
        ]}"#,
    )
    .unwrap();
    assert_eq!(
        jar.header_for_at(&url("http://h.com/"), LATER).unwrap(),
        "a=5; b=true; c="
    );
}
