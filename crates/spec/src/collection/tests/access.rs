use serde_json::json;

use super::*;

fn with_security(schemes: Value, general: Value, own: &[Value]) -> Bundle {
    let mut paths = serde_json::Map::new();
    for (index, security) in own.iter().enumerate() {
        let mut operation = json!({ "summary": index.to_string() });
        if !security.is_null() {
            operation["security"] = security.clone();
        }
        paths.insert(format!("/{index}"), json!({ "get": operation }));
    }
    let mut document = json!({
        "openapi": "3.0.3", "servers": [{ "url": "https://a.vn/v1" }],
        "components": { "securitySchemes": schemes }, "paths": paths,
    });
    if !general.is_null() {
        document["security"] = general;
    }
    import_json(document, json!({}))
}

fn auth(auth: &Option<s1post_store::AuthDoc>) -> Value {
    serde_json::to_value(auth).unwrap()
}

fn secrets(bundle: &Bundle) -> Vec<&str> {
    let variables = collection(bundle).variables.iter();
    let secrets = variables.filter(|one| one.secret);
    secrets
        .inspect(|one| assert_eq!(one.value, None))
        .map(|one| one.name.as_str())
        .collect()
}

#[test]
fn each_kind_of_scheme_is_understood() {
    for (scheme, expected, names) in [
        (
            json!({ "type": "http", "scheme": "Basic" }),
            json!({ "type": "basic", "username": "{{username}}", "password": "{{password}}" }),
            vec!["password"],
        ),
        (
            json!({ "type": "http", "scheme": "digest" }),
            json!({ "type": "digest", "username": "{{username}}", "password": "{{password}}" }),
            vec!["password"],
        ),
        (
            json!({ "type": "http", "scheme": "DPoP" }),
            json!({ "type": "apikey", "key": "Authorization", "value": "DPoP {{token}}", "in": "header" }),
            vec!["token"],
        ),
        (
            json!({ "type": "apiKey", "in": "query", "name": "k" }),
            json!({ "type": "apikey", "key": "k", "value": "{{apiKey}}", "in": "query" }),
            vec!["apiKey"],
        ),
        (
            json!({ "type": "oauth2", "flows": {
                "implicit": { "authorizationUrl": "https://a.vn/a", "scopes": {} },
                "clientCredentials": { "tokenUrl": "/token", "scopes": { "đọc": "", "ghi": "" } },
            } }),
            json!({
                "type": "oauth2", "accessToken": "{{accessToken}}", "addTokenTo": "header",
                "headerPrefix": "Bearer", "grant_type": "client_credentials",
                "accessTokenUrl": "http://localhost/token", "clientId": "{{clientId}}",
                "clientSecret": "{{clientSecret}}", "scope": "đọc",
            }),
            vec!["accessToken", "clientSecret"],
        ),
    ] {
        let general = json!([{ "s": ["đọc"] }]);
        let bundle = with_security(json!({ "s": scheme }), general, &[Value::Null]);
        assert_eq!(auth(&collection(&bundle).auth), expected);
        assert_eq!(secrets(&bundle), names);
        assert_eq!(requests(&bundle)[0].auth, None);
    }
}

#[test]
fn an_operation_that_differs_keeps_its_own_way() {
    let bundle = with_security(
        json!({
            "chung": { "type": "http", "scheme": "bearer" },
            "riêng": { "type": "http", "scheme": "bearer" },
            "app": { "type": "apiKey", "in": "header", "name": "X-App" },
            "phiên": { "type": "apiKey", "in": "cookie", "name": "sid" },
        }),
        Value::Null,
        &[
            json!([{ "chung": [] }]),
            json!([]),
            json!([{ "riêng": [] }]),
            json!([{}, { "chung": [], "app": [] }]),
            json!([{ "chung": [] }, { "riêng": [] }]),
            json!([{ "phiên": [] }]),
            json!([{ "lạ": [] }]),
            Value::Null,
        ],
    );
    let bearer = |token: &str| json!({ "type": "bearer", "token": token });
    let none = json!({ "type": "none" });
    assert_eq!(auth(&collection(&bundle).auth), bearer("{{token}}"));
    let found: Vec<_> = requests(&bundle)
        .iter()
        .map(|one| auth(&one.auth))
        .collect();
    assert_eq!(
        found,
        [
            Value::Null,
            none.clone(),
            bearer("{{tokenRiêng}}"),
            Value::Null,
            Value::Null,
            none.clone(),
            none.clone(),
            none,
        ]
    );
    assert_eq!(rows(&requests(&bundle)[3].headers), ["X-App={{apiKey}}"]);
    assert_eq!(
        rows(&requests(&bundle)[5].headers),
        ["Cookie=sid={{apiKeyPhiên}}"]
    );
    assert_eq!(
        secrets(&bundle),
        ["token", "tokenRiêng", "apiKey", "apiKeyPhiên"]
    );
    assert_eq!(
        notes(&bundle),
        [
            "4: Có nhiều cách xác thực. Đang dùng chung, ngoài ra còn riêng",
            "6: Cách xác thực lạ không được khai trong đặc tả nên bị bỏ qua",
        ]
    );
}
