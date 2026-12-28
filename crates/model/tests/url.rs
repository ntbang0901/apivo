//! Checks splitting, joining and encoding URLs against reference results in `fixtures/`.

use s1post_core::{Variable, WireUrl, value_to_text};
use s1post_model::{Encoding, RequestDef, UrlDef, UrlError};
use serde_json::{Value, json};

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// What one case expects: the reference output, except the keys `s1post` overrides with a reason.
fn expected(case: &Value) -> Value {
    let mut want = case["postman"].clone();
    if let Some(own) = case.get("s1post") {
        assert!(own["reason"].is_string(), "no reason given: {case}");
        for (key, value) in own.as_object().unwrap() {
            want[key] = value.clone();
        }
    }
    want
}

fn error_name(error: &UrlError) -> &'static str {
    match error {
        UrlError::Empty => "empty",
        UrlError::Invalid(_) => "invalid",
        UrlError::Scheme(_) => "scheme",
    }
}

fn wire_json(url: &WireUrl) -> Value {
    let auth = url.username.as_ref().map(|user| match &url.password {
        Some(password) => format!("{user}:{password}"),
        None => user.clone(),
    });
    json!({
        "scheme": format!("{}:", url.scheme),
        "auth": auth,
        "host": url.host,
        "port": url.port.map(|port| port.to_string()),
        "path": url.path,
        "query": url.query.as_ref().map(|query| format!("?{query}")),
        "hash": url.fragment.as_ref().map(|hash| format!("#{hash}")),
    })
}

/// Brings the reference output into the same shape as `WireUrl`.
fn postman_wire(wire: &Value) -> Value {
    let mut wire = wire.clone();
    if let Some(host) = wire["host"].as_str() {
        wire["host"] = json!(host.trim_start_matches('[').trim_end_matches(']'));
    }
    if wire["port"] == "" {
        wire["port"] = Value::Null;
    }
    if wire["auth"] == "" {
        wire["auth"] = Value::Null;
    }
    wire
}

/// With encoding off, the reference leaves spaces and control characters and then fails at send time.
/// s1post encodes those and `#`, which must not be in the request line. A `?` in the path starts the query.
fn safe_raw(mut wire: Value) -> Value {
    let encode = |text: &str| -> String {
        text.chars()
            .map(|c| match c {
                '\0'..=' ' | '\u{7f}' => format!("%{:02X}", c as u32),
                _ => c.to_string(),
            })
            .collect()
    };
    let target = encode(
        &["path", "query"]
            .map(|key| wire[key].as_str().unwrap_or(""))
            .concat(),
    )
    .replace('#', "%23");
    let (path, query) = match target.find('?') {
        Some(at) => (&target[..at], json!(target[at..])),
        None => (target.as_str(), Value::Null),
    };
    wire["path"] = json!(path);
    wire["query"] = query;
    wire["auth"] = wire["auth"].as_str().map(encode).into();
    wire["hash"] = wire["hash"]
        .as_str()
        .map(|hash| format!("#{}", encode(&hash[1..])))
        .into();
    wire
}

fn parsed_json(url: &UrlDef) -> Value {
    json!({
        "protocol": url.protocol,
        "auth": url.auth,
        "host": url.host,
        "port": url.port,
        "path": url.path,
        "hash": url.hash,
        "query": url.query.iter()
            .map(|p| json!([p.key, p.value, p.disabled]))
            .collect::<Vec<_>>(),
        "variable": url.variables.iter()
            .map(|v| json!([v.key, v.value]))
            .collect::<Vec<_>>(),
    })
}

fn postman_parsed(parsed: &Value) -> Value {
    let auth = parsed["auth"]
        .as_object()
        .map(|auth| match auth.get("password") {
            Some(password) => format!(
                "{}:{}",
                value_to_text(&auth["user"]),
                value_to_text(password)
            ),
            None => value_to_text(&auth["user"]),
        });
    let host = parsed["host"].as_array().map(|labels| {
        labels
            .iter()
            .map(value_to_text)
            .collect::<Vec<_>>()
            .join(".")
    });
    let optional_text = |value: &Value| (!value.is_null()).then(|| value_to_text(value));
    json!({
        "protocol": parsed["protocol"],
        "auth": auth,
        "host": host,
        "port": optional_text(&parsed["port"]),
        "path": parsed["path"],
        "hash": parsed["hash"],
        "query": parsed["query"].as_array().unwrap().iter()
            .map(|p| json!([value_to_text(&p["key"]), p["value"], p["disabled"] == true]))
            .collect::<Vec<_>>(),
        "variable": parsed["variable"].as_array().unwrap().iter()
            .map(|v| json!([value_to_text(&v["key"]), v["value"]]))
            .collect::<Vec<_>>(),
    })
}

struct Report {
    count: usize,
    wrong: Vec<String>,
}

impl Report {
    fn check(&mut self, input: &Value, what: &str, got: &Value, want: &Value) {
        if got != want {
            self.wrong.push(format!(
                "{input}\n  {what}\n    got:  {got}\n    want: {want}"
            ));
        }
    }

    fn finish(self, at_least: usize) {
        assert!(self.count >= at_least, "only {} cases", self.count);
        assert!(
            self.wrong.is_empty(),
            "{} mismatches\n{}",
            self.wrong.len(),
            self.wrong.join("\n")
        );
    }
}

#[test]
fn parses_prints_and_encodes_like_postman() {
    let data = fixture(include_str!("fixtures/url_parse.json"));
    let mut report = Report {
        count: 0,
        wrong: vec![],
    };
    for case in data["cases"].as_array().unwrap() {
        report.count += 1;
        let input = &case["input"];
        let want = expected(case);
        let url = UrlDef::from_value(input);

        let parsed = want.get("own_parsed").cloned();
        let parsed = parsed.unwrap_or_else(|| postman_parsed(&want["parsed"]));
        report.check(input, "parse", &parsed_json(&url), &parsed);
        // The reference also replaces `:name` when printing, while `text` does not.
        if input.get("variable").is_none() {
            report.check(input, "join", &json!(url.text()), &want["text"]);
        }
        for (encode, key) in [(true, "wire"), (false, "raw")] {
            let got = match url.to_wire(if encode {
                Encoding::Standard
            } else {
                Encoding::Raw
            }) {
                Ok(wire) => wire_json(&wire),
                Err(error) => json!(error_name(&error)),
            };
            let want = match want.get("error") {
                Some(error) => error.clone(),
                None if encode => postman_wire(&want[key]),
                None => safe_raw(postman_wire(&want[key])),
            };
            report.check(input, key, &got, &want);
        }
        assert_eq!(
            UrlDef::from_value(&url.to_value()),
            url,
            "read back {input}"
        );
    }
    report.finish(300);
}

#[test]
fn sends_the_same_request_line_as_postman() {
    compare_sent(include_str!("fixtures/url_sent.json"), |case| {
        match case["encode"] != false {
            true => Encoding::Standard,
            false => Encoding::Raw,
        }
    });
}

/// The legacy processor encodes even with auto encoding off, so the case's `encode` changes nothing.
#[test]
fn old_rules_send_the_same_request_line_as_the_old_processor_of_postman() {
    compare_sent(include_str!("fixtures/url_old.json"), |_| Encoding::Old);
}

/// Sends every fixture case and compares the request line, the `Host` header and the auth taken from the URL.
fn compare_sent(fixtures: &str, encoding: impl Fn(&Value) -> Encoding) {
    let data = fixture(fixtures);
    let real = |text: &str| text.replace("__PORT__", "8123");
    let values = data["values"].as_object().unwrap();
    let lookup = |name: &str| {
        values.get(name).map(|value| match value {
            // The reference writes null as the text "null"; turning values into text is the caller's job.
            Value::Null => "null".to_owned(),
            other => real(&value_to_text(other)),
        })
    };
    let mut report = Report {
        count: 0,
        wrong: vec![],
    };
    for case in data["cases"].as_array().unwrap() {
        report.count += 1;
        let input = &case["input"];
        let want = expected(case);
        let url: Value = serde_json::from_str(&real(&input.to_string())).unwrap();
        let request = RequestDef::from_value(&json!({ "url": url })).unwrap();
        let resolved = request.resolve(&lookup, &mut vec![]);
        let got = match resolved.url.to_wire(encoding(case)) {
            Ok(wire) => {
                let decode = |text: &Option<String>| percent_decode(text.as_deref().unwrap_or(""));
                let basic = wire
                    .username
                    .is_some()
                    .then(|| format!("{}:{}", decode(&wire.username), decode(&wire.password)));
                json!({ "target": wire.target(), "host": wire.host_header(), "basic": basic })
            }
            Err(error) => json!({ "error": error_name(&error) }),
        };
        let want = match want.get("error") {
            Some(error) if !error.is_null() => json!({ "error": error }),
            _ => json!({
                "target": want["target"].as_str().map(real),
                "host": want["host"].as_str().map(real),
                "basic": want["basic"],
            }),
        };
        report.check(input, "send", &got, &want);
    }
    report.finish(100);
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = vec![];
    let mut at = 0;
    while at < bytes.len() {
        let hex = text
            .get(at + 1..at + 3)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn request_line_never_contains_spaces_or_control_characters() {
    let nasty: String = (0u8..=0x20).chain([0x7f]).map(char::from).collect();
    let url = UrlDef {
        host: Some("h.com".into()),
        path: Some(vec![nasty.clone(), ":id".into()]),
        query: vec![s1post_model::Param {
            key: nasty.clone(),
            value: Some(nasty.clone()),
            ..Default::default()
        }],
        hash: Some(nasty.clone()),
        auth: Some(format!("{nasty}:{nasty}")),
        variables: vec![Variable::new("id", nasty.clone())],
        ..Default::default()
    };
    for encoding in [Encoding::Standard, Encoding::Raw, Encoding::Old] {
        let wire = url.to_wire(encoding).unwrap();
        for part in [
            &wire.path,
            &wire.query.unwrap(),
            &wire.fragment.unwrap(),
            &wire.username.unwrap(),
            &wire.password.unwrap(),
        ] {
            assert!(
                part.bytes().all(|b| b > 0x20 && b != 0x7f),
                "{encoding:?} {part:?}"
            );
        }
    }
}

#[test]
fn raw_mode_keeps_everything_else_untouched() {
    let wire = UrlDef::parse("http://h.com/tiếng\"<>?q=việt'{}")
        .to_wire(Encoding::Raw)
        .unwrap();
    assert_eq!(wire.target(), "/tiếng\"<>?q=việt'{}");
}

#[test]
fn path_values_go_through_when_the_url_is_not_resolved_first() {
    let url = UrlDef::from_value(&json!({
        "raw": "http://h.com/:a/:b.json/:c",
        "protocol": "http", "host": ["h", "com"], "path": [":a", ":b.json", ":c"],
        "variable": [
            {"key": "a", "value": "x/y z"}, {"key": "b", "value": "?#"}, {"key": "c", "value": ""}
        ]
    }));
    assert_eq!(url.text(), "http://h.com/:a/:b.json/:c");
    assert_eq!(
        url.to_wire(Encoding::Standard).unwrap().path,
        "/x/y%20z/%3F%23.json/:c"
    );
}

#[test]
fn password_from_a_variable_does_not_change_the_host() {
    let request = RequestDef::from_value(&json!("https://{{user}}:{{pass}}@{{host}}/a")).unwrap();
    let lookup = |name: &str| {
        Some(
            match name {
                "user" => "an:binh",
                "pass" => "p@s/w?r#d:1",
                _ => "h.com",
            }
            .to_owned(),
        )
    };
    let wire = request
        .resolve(&lookup, &mut vec![])
        .url
        .to_wire(Encoding::Standard)
        .unwrap();
    assert_eq!(wire.host, "h.com");
    assert_eq!(wire.path, "/a");
    assert_eq!(percent_decode(&wire.username.unwrap()), "an:binh");
    assert_eq!(percent_decode(&wire.password.unwrap()), "p@s/w?r#d:1");
}

#[test]
fn url_errors_never_repeat_the_password() {
    for text in [
        "http://user:bimat/x@h.com/",
        "http://user:bi mat@h h/",
        "http://u:bimat@h:bimat/",
        "http://user@bimat bimat/",
        "http://{{x}}:bimat@{{y}}/",
    ] {
        let error = UrlDef::parse(text)
            .to_wire(Encoding::Standard)
            .unwrap_err()
            .to_string();
        assert!(!error.contains("bimat"), "{text}: {error}");
    }
}

#[test]
fn missing_host_value_names_the_variable() {
    let error = UrlDef::parse("{{base}}/x")
        .to_wire(Encoding::Standard)
        .unwrap_err();
    assert!(error.to_string().contains("{{base}}"), "{error}");
}

#[test]
fn ipv6_zone_is_kept_for_link_local_hosts() {
    for text in ["http://[fe80::1%25en0]:80/", "http://[fe80::1%en0]:80/"] {
        assert_eq!(
            UrlDef::parse(text)
                .to_wire(Encoding::Standard)
                .unwrap()
                .host,
            "fe80::1%en0"
        );
    }
}

#[test]
fn url_object_without_parts_falls_back_to_raw() {
    let url = UrlDef::from_value(&json!({
        "raw": "https://h.com/:id?a=1",
        "query": [{"key": "a", "value": "1"}, {"key": "b", "value": "2", "disabled": true}],
        "variable": [{"key": "id", "value": "7", "description": "mã"}],
        "la": true
    }));
    assert_eq!(
        url.to_wire(Encoding::Standard).unwrap().to_string(),
        "https://h.com/7?a=1"
    );
    assert_eq!(url.query.len(), 2);
    assert_eq!(url.extra["la"], json!(true));
    let written = url.to_value();
    assert_eq!(written["variable"][0]["description"], json!("mã"));
    assert_eq!(written["raw"], json!("https://h.com/:id?a=1"));
    assert_eq!(written["host"], json!(["h", "com"]));
    assert_eq!(UrlDef::from_value(&written), url);
}

#[test]
fn a_resolved_url_shows_no_leftover_path_variable() {
    let request = RequestDef::from_value(&json!({"url": {
        "protocol": "http", "host": ["h", "com"], "path": [":id"],
        "variable": [{"key": "id", "value": "5", "description": "mã"}]
    }}))
    .unwrap();
    let url = request.resolve(&|_: &str| None, &mut vec![]).url.to_value();
    assert_eq!(url["raw"], json!("http://h.com/5"));
    assert_eq!(url.get("variable"), None);
}

#[test]
fn unknown_url_keys_are_kept_even_when_null() {
    let written = UrlDef::from_value(&json!({"host": "h", "la": null, "hash": null})).to_value();
    assert_eq!(written.get("la"), Some(&Value::Null));
    assert_eq!(written.get("hash"), None);
}

#[test]
fn printing_a_parsed_url_gives_the_same_text() {
    for text in [
        "{{base}}/://x",
        "{{base}}/https://h.com/a?b=c#d",
        "HTTP://u:p@h.com:80/a//b/?&a&=b#",
    ] {
        assert_eq!(UrlDef::parse(text).text(), text);
    }
}

#[test]
fn resolving_keeps_unknown_url_keys() {
    let request =
        RequestDef::from_value(&json!({"url": {"host": "{{h}}", "la": {"x": 1}}})).unwrap();
    let done = request.resolve(&|_: &str| Some("h.com".into()), &mut vec![]);
    assert_eq!(done.url.text(), "h.com");
    assert_eq!(done.url.extra["la"], json!({"x": 1}));
}
