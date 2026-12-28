use std::time::Instant;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use s1post_runner::Redactor;
use serde_json::{Value, json};

use super::*;
use crate::rules::{RULES, Set};

fn scanner() -> Scanner {
    let names = Redactor::new();
    Scanner::new(move |name| names.field(name, "?") != "?")
}

/// A random-looking string that is the same every time. Fake keys are only assembled at run time, because the
/// scanner on this machine blocks keys written literally in source code.
fn fill(set: &str, length: usize) -> String {
    let letters: Vec<char> = set.chars().collect();
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            letters[(state % letters.len() as u64) as usize]
        })
        .collect()
}

const ALNUM: &str = "abcdefghijkmnpqrstuvwyzABCDEFGHJKLMNPQRSTUVWYZ23456789";
const HEX: &str = "0123456789abcdef";
const UPPER: &str = "ABCDEFGHJKLMNPQRSTUVWYZ234567";

fn letters(set: Set) -> &'static str {
    match set {
        Set::Hex => HEX,
        Set::Upper => UPPER,
        _ => ALNUM,
    }
}

/// A well-formed key for this rule.
fn sample(rule: &rules::Rule, prefix: &str) -> String {
    let body = match rule.id {
        "sendgrid" => format!("{}.{}", fill(ALNUM, 22), fill(ALNUM, 43)),
        "airtable" => format!("{}.{}", fill(ALNUM, 14), fill(HEX, 64)),
        "braintree" => fill(ALNUM, 16),
        "google-chat-webhook" => format!(
            "AAAA/messages?key={}&token={}",
            fill(ALNUM, 39),
            fill(ALNUM, 43)
        ),
        _ => fill(letters(rule.set), rule.min),
    };
    format!("{prefix}{body}")
}

fn rules_in(text: &str, context: Context<'_>) -> Vec<&'static str> {
    scanner()
        .scan(text, context)
        .into_iter()
        .map(|one| one.rule)
        .collect()
}

#[test]
fn every_kind_of_key_is_found_inside_ordinary_text() {
    for rule in RULES {
        for prefix in rule.prefixes {
            let key = sample(rule, prefix);
            let text = format!("Khóa của tôi 🔑 là {key} nhé.");
            let found = scanner().scan(&text, Context::Text);
            let [one] = &found[..] else {
                panic!("{} {prefix}: {found:?}", rule.id);
            };
            assert_eq!(one.rule, rule.id, "{prefix}");
            let start = if rule.keeps_prefix {
                key.as_str()
            } else {
                &key[prefix.len()..]
            };
            assert_eq!(&text[one.range.clone()], start, "{}", rule.id);
            assert!(!one.masked.contains(&key[prefix.len()..]), "{}", rule.id);
        }
    }
}

#[test]
fn a_key_of_the_wrong_length_or_an_example_is_not_reported() {
    for rule in RULES {
        for prefix in rule.prefixes {
            for body in [
                fill(letters(rule.set), rule.min.min(8).saturating_sub(1)),
                "x".repeat(rule.min),
            ] {
                let text = format!("{prefix}{body}");
                let found = rules_in(&text, Context::Text);
                assert!(!found.contains(&rule.id), "{}: {text}", rule.id);
            }
        }
    }
    let example = format!("AKIA{}", "IOSFODNN7EXAMPLE");
    assert!(rules_in(&example, Context::Field("Authorization")).is_empty());
}

#[test]
fn keys_known_by_their_whole_shape_are_found() {
    let telegram = format!("123456789:AA{}", fill(ALNUM, 33));
    let discord = format!(
        "M{}.{}.{}",
        fill(ALNUM, 23),
        fill(ALNUM, 6),
        fill(ALNUM, 30)
    );
    let azure = format!("{}8Q~{}", fill(ALNUM, 3), fill(ALNUM, 34));
    let devops = format!("{}AZDO{}", fill(ALNUM, 76), fill(ALNUM, 4));
    let terraform = format!("{}.atlasv1.{}", fill(ALNUM, 14), fill(ALNUM, 64));
    let mailchimp = format!("{}-us12", fill(HEX, 32));
    let firebase = format!("AAAA{}:APA91b{}", fill(ALNUM, 7), fill(ALNUM, 130));
    for (rule, key) in [
        ("telegram-bot", &telegram),
        ("discord-bot", &discord),
        ("azure-ad-secret", &azure),
        ("azure-devops", &devops),
        ("terraform", &terraform),
        ("mailchimp", &mailchimp),
        ("firebase-server", &firebase),
    ] {
        assert_eq!(
            rules_in(&format!("x {key}."), Context::Text),
            [rule],
            "{rule}"
        );
        assert!(manage_page(rule).is_some(), "{rule}");
    }
    let url = format!("https://api.telegram.org/bot{telegram}/sendMessage");
    assert_eq!(rules_in(&url, Context::Url), ["telegram-bot"]);
}

fn web_token() -> String {
    let part = |value: Value| URL_SAFE_NO_PAD.encode(value.to_string());
    format!(
        "{}.{}.{}",
        part(json!({"alg": "HS256", "typ": "JWT"})),
        part(json!({"sub": "1234567890", "name": "An"})),
        fill(ALNUM, 43)
    )
}

#[test]
fn web_tokens_and_private_keys_are_recognised_by_their_shape() {
    let token = web_token();
    let found = scanner().scan(&format!("Bearer {token}"), Context::Field("Authorization"));
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].rule, &found[0].range),
        ("jwt", &(7..7 + token.len()))
    );

    let key = format!(
        "-----BEGIN {kind}-----\n{}\n{}\n-----END {kind}-----",
        fill(ALNUM, 64),
        fill(ALNUM, 64),
        kind = "RSA PRIVATE KEY",
    );
    let text = format!("trước\n{key}\nsau");
    let found = scanner().scan(&text, Context::Text);
    assert_eq!(found.len(), 1);
    assert_eq!(&text[found[0].range.clone()], key);
    let example = format!(
        "-----BEGIN {kind}-----\n...\n-----END {kind}-----",
        kind = "PRIVATE KEY"
    );
    assert!(rules_in(&example, Context::Text).is_empty());
    let public = key.replace("PRIVATE", "PUBLIC");
    assert!(rules_in(&public, Context::Text).is_empty());
}

#[test]
fn passwords_in_addresses_are_found() {
    let password = "Mk-bi-mat-9";
    for (scheme, rule) in [
        ("postgres", "connection"),
        ("jdbc:mysql", "connection"),
        ("mongodb+srv", "connection"),
        ("redis", "connection"),
        ("https", "url-password"),
    ] {
        let text = format!("{scheme}://an:{password}@db.cong-ty.vn:5432/x?sslmode=require");
        let found = scanner().scan(&text, Context::Url);
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        assert_eq!(found[0].rule, rule);
        assert_eq!(&text[found[0].range.clone()], password);
    }
    for text in [
        "postgres://postgres:postgres@localhost:5432/dev",
        "https://an:{{password}}@a.vn/x",
        "https://an:password@a.vn/x",
        "https://an@a.vn/x",
        "https://a.vn/x?q=a:b@c",
    ] {
        assert!(rules_in(text, Context::Url).is_empty(), "{text}");
    }
}

#[test]
fn a_sensitive_field_with_a_literal_value_is_reported() {
    for (name, value, secret) in [
        ("Authorization", "Bearer abc-123-def", "abc-123-def"),
        (
            "authorization",
            "Basic YW46bWF0a2hhdQ==",
            "YW46bWF0a2hhdQ==",
        ),
        ("X-Api-Key", " k3y-that-is-real ", "k3y-that-is-real"),
        ("password", "Mật khẩu 1", "Mật khẩu 1"),
        ("client_secret", "s3cr3t", "s3cr3t"),
        ("pin", "4821", "4821"),
    ] {
        let found = scanner().scan(value, Context::Field(name));
        assert_eq!(found.len(), 1, "{name}: {value}: {found:?}");
        assert_eq!(found[0].rule, "field");
        assert_eq!(&value[found[0].range.clone()], secret);
    }
    for (name, value) in [
        ("Authorization", "Bearer {{token}}"),
        ("Authorization", "Bearer"),
        ("password", ""),
        ("password", "changeme"),
        ("password", "<mật khẩu>"),
        ("token", "550e8400-e29b-41d4-a716-446655440000"),
        ("max_tokens", "4096"),
        ("privateKey", "./certs/client.key"),
        ("password", "Mật khẩu của bạn"),
        ("Accept", "application/json"),
        ("X-Request-Id", "d41d8cd98f00b204e9800998ecf8427e"),
        ("User-Agent", "PostmanRuntime/7.39.0"),
    ] {
        assert!(
            rules_in(value, Context::Field(name)).is_empty(),
            "{name}: {value}"
        );
    }
}

#[test]
fn cookies_and_random_strings_are_reported() {
    let cookie = format!("theme=dark; session={}; Path=/", fill(ALNUM, 24));
    let found = scanner().scan(&cookie, Context::Field("Cookie"));
    assert_eq!(found.len(), 1);
    assert!(cookie[found[0].range.clone()].len() == 24);

    let random = fill(ALNUM, 32);
    let found = scanner().scan(&random, Context::Field("X-Hub"));
    assert_eq!(
        (found[0].rule, found[0].confidence),
        ("random", Confidence::Low)
    );
    // In a body a random string is usually the id of some data.
    assert!(rules_in(&random, Context::Text).is_empty());
}

#[test]
fn pairs_inside_free_text_are_read() {
    for text in [
        "{\n  \"user\": \"an\",\n  \"password\": \"Mk-9-that\"\n}",
        "grant_type=password&password=Mk-9-that&scope=a",
        "Server=db;User=sa;Password=Mk-9-that;",
        "<login><password>Mk-9-that</password></login>",
        "host: a\npassword: Mk-9-that\n",
        "curl -H 'X-Api-Key: Mk-9-that' https://a.vn",
    ] {
        let found = scanner().scan(text, Context::Text);
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        assert_eq!(&text[found[0].range.clone()], "Mk-9-that", "{text}");
    }
    for text in [
        "{\"password\": \"{{matKhau}}\", \"token_type\": \"Bearer\"}",
        "if (password == stored) return;",
        "Nhập password: là mật khẩu bạn đặt lúc đăng ký",
        "<password></password>",
    ] {
        assert!(rules_in(text, Context::Text).is_empty(), "{text}");
    }
}

#[test]
fn source_code_is_only_read_where_a_value_is_written_out() {
    let code = "const token = layToken();\npm.environment.set(\"token\", response.token);\n\
                const password = \"Mk-9-that\";\nheaders.set('X-Api-Key', 'k3y-that-is-real');";
    let found = scanner().scan(code, Context::Code);
    let values: Vec<_> = found.iter().map(|one| &code[one.range.clone()]).collect();
    assert_eq!(values, ["Mk-9-that", "k3y-that-is-real"]);
}

#[test]
fn a_value_kept_as_a_secret_is_certainly_leaked_wherever_it_appears() {
    let scanner = scanner().known([
        "Mk-đã-cất-9".to_owned(),
        "true".to_owned(),
        "ngắn".to_owned(),
    ]);
    let found = scanner.scan("a Mk-đã-cất-9 true ngắn", Context::Text);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].rule, found[0].confidence),
        ("known", Confidence::Certain)
    );
    let found = scanner.scan("Mk-đã-cất-9", Context::Field("password"));
    assert_eq!(
        (found[0].rule, found[0].confidence),
        ("known", Confidence::Certain)
    );
}

#[test]
fn a_pattern_of_the_user_reports_its_group() {
    let pattern = CustomPattern {
        id: "1".into(),
        name: "Khóa ACME".into(),
        regex: "acme:([0-9]{6,})".into(),
        enabled: true,
    };
    let found = scanner()
        .custom(std::slice::from_ref(&pattern))
        .scan("x acme:1234567 y", Context::Text);
    assert_eq!(
        (found[0].rule, found[0].label.as_str()),
        ("custom", "Khóa ACME")
    );
    assert_eq!(found[0].range, 7..14);
    let off = CustomPattern {
        enabled: false,
        ..pattern
    };
    assert!(
        scanner()
            .custom(&[off])
            .scan("acme:1234567", Context::Text)
            .is_empty()
    );
}

#[test]
fn five_thousand_requests_are_scanned_in_under_a_second() {
    let body = "{\"name\": \"Sách 📚\", \"items\": [1, 2, 3], \"note\": \"không có gì\"}".repeat(4);
    let requests: Vec<Value> = (0..5000)
        .map(|number| {
            json!({
                "kind": "request",
                "name": format!("Request {number}"),
                "url": "{{baseUrl}}/books/:id",
                "params": [{"name": "page", "value": "1"}],
                "headers": [
                    {"name": "Authorization", "value": "Bearer {{token}}"},
                    {"name": "Accept", "value": "application/json"},
                    {"name": "User-Agent", "value": "s1post"},
                ],
                "body": {"kind": "json", "text": body},
                "scripts": {"afterResponse": "pm.test('ok', () => pm.response.to.have.status(200));"},
            })
        })
        .collect();
    let scanner = scanner().known(["một-bí-mật-đã-cất".to_owned()]);
    let started = Instant::now();
    let mut found = 0;
    for request in &requests {
        walk(request, &mut |piece| {
            found += scanner.scan(piece.text, piece.context).len();
        });
    }
    let spent = started.elapsed();
    assert_eq!(found, 0);
    assert!(spent.as_secs_f64() < 1.0, "{spent:?}");
}

#[test]
fn odd_text_never_breaks_the_scan() {
    for text in [
        ".".repeat(40),
        ":".repeat(50),
        format!("bot{}", ".".repeat(40)),
        format!("Mục lục{} 3", ".".repeat(60)),
        format!("{}🔑", "é".repeat(60)),
        "-----BEGIN PRIVATE KEY".into(),
        "\"password\": \"".into(),
        "password=".into(),
    ] {
        assert!(rules_in(&text, Context::Text).is_empty(), "{text}");
    }
}

#[test]
fn a_long_body_full_of_pairs_takes_time_in_step_with_its_length() {
    let pairs = "\"password\": \"Mk-9-that\", ".repeat(40_000);
    let chained = "password=".repeat(100_000);
    let scanner = scanner().known(["Mk-9-that".to_owned()]);
    let started = Instant::now();
    assert_eq!(scanner.scan(&pairs, Context::Text).len(), 40_000);
    assert_eq!(scanner.scan(&chained, Context::Text).len(), 1);
    let spent = started.elapsed();
    assert!(spent.as_secs_f64() < 2.0, "{spent:?}");
}

#[test]
fn everyday_headers_and_cookies_stay_quiet() {
    let random = fill(ALNUM, 40);
    for (name, value) in [
        (
            "Cookie",
            "theme=dark-mode; locale=vi-VN-x; _ga=GA1.2.123456789.1700000000",
        ),
        ("X-CSRF-Token", "Fetch"),
        ("If-None-Match", &random),
        ("X-Amz-Cf-Id", &random),
        ("x-amz-id-2", &random),
        ("Digest", &random),
        ("token", ":token"),
        ("token", "{token}"),
    ] {
        assert!(
            rules_in(value, Context::Field(name)).is_empty(),
            "{name}: {value}"
        );
    }
}

#[test]
fn an_api_key_is_reported_whatever_its_name() {
    let mut seen = vec![];
    let auth = json!({"auth": {"type": "apikey", "key": "appid", "value": "k3y-that-is-real"}});
    walk(&auth, &mut |piece| {
        for found in scanner().scan(piece.text, piece.context) {
            seen.push((
                piece.pointer.to_owned(),
                found.rule,
                piece.context.name().to_owned(),
            ));
        }
    });
    assert_eq!(
        seen,
        [("/auth/value".to_owned(), "field", "appid".to_owned())]
    );
}

#[test]
fn named_fields_tell_what_the_text_of_a_file_does_not() {
    let field = |name, value| NamedField {
        owner: "Kênh web",
        name,
        value,
    };
    let quoted = "Ong\"Vàng_91x";
    let text = "- name: X-Api-Key\n  value: Ong-Vang_91x\n- name: X-Auth-Token\n  value: \"Ong\\\"Vàng_91x\"\n# postgres://kho:Mua-Dong-88@db.cong-ty.vn/kho\n";
    assert!(
        scanner()
            .scan(text, Context::Text)
            .iter()
            .all(|one| one.rule == rule::CONNECTION)
    );

    let fields = [
        field("X-Api-Key", "Ong-Vang_91x"),
        field("X-Auth-Token", quoted),
    ];
    let scanner = scanner();
    let found = scanner.scan_with_fields(text, fields);
    let seen: Vec<_> = found
        .iter()
        .map(|one| (one.field.map(|field| field.name), one.value.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            (Some("X-Api-Key"), "Ong-Vang_91x"),
            // The file writes it with escapes, so the exact span cannot be pointed at, but it must still be reported.
            (Some("X-Auth-Token"), quoted),
            (None, "Mua-Dong-88"),
        ]
    );
    assert_eq!(&text[found[0].finding.range.clone()], "Ong-Vang_91x");
}
