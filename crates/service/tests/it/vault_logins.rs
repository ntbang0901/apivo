//! Vault secrets used to sign in: only to the token provider, and not left with the stored token.

use std::sync::Arc;

use s1post_local::{DATABASE, Db, FileKey, KeySource};
use s1post_service::AppEvent;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, heard};

const VALUE: &str = "khoa-app+rat/kin 7c1d";
const PASSWORD: &str = "mật khẩu dài";

async fn bench(domains: Value) -> Bench {
    let bench = Bench::new().await;
    let item = json!({ "name": "khóa app", "value": VALUE, "domains": domains });
    bench.call("vault.add", item).await;
    bench
}

fn draft(server: &Server, extra: &Value) -> Value {
    let mut auth = json!({
        "type": "oauth2", "grant_type": "client_credentials", "client_authentication": "body",
        "accessTokenUrl": server.url("/token"), "clientId": "app", "clientSecret": "{{vault:khóa app}}",
    });
    let fields = auth.as_object_mut().unwrap();
    fields.extend(extra.as_object().unwrap().clone());
    json!({ "doc": { "name": "Đơn", "method": "GET", "url": server.url("/don"), "auth": auth } })
}

fn token(value: &str) -> Reply {
    Reply::json(&json!({ "access_token": value, "token_type": "Bearer", "expires_in": 3600 }))
}

/// The encrypted part of the only token, after opening.
fn sealed(bench: &Bench) -> String {
    let dir = bench.data_dir();
    let source = Arc::new(FileKey(dir.join("key")));
    let key = source.key().unwrap();
    let db = Db::open_beside(&dir.join(DATABASE), source).unwrap();
    let rows = db.tokens(&bench.workspace).unwrap();
    assert_eq!(rows.len(), 1);
    let value = db.token_value(&key, &bench.workspace, &rows[0].id);
    value.unwrap().unwrap()
}

async fn lock(bench: &Bench) {
    let password = json!({ "password": PASSWORD });
    bench.call("vault.setPassword", password).await;
    bench.call("vault.lock", json!({})).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_token_keeps_the_name_and_refreshing_opens_the_vault() {
    let server = Server::start();
    server.reply("/token", token("m1"));
    server.reply("/token", token("m2"));
    let bench = bench(json!([])).await;
    let report = bench.send(draft(&server, &json!({}))).await;
    assert_eq!(report["state"], "answered");
    let kept = sealed(&bench);
    assert!(kept.contains("{{vault:khóa app}}"), "{kept}");
    assert!(!kept.contains(VALUE), "{kept}");

    lock(&bench).await;
    let id = bench.call("token.list", json!({})).await[0]["id"].clone();
    let mut events = bench.app.events();
    let unlock = async {
        let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
        heard(&mut events, asked).await;
        let words = json!({ "words": PASSWORD, "recovery": false });
        bench.call("vault.unlock", words).await;
    };
    let refresh = bench.call("token.refresh", json!({ "id": id }));
    tokio::join!(refresh, unlock);
    let values = bench.call("token.reveal", json!({ "id": id })).await;
    assert_eq!(values["access"], "m2");
    let asked = server.requests().pop().unwrap().text();
    assert!(
        asked.contains("client_secret=khoa-app%2Brat%2Fkin+7c1d"),
        "{asked}"
    );
    assert!(!sealed(&bench).contains(VALUE));
    let console = bench.call("console.list", json!({})).await.to_string();
    assert!(!console.contains("khoa-app"), "{console}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_server_that_is_not_listed_gets_nothing_until_allowed() {
    let server = Server::start();
    server.reply("/token", token("m1"));
    let bench = bench(json!(["api.vi-du.vn"])).await;
    let draft = draft(&server, &json!({}));
    let report = bench.send(draft.clone()).await;
    assert_eq!(report["state"], "notSent");
    assert_eq!(report["error"]["kind"], "vaultHost");
    let barred = json!({ "name": "khóa app", "host": server.host(), "redirected": false });
    assert_eq!(report["error"]["barred"], barred);
    let login = json!({ "login": "l1", "request": draft });
    let error = bench.fails("login.begin", login.clone()).await;
    assert!(
        error.message.contains("may not be sent to"),
        "{}",
        error.message
    );
    assert_eq!(server.trail(), "");

    let allow = json!({ "name": "khóa app", "host": server.host() });
    bench.call("vault.allow", allow).await;
    assert_eq!(bench.call("login.begin", login).await["state"], "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn looking_at_the_status_never_asks_for_the_password() {
    let server = Server::start();
    let bench = bench(json!([])).await;
    lock(&bench).await;
    let mut events = bench.app.events();
    let params = json!({ "request": draft(&server, &json!({})) });
    let status = bench.call("token.status", params).await;
    assert_eq!(status["problem"], Value::Null);
    assert_eq!(status["missing"], json!([]));
    let gone = json!({ "request": draft(&server, &json!({ "clientSecret": "{{vault:lạ}}" })) });
    let status = bench.call("token.status", gone).await;
    assert_eq!(status["missing"], json!(["vault:lạ"]));
    bench.call("vault.lock", json!({})).await;
    let first = |event: &AppEvent| matches!(event, AppEvent::Asked { .. } | AppEvent::VaultChanged);
    let first = heard(&mut events, first).await;
    assert!(matches!(first, AppEvent::VaultChanged), "{first:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_login_page_is_checked_before_it_is_shown() {
    let server = Server::start();
    let bench = bench(json!([])).await;
    let item =
        json!({ "name": "tên app", "value": "app-rieng", "domains": ["dang-nhap.vi-du.vn"] });
    bench.call("vault.add", item).await;
    let auth = json!({
        "grant_type": "authorization_code_with_pkce", "clientId": "{{vault:tên app}}",
        "authUrl": server.url("/login"),
    });
    let login = json!({ "login": "l1", "request": draft(&server, &auth) });
    let error = bench.fails("login.begin", login).await;
    assert_eq!(
        error.message,
        format!(
            "could not get a token: \"tên app\" from the vault may not be sent to {}, so the sign-in page was not opened",
            server.host()
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_from_a_changed_secret_says_why_it_cannot_be_refreshed_alone() {
    let server = Server::start();
    server.reply("/token", token("m1"));
    let bench = bench(json!([])).await;
    let changed = json!({ "clientSecret": "{{vault:khóa app | base64}}" });
    let report = bench.send(draft(&server, &changed)).await;
    assert_eq!(report["state"], "answered");
    assert!(!sealed(&bench).contains("a2hvYS1hcHAr"));
    let listed = &bench.call("token.list", json!({})).await[0];
    assert_eq!(listed["canRefresh"], false);
    let refresh = json!({ "id": listed["id"] });
    let error = bench.fails("token.refresh", refresh).await;
    assert!(
        error
            .message
            .contains("a vault secret went through a function"),
        "{}",
        error.message
    );
}
