use super::super::json::hide;

fn hidden(text: &str) -> String {
    let mut text = text.to_owned();
    hide(&mut text, &mut |_, _| Some("***".to_owned()));
    text
}

#[test]
fn json_that_does_not_parse_as_one_value_is_still_searched() {
    for (from, to) in [
        (
            r#"{"items":[1],"access_token":"abcd-1234","next":{"a":"#,
            r#"{"items":[1],"access_token":"***","next":{"a":"#,
        ),
        (
            r#"{"access_token":"abcd-1234-bị-cắt"#,
            r#"{"access_token":"***"#,
        ),
        (
            "{\"token\": \"abcd-1234\"}\n{\"token\": \"efgh-5678\"}",
            "{\"token\": \"***\"}\n{\"token\": \"***\"}",
        ),
        (
            "event: \"lẻ\ndata: {\"token\":\"abcd-1234\"}",
            "event: \"lẻ\ndata: {\"token\":\"***\"}",
        ),
        (
            r#"<script>boot({"jwt" : "abcd-1234"})</script>"#,
            r#"<script>boot({"jwt" : "***"})</script>"#,
        ),
        (
            r#"{"body":"{\"password\":\"abc\",\"a\":1}"}"#,
            r#"{"body":"{\"password\":\"***\",\"a\":1}"}"#,
        ),
    ] {
        assert_eq!(hidden(from), to);
    }
}

#[test]
fn only_the_value_changes_not_a_key_or_field_with_the_same_text() {
    assert_eq!(
        hidden(r#"{"password":"password","kind":"password","pass":123456,"token_id":123456789}"#),
        r#"{"password":"***","kind":"password","pass":"***","token_id":123456789}"#
    );
}

#[test]
fn broken_text_ends_without_trouble() {
    for text in [
        "\"token\":",
        "\"token\":\"",
        "\"token\":\"\\",
        "\"token\":\"\\é",
        "\"",
        "\"\\",
    ] {
        hidden(text);
    }
}
