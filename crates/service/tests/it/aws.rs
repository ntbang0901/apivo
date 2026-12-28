//! AWS keys from local profiles, with a fake sign-in portal.

use std::fs;

use s1post_service::AppEvent;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, heard};

const CREDENTIALS: &str = "/federation/credentials?role_name=xem&account_id=123";

fn profiles(bench: &Bench, server: &Server) {
    fs::create_dir_all(bench.aws()).unwrap();
    let text = format!(
        "[default]\naws_access_key_id = AKDEFAULT\naws_secret_access_key = s\nregion = eu-west-1\n\
         [profile công ty]\nsso_start_url = https://d-1.awsapps.com/start\nsso_region = us-east-1\n\
         sso_account_id = 123\nsso_role_name = xem\nregion = ap-southeast-1\nendpoint_url = {}\n\
         [profile role]\nrole_arn = arn:aws:iam::1:role/x\n",
        server.url("")
    );
    fs::write(bench.aws().join("config"), text).unwrap();
}

fn portal(server: &Server, life: i64) {
    server.reply(
        "/client/register",
        Reply::json(&json!({ "clientId": "may-nay", "clientSecret": "bi-mat-may", "clientSecretExpiresAt": 4_000_000_000_i64 })),
    );
    server.reply(
        "/device_authorization",
        Reply::json(&json!({
            "deviceCode": "ma-an-cua-may", "userCode": "ABCD-EFGH", "verificationUri": "https://device.example.com/",
            "verificationUriComplete": "https://device.example.com/?user_code=ABCD-EFGH",
            "expiresIn": 600, "interval": 1,
        })),
    );
    server.reply("/token", session("phien-1", life));
    server.reply(
        CREDENTIALS,
        Reply::json(&json!({ "roleCredentials": {
            "accessKeyId": "ASIATAM", "secretAccessKey": "khoa-tam-bi-mat", "sessionToken": "token-tam-bi-mat",
            "expiration": 4_000_000_000_000_i64,
        } })),
    );
}

fn session(value: &str, life: i64) -> Reply {
    Reply::json(
        &json!({ "accessToken": value, "refreshToken": format!("lam-moi-{value}"), "expiresIn": life, "tokenType": "Bearer" }),
    )
}

fn draft(server: &Server, profile: &str) -> Value {
    let auth = json!({ "type": "awsv4", "profile": profile, "service": "execute-api" });
    json!({ "doc": { "name": "Kho", "method": "GET", "url": server.url("/kho"), "auth": auth } })
}

async fn status(bench: &Bench, request: &Value) -> Value {
    bench
        .call("token.status", json!({ "request": request }))
        .await
}

/// What the console draws before anyone reveals secrets.
fn shown(value: &Value) -> Value {
    match value {
        Value::Object(fields) => {
            if let Some(masked) = fields.get("masked").filter(|masked| !masked.is_null()) {
                return masked.clone();
            }
            let hides = |name: &str| match name {
                "value" => fields.get("secret") == Some(&json!(true)),
                "url" => fields.get("maskedUrl").is_some_and(Value::is_string),
                _ => false,
            };
            let fields = fields.iter().filter(|(name, _)| !hides(name));
            fields
                .map(|(name, value)| (name.clone(), shown(value)))
                .collect()
        }
        Value::Array(items) => items.iter().map(shown).collect(),
        value => value.clone(),
    }
}

fn signed(server: &Server) -> String {
    let requests = server.requests();
    let last = requests.iter().rfind(|request| request.target() == "/kho");
    last.unwrap().header("authorization").unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn logging_in_once_signs_every_request_of_the_profile() {
    let server = Server::start();
    portal(&server, 3600);
    let bench = Bench::new().await;
    profiles(&bench, &server);
    let mut events = bench.app.events();
    let draft = draft(&server, "công ty");

    let refused = bench.send(draft.clone()).await;
    assert_eq!(refused["error"]["kind"], "loginNeeded", "{refused}");
    let before = status(&bench, &draft).await;
    assert_eq!(
        before["profile"],
        json!({ "needsLogin": true, "region": "ap-southeast-1", "cliUntil": null })
    );

    let login = bench
        .call("login.begin", json!({ "login": "l1", "request": draft }))
        .await;
    assert_eq!(login["step"]["type"], "device");
    assert_eq!(login["step"]["code"], "ABCD-EFGH");
    let done = |event: &AppEvent| matches!(event, AppEvent::LoginChanged { .. });
    let AppEvent::LoginChanged { login } = heard(&mut events, done).await else {
        unreachable!()
    };
    let login = serde_json::to_value(login).unwrap();
    assert_eq!(login["state"], "done", "{login}");
    assert_eq!(
        login["token"]["from"],
        json!({ "type": "aws", "host": "d-1.awsapps.com" })
    );

    assert_eq!(bench.send(draft.clone()).await["state"], "answered");
    assert!(
        signed(&server).contains("Credential=ASIATAM/"),
        "{}",
        signed(&server)
    );
    assert!(signed(&server).contains("/ap-southeast-1/execute-api/"));
    bench.send(draft.clone()).await;
    assert_eq!(server.trail().matches("/federation").count(), 1);

    // Every step shows in the console, but not keys or sessions.
    let console = shown(&bench.call("console.list", json!({})).await).to_string();
    let history = bench.call("history.list", json!({})).await.to_string();
    assert!(console.contains("federation/credentials"));
    for secret in [
        "bi-mat-may",
        "ma-an-cua-may",
        "phien-1",
        "khoa-tam-bi-mat",
        "token-tam-bi-mat",
    ] {
        assert!(!console.contains(secret), "{secret}: {console}");
        assert!(!history.contains(secret), "{secret}");
        assert!(!bench.files().contains(secret), "{secret}");
    }

    server.reply("/token", session("phien-2", 3600));
    let id = login["token"]["id"].as_str().unwrap();
    let renewed = bench.call("token.refresh", json!({ "id": id })).await;
    assert_eq!(
        (&renewed["id"], &renewed["active"]),
        (&json!(id), &json!(true))
    );
    let ask = server.requests().pop().unwrap().text();
    assert!(
        ask.contains("lam-moi-phien-1") && ask.contains("bi-mat-may"),
        "{ask}"
    );

    bench.call("token.remove", json!({ "ids": [id] })).await;
    let again = bench.send(draft).await;
    assert_eq!(again["error"]["kind"], "loginNeeded");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_old_session_is_renewed_before_sending() {
    let server = Server::start();
    portal(&server, 5);
    let bench = Bench::new().await;
    profiles(&bench, &server);
    let mut events = bench.app.events();
    let draft = draft(&server, "công ty");
    bench
        .call("login.begin", json!({ "login": "l1", "request": draft }))
        .await;
    heard(&mut events, |event| {
        matches!(event, AppEvent::LoginChanged { .. })
    })
    .await;
    server.reply("/token", session("moi", 3600));
    assert_eq!(bench.send(draft).await["state"], "answered");
    let requests = server.requests();
    let keys = requests
        .iter()
        .find(|request| request.target() == CREDENTIALS)
        .unwrap();
    assert_eq!(keys.header("x-amz-sso_bearer_token"), Some("moi"));
}

#[tokio::test(flavor = "multi_thread")]
async fn profiles_are_listed_and_written_keys_need_no_login() {
    let server = Server::start();
    let bench = Bench::new().await;
    let error = bench.fails("login.profiles", json!({})).await;
    assert!(
        error
            .message
            .contains("there is no credentials or config file"),
        "{}",
        error.message
    );
    profiles(&bench, &server);
    let listed = bench.call("login.profiles", json!({})).await;
    let names: Vec<_> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["name"].as_str().unwrap(),
                one["needsLogin"].as_bool().unwrap(),
                one["problem"].is_string(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            ("công ty", true, false),
            ("default", false, false),
            ("role", false, true)
        ]
    );
    assert!(!listed.to_string().contains("AKDEFAULT"));

    let own = draft(&server, "default");
    assert_eq!(status(&bench, &own).await["profile"]["needsLogin"], false);
    assert_eq!(bench.send(own.clone()).await["state"], "answered");
    assert!(signed(&server).contains("Credential=AKDEFAULT/"));

    // Generated code is meant for others, so it must not hold this machine's keys.
    let code = json!({ "request": own, "target": "curl", "resolve": true, "secrets": true });
    let code = bench.call("snippet.create", code).await;
    assert!(!code.to_string().contains("AKDEFAULT"), "{code}");
    assert!(code.to_string().contains("loginFetched"), "{code}");

    let missing = draft(&server, "không có");
    let problem = status(&bench, &missing).await["problem"].to_string();
    assert!(
        problem.contains("available: công ty, default, role"),
        "{problem}"
    );
    let refused = bench.send(missing).await;
    assert_eq!(refused["error"]["kind"], "token");
    assert_eq!(refused["error"]["hint"], Value::Null);
}
