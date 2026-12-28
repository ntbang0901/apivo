use s1post_model::{Encoding, RequestDef, substitute};
use serde_json::{Value, json};

fn none(_: &str) -> Option<String> {
    None
}

#[test]
fn replaces_variables_like_postman() {
    let data: Value = serde_json::from_str(include_str!("fixtures/substitute.json")).unwrap();
    let values = data["values"].as_object().unwrap();
    let lookup = |name: &str| values.get(name).map(|v| v.as_str().unwrap().to_owned());
    let cases = data["cases"].as_array().unwrap();
    assert!(cases.len() >= 45);
    for case in cases {
        let input = case["input"].as_str().unwrap();
        let got = substitute(input, &lookup, &mut vec![]);
        assert_eq!(got, case["postman"].as_str().unwrap(), "{input}");
    }
}

#[test]
fn reports_each_missing_name_once_in_order() {
    let lookup = |name: &str| (name == "a").then(|| "{{x}}{{y}}".to_owned());
    let mut missing = vec!["y".to_owned()];
    let text = substitute("{{z}} {{a}} {{x}} {{w{{a}}}}", &lookup, &mut missing);
    assert_eq!(text, "{{z}} {{x}}{{y}} {{x}} {{w{{x}}{{y}}}}");
    assert_eq!(missing, ["y", "z", "x"]);
}

#[test]
fn a_variable_pointing_at_itself_is_not_missing() {
    let lookup = |_: &str| Some("{{self}}".to_owned());
    let mut missing = vec![];
    assert_eq!(substitute("{{self}}", &lookup, &mut missing), "{{self}}");
    assert!(missing.is_empty());
}

#[test]
fn every_occurrence_asks_again_so_random_values_differ() {
    let count = std::cell::Cell::new(0);
    let lookup = |_: &str| {
        count.set(count.get() + 1);
        Some(count.get().to_string())
    };
    assert_eq!(substitute("{{$r}}-{{$r}}", &lookup, &mut vec![]), "1-2");
}

#[test]
fn values_that_multiply_do_not_eat_all_memory() {
    let lookup = |_: &str| Some("{{g}}".repeat(50));
    let text = substitute("{{g}}", &lookup, &mut vec![]);
    assert!(text.len() < 200 << 20);
}

#[test]
fn unclosed_braces_stay_fast() {
    let text = "{".repeat(200_000);
    assert_eq!(substitute(&text, &none, &mut vec![]), text);
    let text = "{{a".repeat(100_000);
    assert_eq!(substitute(&text, &none, &mut vec![]), text);
}

#[test]
fn resolve_reaches_every_place_with_text() {
    let request = RequestDef::from_value(&json!({
        "method": "{{m}}",
        "url": {"host": ["{{h}}"], "path": [":id"], "variable": [{"key": "id", "value": "{{v}}"}]},
        "header": [{"key": "{{k}}", "value": "{{v}}"}],
        "auth": {"type": "oauth2", "oauth2": [{"key": "tokens", "value": [{"a": "{{v}}"}]}]},
        "proxy": {"host": "{{v}}"},
        "certificate": {"passphrase": "{{v}}"},
        "body": {
            "mode": "graphql",
            "raw": "{{v}}",
            "urlencoded": [{"key": "{{k}}", "value": "{{v}}"}],
            "formdata": [
                {"key": "{{k}}", "value": "{{v}}", "type": "text", "contentType": "{{v}}"},
                {"key": "f", "type": "file", "src": ["{{v}}"], "fileName": "{{v}}"}
            ],
            "file": {"src": "{{v}}"},
            "graphql": {"query": "{{v}}", "variables": {"x": ["{{v}}", 1]}, "operationName": "{{v}}"}
        }
    }))
    .unwrap();
    let lookup = |name: &str| {
        Some(
            match name {
                "m" => "post",
                "h" => "https://h.com:81/api",
                "k" => "KEY",
                "v" => "VAL",
                _ => return None,
            }
            .to_owned(),
        )
    };
    let mut missing = vec![];
    let done = request.resolve(&lookup, &mut missing);
    assert_eq!(missing, Vec::<String>::new());
    let written = done.to_value();
    assert!(!written.to_string().contains("{{"), "{written}");
    assert_eq!(done.method, "POST");
    assert_eq!(
        done.url.to_wire(Encoding::Standard).unwrap().to_string(),
        "https://h.com:81/api/VAL"
    );
    assert_eq!(written["header"][0], json!({"key": "KEY", "value": "VAL"}));
    assert_eq!(written["auth"]["oauth2"][0]["value"], json!([{"a": "VAL"}]));
    assert_eq!(written["certificate"]["passphrase"], json!("VAL"));
    assert_eq!(written["body"]["formdata"][1]["src"], json!("VAL"));
    assert_eq!(
        written["body"]["graphql"]["variables"],
        json!({"x": ["VAL", 1]})
    );
}

#[test]
fn names_used_only_by_disabled_rows_are_not_missing() {
    let request = RequestDef::from_value(&json!({
        "url": {"raw": "http://h.com/?a={{q}}", "protocol": "http", "host": "h.com",
            "query": [{"key": "a", "value": "{{q}}", "disabled": true}]},
        "header": [{"key": "x", "value": "{{off}}", "disabled": true}, {"key": "y", "value": "{{on}}"}],
        "description": "xem {{docs}}",
        "body": {"mode": "formdata", "raw": "{{other_mode}}", "formdata": [
            {"key": "a", "value": "{{off_part}}", "type": "text", "disabled": true},
            {"key": "b", "value": "{{on_part}}", "type": "text"}
        ]}
    }))
    .unwrap();
    let mut missing = vec![];
    let done = request.resolve(&none, &mut missing);
    assert_eq!(missing, ["on", "on_part"]);
    assert_eq!(done.headers.len(), 2);
    assert_eq!(done.method, "GET");

    let mut body = done.body.unwrap();
    body.disabled = true;
    let request = RequestDef {
        body: Some(body),
        ..RequestDef::default()
    };
    let mut missing = vec![];
    request.resolve(&none, &mut missing);
    assert_eq!(missing, Vec::<String>::new());
}

/// A variable holding a whole base64 file must not make the variables after it be skipped.
#[test]
fn a_huge_value_does_not_stop_the_other_variables() {
    let file = "x".repeat(65 << 20);
    let lookup = |name: &str| {
        Some(match name {
            "file" => file.clone(),
            "name" => "{{first}}".to_owned(),
            _ => "An".to_owned(),
        })
    };
    let text = substitute("{{file}}|{{name}}|{{name}}", &lookup, &mut vec![]);
    assert_eq!(&text[file.len()..], "|An|An");
}
