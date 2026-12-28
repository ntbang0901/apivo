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
                "type": "oauth2", "addTokenTo": "header", "headerPrefix": "Bearer",
                "grant_type": "client_credentials", "accessTokenUrl": "https://a.vn/token",
                "clientId": "{{clientId}}", "clientSecret": "{{clientSecret}}", "scope": "đọc",
            }),
            vec!["clientSecret"],
        ),
        (
            json!({ "type": "oauth2", "flows": { "deviceAuthorization": {
                "deviceAuthorizationUrl": "/device", "tokenUrl": "/token", "scopes": {},
            } } }),
            json!({
                "type": "oauth2", "addTokenTo": "header", "headerPrefix": "Bearer",
                "grant_type": "device_code", "deviceAuthUrl": "https://a.vn/device",
                "accessTokenUrl": "https://a.vn/token", "clientId": "{{clientId}}",
                "clientSecret": "{{clientSecret}}", "scope": "đọc",
            }),
            vec!["clientSecret"],
        ),
        (
            json!({ "type": "oauth2", "flows": {} }),
            json!({
                "type": "oauth2", "addTokenTo": "header", "headerPrefix": "Bearer",
                "accessToken": "{{accessToken}}",
            }),
            vec!["accessToken"],
        ),
        (
            json!({ "type": "openIdConnect", "openIdConnectUrl": "https://id.vn/.well-known/openid-configuration" }),
            json!({
                "type": "oauth2", "addTokenTo": "header", "headerPrefix": "Bearer",
                "grant_type": "authorization_code_with_pkce",
                "authUrl": "https://id.vn/.well-known/openid-configuration",
                "clientId": "{{clientId}}", "clientSecret": "{{clientSecret}}",
                "scope": "openid đọc",
            }),
            vec!["clientSecret"],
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
fn a_key_that_is_also_a_parameter_is_sent_once() {
    let param = |place: &str, name: &str| json!({ "in": place, "name": name, "required": true });
    let bundle = import_json(
        json!({
            "openapi": "3.0.3", "servers": [{ "url": "https://a.vn" }],
            "components": { "securitySchemes": {
                "khóa": { "type": "apiKey", "in": "query", "name": "key" },
                "app": { "type": "apiKey", "in": "header", "name": "X-App" },
            } },
            "security": [{ "khóa": [], "app": [] }],
            "paths": { "/a": { "get": { "parameters": [
                param("query", "key"), param("query", "Key"), param("header", "x-app"), param("header", "key"),
            ] } } },
        }),
        json!({}),
    );
    let request = requests(&bundle)[0];
    assert_eq!(rows(&request.params), ["Key=string"]);
    assert_eq!(
        rows(&request.headers),
        ["key=string", "X-App={{apiKeyApp}}"]
    );
    assert_eq!(auth(&collection(&bundle).auth)["key"], "key");
}

#[test]
fn two_flows_of_one_token_are_not_two_keys() {
    let flow = |flow: &str| {
        json!({ "type": "oauth2", "flows": { flow: {
            "authorizationUrl": "https://a.vn/a", "tokenUrl": "https://a.vn/t", "scopes": {},
        } } })
    };
    let schemes = json!({ "a": flow("implicit"), "b": flow("authorizationCode") });
    let bundle = with_security(schemes, json!([{ "a": [], "b": [] }]), &[Value::Null]);
    assert_eq!(auth(&collection(&bundle).auth)["type"], "oauth2");
    assert!(notes(&bundle).is_empty());
}

#[test]
fn the_token_address_is_found_from_the_server_of_the_api() {
    for (server, url, expected) in [
        ("https://a.vn/v1", "/token", "https://a.vn/token"),
        ("https://a.vn/v1", "./token", "{{baseUrl}}/token"),
        ("https://a.vn/v1", "token", "{{baseUrl}}/token"),
        (
            "https://a.vn",
            "/.well-known/x",
            "{{baseUrl}}/.well-known/x",
        ),
        ("https://a.vn", "https://b.vn/t", "https://b.vn/t"),
        ("https://a.vn", "b.vn/t", "https://b.vn/t"),
    ] {
        let bundle = import_json(
            json!({
                "openapi": "3.0.3", "servers": [{ "url": server }],
                "components": { "securitySchemes": { "o": {
                    "type": "oauth2", "flows": { "clientCredentials": { "tokenUrl": url, "scopes": {} } },
                } } },
                "security": [{ "o": [] }], "paths": { "/a": { "get": {} } },
            }),
            json!({}),
        );
        assert_eq!(auth(&collection(&bundle).auth)["accessTokenUrl"], expected);
    }
}

#[test]
fn the_secret_says_where_to_get_it() {
    let scheme =
        json!({ "type": "http", "scheme": "bearer", "description": "Xin ở trang tài khoản" });
    let bundle = with_security(json!({ "s": scheme }), json!([{ "s": [] }]), &[Value::Null]);
    let token = collection(&bundle).variables.iter().find(|one| one.secret);
    assert_eq!(token.unwrap().description, "Xin ở trang tài khoản");
}

#[test]
fn an_app_registered_elsewhere_says_where() {
    let scheme = json!({ "type": "oauth2", "description": "Đăng ký app ở trang nhà phát triển", "flows": {
        "implicit": { "authorizationUrl": "https://a.vn/a", "scopes": {} },
    } });
    let bundle = with_security(json!({ "s": scheme }), json!([{ "s": [] }]), &[Value::Null]);
    let mut variables = collection(&bundle).variables.iter();
    let client = variables.find(|one| one.name == "clientId").unwrap();
    assert_eq!(client.description, "Đăng ký app ở trang nhà phát triển");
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
            json!([{ "chung": [] }, { "riêng": [] }, { "chung": ["đọc"] }]),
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
            "4: There are several auth methods. Using chung; also available: riêng",
            "6: Auth method lạ is not declared in the spec, so it was skipped",
        ]
    );
}
