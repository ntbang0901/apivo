//! With "include secret values" off, code must not hold secrets in any form.

use std::fmt::Write;

use serde_json::{Value, json};

use crate::support::Bench;

const NAMES: [&str; 3] = ["mot", "hai", "ba"];

fn secrets(seed: &str) -> [String; 3] {
    [
        format!("kín&{seed}/+=\"'"),
        format!("khoa-{seed}-dai"),
        format!("{seed}-chuỗi thứ ba 🙂"),
    ]
}

/// Returns a collection declaring three secret variables.
async fn fill(bench: &Bench, seed: &str) -> String {
    let variables = NAMES.map(|name| json!({ "name": name, "secret": true }));
    let shop = json!({ "kind": "collection", "name": "Kho", "variables": variables });
    let shop = bench.add(None, shop).await;
    for (name, value) in NAMES.into_iter().zip(secrets(seed)) {
        let set = json!({ "scope": shop, "name": name, "value": value, "secret": true });
        bench.call("variables.set", set).await;
    }
    shop
}

/// Every auth type, with every secret parameter taken from `one`, `two` and `three`.
fn logins([one, two, three]: [&str; 3]) -> Vec<Value> {
    vec![
        json!({ "type": "none" }),
        json!({ "type": "basic", "username": "an", "password": one }),
        json!({ "type": "bearer", "token": one }),
        json!({ "type": "apikey", "key": "X-Rieng", "value": one, "in": "header" }),
        json!({ "type": "apikey", "key": "rieng", "value": one, "in": "query" }),
        json!({ "type": "oauth2", "accessToken": one, "headerPrefix": "Token" }),
        json!({ "type": "oauth2", "accessToken": one, "addTokenTo": "queryParams" }),
        json!({
            "type": "oauth2", "grant_type": "password_credentials", "username": "an", "password": one,
            "accessTokenUrl": "https://a.vn/token", "clientId": "an", "clientSecret": two,
            "tokenRequestParams": [{ "key": "khóa", "value": three }],
        }),
        json!({ "type": "loginRequest", "request": "mất rồi", "path": one, "headerName": "X-Vao" }),
        json!({ "type": "digest", "username": "an", "password": one }),
        json!({ "type": "ntlm", "username": "an", "password": one, "domain": "NHA" }),
        json!({ "type": "awsv4", "accessKey": one, "secretKey": two, "sessionToken": three }),
        json!({ "type": "awsv4", "accessKey": one, "secretKey": two, "addAuthDataToQuery": true }),
        json!({ "type": "hawk", "authId": "an", "authKey": one, "algorithm": "sha256" }),
        json!({
            "type": "oauth1", "consumerKey": "an", "consumerSecret": one,
            "token": two, "tokenSecret": three, "signatureMethod": "HMAC-SHA1",
        }),
        json!({
            "type": "oauth1", "consumerKey": "an", "consumerSecret": one,
            "signatureMethod": "PLAINTEXT", "addParamsToHeader": false,
        }),
        json!({ "type": "jwt", "algorithm": "HS256", "secret": one, "payload": "{\"a\":1}" }),
        json!({
            "type": "jwt", "algorithm": "HS256", "secret": one, "payload": "{\"a\":1}",
            "addTokenTo": "queryParam", "queryParamKey": "ma",
        }),
        json!({ "type": "asap", "alg": "RS256", "kid": "an", "iss": "an", "aud": "an", "privateKey": one }),
        json!({ "type": "edgegrid", "accessToken": one, "clientToken": two, "clientSecret": three }),
    ]
}

fn bodies(one: &str) -> Vec<Value> {
    vec![
        json!({ "type": "json", "text": format!("{{\"token\": \"{one}\", \"mật\": \"x{{{{hai}}}}\"}}") }),
        json!({ "type": "form", "form": [
            { "name": "password", "value": one }, { "name": "tên", "value": "{{hai}}" },
        ] }),
        json!({ "type": "multipart", "parts": [
            { "name": "password", "value": one }, { "name": "tên", "value": "{{hai}}" },
            { "name": "ảnh", "type": "file", "files": ["{{ba}}.png"] },
        ] }),
        json!({ "type": "graphql", "query": "{ a }", "variables": "{\"b\": \"{{mot}}\"}" }),
        json!({ "type": "file", "file": "{{ba}}.bin" }),
    ]
}

fn draft(auth: &Value, body: Option<&Value>) -> Value {
    json!({ "doc": {
        "name": "Nháp", "method": "POST",
        "url": "https://{{ba}}@h.example.com/{{hai}}?k={{mot}}#{{ba}}",
        "headers": [{ "name": "X-Rieng-Tu", "value": "a {{ba}}" }],
        "auth": auth, "body": body.unwrap_or(&json!({ "type": "none" })),
    } })
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in bytes.chunks_exact(3) {
        let number = u32::from(three[0]) << 16 | u32::from(three[1]) << 8 | u32::from(three[2]);
        for shift in [18, 12, 6, 0] {
            out.push(char::from(LETTERS[(number >> shift) as usize & 63]));
        }
    }
    out
}

/// The secret in common forms. Base64 has three, depending on how many characters precede it.
fn forms(secret: &str) -> Vec<String> {
    let hex = secret.bytes().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    });
    let percent = |keep: &str| {
        secret.bytes().fold(String::new(), |mut out, byte| {
            let c = char::from(byte);
            if c.is_ascii_alphanumeric() || keep.contains(c) {
                out.push(c);
            } else {
                let _ = write!(out, "%{byte:02X}");
            }
            out
        })
    };
    let mut forms = vec![
        secret.to_owned(),
        percent(""),
        percent("-._~"),
        percent("-_.!~*'()&/+="),
        percent("-._ ").replace(' ', "+"),
        hex.to_uppercase(),
        hex,
        Value::from(secret).to_string().trim_matches('"').to_owned(),
    ];
    forms.extend((0..3).map(|skip| base64(&secret.as_bytes()[skip..])));
    forms
}

fn expect_clean(code: &str, seed: &str, context: &str) {
    for form in secrets(seed).iter().flat_map(|secret| forms(secret)) {
        assert!(!code.contains(&form), "{context} leaks {form}:\n{code}");
    }
    // A leftover placeholder means broken code the user cannot understand.
    assert!(!code.contains("zqx"), "{context}:\n{code}");
}

async fn targets(bench: &Bench) -> Vec<String> {
    let list = bench.call("snippet.targets", json!({})).await;
    let list = list.as_array().unwrap().iter();
    list.map(|target| target["id"].as_str().unwrap().to_owned())
        .collect()
}

async fn create(
    (bench, shop): (&Bench, &str),
    target: &str,
    request: &Value,
    secrets: bool,
) -> String {
    let mut request = request.clone();
    request["parent"] = shop.into();
    let params = json!({
        "request": request, "target": target, "resolve": true, "secrets": secrets,
    });
    let view = bench.call("snippet.create", params).await;
    assert!(!view["code"].as_str().unwrap().is_empty(), "{view}");
    view.to_string()
}

/// If the secret changes and the code does not, the code holds nothing derived from it, signatures
/// included.
#[tokio::test(flavor = "multi_thread")]
async fn no_language_and_no_login_lets_a_secret_out() {
    let first = Bench::new().await;
    let second = Bench::new().await;
    let one = fill(&first, "9f3a71c2").await;
    let two = fill(&second, "5d08be46").await;
    let logins = logins(["{{mot}}", "{{hai}}", "{{ba}}"]);
    for target in targets(&first).await {
        for auth in &logins {
            let request = draft(auth, None);
            let code = create((&first, &one), &target, &request, false).await;
            expect_clean(&code, "9f3a71c2", &format!("{target} {auth}"));
            assert_eq!(
                code,
                create((&second, &two), &target, &request, false).await
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_body_lets_a_secret_out() {
    let first = Bench::new().await;
    let second = Bench::new().await;
    let one = fill(&first, "9f3a71c2").await;
    let two = fill(&second, "5d08be46").await;
    for target in targets(&first).await {
        for body in &bodies("{{mot}}") {
            let request = draft(&json!({ "type": "none" }), Some(body));
            let code = create((&first, &one), &target, &request, false).await;
            expect_clean(&code, "9f3a71c2", &format!("{target} {body}"));
            assert_eq!(
                code,
                create((&second, &two), &target, &request, false).await
            );
        }
    }
}

/// Secrets typed straight into auth or password fields, without variables.
#[tokio::test(flavor = "multi_thread")]
async fn a_secret_typed_without_a_variable_stays_in_the_app() {
    let bench = Bench::new().await;
    let typed = secrets("9f3a71c2");
    let typed = [typed[0].as_str(), typed[1].as_str(), typed[2].as_str()];
    let plain = json!({ "type": "none" });
    let form = json!({ "type": "form", "form": [{ "name": "password", "value": typed[0] }] });
    let mut requests: Vec<Value> = logins(typed).iter().map(|auth| draft(auth, None)).collect();
    requests.push(draft(&plain, Some(&form)));
    requests.push(json!({ "doc": {
        "name": "Nháp", "method": "GET", "url": "https://an:khoa-9f3a71c2-dai@h.example.com/",
        "headers": [{ "name": "X-Api-Key", "value": typed[1] }],
    } }));
    for target in targets(&bench).await {
        for request in &requests {
            let code = create((&bench, "khong-co"), &target, request, false).await;
            expect_clean(&code, "9f3a71c2", &format!("{target} {request}"));
        }
    }
}

/// The test above only means something if turning it on really includes the secrets.
#[tokio::test(flavor = "multi_thread")]
async fn the_same_requests_do_carry_the_secret_when_asked() {
    let bench = Bench::new().await;
    let shop = fill(&bench, "9f3a71c2").await;
    for auth in logins(["{{hai}}", "{{hai}}", "{{hai}}"]) {
        let request = draft(&auth, None);
        let code = create((&bench, &shop), "s1post", &request, true).await;
        assert!(code.contains("khoa-9f3a71c2-dai"), "{auth}: {code}");
    }
}
