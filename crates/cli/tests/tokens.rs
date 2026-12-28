//! The command line fetches tokens itself, or says how to pass one in.

mod support;

use serde_json::{Value, json};
use support::Place;

const SECRET: &str = "b1mat-cua-app-9";

fn place() -> Place {
    Place::with(json!({
        "/token": [
            { "body": { "access_token": "Token-thu-nhat-1", "expires_in": 5 } },
            { "body": { "access_token": "Token-thu-hai-2", "expires_in": 3600 } },
        ],
        "/vao": { "body": { "phien": "Phien-dang-nhap-3" } },
    }))
}

fn item(name: &str, path: &str, auth: Value) -> Value {
    json!({ "id": name, "name": name, "request": { "url": format!("{{{{base}}}}{path}"), "auth": auth } })
}

fn auth(kind: &str, params: Value) -> Value {
    json!({ "type": kind, kind: params })
}

fn sent(place: &Place, path: &str) -> Vec<String> {
    let requests = place
        .server
        .requests()
        .into_iter()
        .filter(|it| it.target() == path);
    requests
        .map(|it| it.header("authorization").unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_run_fetches_tokens_and_renews_them_before_they_expire() {
    let place = place();
    let password = auth(
        "oauth2",
        json!({
            "grant_type": "password_credentials", "accessTokenUrl": "{{base}}/token", "username": "an",
            "password": SECRET, "clientId": "app",
        }),
    );
    place.collection(json!([
        item("A", "/a", password.clone()),
        item("B", "/a", password)
    ]));
    let ran = place.s1post(&["run", "c.json", "--verbose"]).exits(0);
    assert_eq!(
        sent(&place, "/a"),
        ["Bearer Token-thu-nhat-1", "Bearer Token-thu-hai-2"]
    );
    assert!(ran.out.contains("token request "), "{}", ran.out);
    for hidden in [SECRET, "Token-thu-nhat-1", "Token-thu-hai-2"] {
        assert!(
            !ran.out.contains(hidden) && !ran.err.contains(hidden),
            "{hidden}: {}",
            ran.out
        );
    }
}

#[test]
fn a_run_logs_in_with_a_saved_request() {
    let place = place();
    let login = auth(
        "loginRequest",
        json!({ "request": "Vào", "path": "$.phien" }),
    );
    place.collection(json!([
        item("Vào", "/vao", Value::Null),
        item("A", "/a", login)
    ]));
    let ran = place.s1post(&["run", "c.json", "--folder", "A"]).exits(0);
    assert_eq!(sent(&place, "/a"), ["Bearer Phien-dang-nhap-3"]);
    assert!(!ran.out.contains("Phien-dang-nhap-3"), "{}", ran.out);
}

#[test]
fn a_login_in_the_browser_is_explained() {
    let place = place();
    let params = json!({
        "grant_type": "authorization_code", "authUrl": "https://a.vn", "accessTokenUrl": "{{base}}/token", "clientId": "a",
    });
    place.collection(json!([item("A", "/a", auth("oauth2", params))]));
    let ran = place.s1post(&["run", "c.json"]);
    assert_ne!(ran.code, 0);
    let said = ran.out + &ran.err;
    assert!(
        said.contains("sign-in required") && said.contains("token variable with --env-var"),
        "{said}"
    );
}

#[test]
fn one_request_can_fetch_its_own_token() {
    let place = place();
    let token_url = format!("accessTokenUrl={}", place.server.url("/token"));
    let secret = format!("clientSecret={SECRET}");
    let url = place.server.url("/a");
    let params = [
        "grant_type=client_credentials",
        &token_url,
        "clientId=app",
        &secret,
    ];
    let mut args = vec!["send", &url, "--auth", "oauth2", "-v"];
    params
        .iter()
        .for_each(|param| args.extend(["--auth-param", param]));
    let ran = place.s1post(&args).exits(0);
    assert_eq!(sent(&place, "/a"), ["Bearer Token-thu-nhat-1"]);
    assert!(!ran.err.contains(SECRET), "{}", ran.err);
}
