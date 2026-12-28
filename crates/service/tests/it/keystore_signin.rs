//! Signing in to external secret stores: waiting request, browser, device code and retyped keys.

use std::time::Duration;

use s1post_service::AppEvent;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::{
    keystore::{VALUE, draft, link, vault_server},
    support::{Bench, heard, leaks::assert_not_on_disk, request},
};

#[tokio::test(flavor = "multi_thread")]
async fn sending_asks_to_sign_in_and_goes_on_by_itself() {
    let store_server = vault_server(&[VALUE]);
    store_server.reply(
        "/v1/auth/userpass/login/an",
        Reply::json(&json!({ "auth": { "client_token": "phien-9", "lease_duration": 3600 } })),
    );
    let server = Server::start();
    let bench = Bench::new().await;
    let auth = json!({ "method": "password", "engine": "userpass", "username": "an" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap().to_owned();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;

    let mut events = bench.app.events();
    let sending = tokio::spawn({
        let app = bench.app.clone();
        let workspace = bench.workspace.clone();
        let params = json!({ "send": "gui", "request": draft(server.url("/a")) });
        async move { app.call(Some(&workspace), "request.send", params).await }
    });
    let asked = heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await;
    let asked = serde_json::to_value(asked).unwrap();
    assert_eq!(asked["ask"]["about"]["type"], "signIn", "{asked}");
    assert_eq!(asked["ask"]["about"]["step"], "password");
    assert_eq!(asked["ask"]["about"]["storeName"], "Vault công ty");

    let step = bench.call("keystore.signIn", json!({ "id": store })).await;
    assert_eq!(step["step"], "password");
    let answer = json!({ "id": store, "value": "mat-khau-nguoi-go" });
    bench.call("keystore.answer", answer).await;
    let report = sending.await.unwrap().unwrap();
    assert_eq!(report["state"], "answered", "{report}");
    assert_eq!(server.requests()[0].header("x-khoa"), Some(VALUE));
    assert_not_on_disk(bench.dir(), "mat-khau-nguoi-go");
    assert_not_on_disk(bench.dir(), "phien-9");

    // The session survives reopening the app.
    let bench = bench.restart().await;
    bench.send(draft(server.url("/b"))).await;
    assert_eq!(server.requests()[1].header("x-khoa"), Some(VALUE));
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed["stores"][0]["state"]["type"], "ready", "{listed}");
    assert_eq!(listed["stores"][0]["signedIn"], true);
    bench.call("keystore.signOut", json!({ "id": store })).await;
    let report = bench.send(draft(server.url("/c"))).await;
    assert_eq!(report["error"]["kind"], "keystoreSignIn", "{report}");
}

/// Plays the browser redirected to the callback address.
fn visit(address: &str) -> String {
    use std::io::{Read, Write};

    let (host, target) = address
        .strip_prefix("http://")
        .and_then(|rest| rest.split_once('/'))
        .unwrap();
    let mut stream = std::net::TcpStream::connect(host).unwrap();
    write!(stream, "GET /{target} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    let mut page = String::new();
    stream.read_to_string(&mut page).unwrap();
    page
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_on_the_browser_lets_the_waiting_request_go() {
    let store_server = vault_server(&[VALUE]);
    store_server.reply(
        "/v1/auth/oidc/oidc/auth_url",
        Reply::json(&json!({ "data": {
            "auth_url": "https://idp.example.com/dang-nhap?state=st-7&nonce=no-7",
        } })),
    );
    store_server.reply(
        "/v1/auth/oidc/oidc/callback",
        Reply::json(&json!({ "auth": { "client_token": "phien-oidc", "lease_duration": 3600 } })),
    );
    let server = Server::start();
    let bench = Bench::new().await;
    // Without a port the app picks one, so parallel test suites do not fight over 8250.
    let auth = json!({ "method": "oidc", "redirect": "http://127.0.0.1/oidc/callback" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap().to_owned();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;

    let mut events = bench.app.events();
    let sending = tokio::spawn({
        let app = bench.app.clone();
        let workspace = bench.workspace.clone();
        let params = json!({ "send": "gui", "request": draft(server.url("/a")) });
        async move { app.call(Some(&workspace), "request.send", params).await }
    });
    let asked = heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await;
    let asked = serde_json::to_value(asked).unwrap();
    assert_eq!(asked["ask"]["about"]["step"], "browser", "{asked}");

    let step = bench.call("keystore.signIn", json!({ "id": store })).await;
    assert_eq!(
        step["url"],
        "https://idp.example.com/dang-nhap?state=st-7&nonce=no-7"
    );
    let begun = store_server.requests();
    let begun = begun
        .iter()
        .find(|one| one.target() == "/v1/auth/oidc/oidc/auth_url")
        .unwrap();
    let begun: Value = serde_json::from_slice(&begun.body).unwrap();
    let callback = begun["redirect_uri"].as_str().unwrap().to_owned();
    let page =
        tokio::task::spawn_blocking(move || visit(&format!("{callback}?state=st-7&code=c1")))
            .await
            .unwrap();
    assert!(page.contains("200 OK"), "{page}");
    let report = sending.await.unwrap().unwrap();
    assert_eq!(report["state"], "answered", "{report}");
    assert_eq!(server.requests()[0].header("x-khoa"), Some(VALUE));
    assert_not_on_disk(bench.dir(), "phien-oidc");
}

#[tokio::test(flavor = "multi_thread")]
async fn refusing_to_sign_in_is_remembered_for_the_whole_run() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    let auth = json!({ "method": "password", "engine": "userpass", "username": "an" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap().to_owned();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Ba" }))
        .await;
    for at in 0..3 {
        let mut doc = request(&format!("Số {at}"), server.url("/a"));
        doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }]);
        bench.add(Some(&collection), doc).await;
    }
    let mut events = bench.app.events();
    let params = json!({ "targets": [collection], "config": {} });
    bench.call("run.start", params).await;
    let mut asked = 0;
    loop {
        let envelope = events.next().await.unwrap();
        match envelope.event {
            AppEvent::Asked { ask } => {
                asked += 1;
                let answer = json!({ "id": ask.id, "answer": "deny" });
                bench.call("asks.answer", answer).await;
            }
            AppEvent::RunEnded { .. } => break,
            _ => {}
        }
    }
    assert_eq!(asked, 1);
    assert!(server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_pasted_while_the_request_waits_is_used_at_once() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": { "method": "token" } },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap().to_owned();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;

    let mut events = bench.app.events();
    let sending = tokio::spawn({
        let app = bench.app.clone();
        let workspace = bench.workspace.clone();
        let params = json!({ "send": "gui", "request": draft(server.url("/a")) });
        async move { app.call(Some(&workspace), "request.send", params).await }
    });
    let asked = heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await;
    assert_eq!(
        serde_json::to_value(asked).unwrap()["ask"]["about"]["step"],
        "token"
    );
    let answer = json!({ "id": store, "value": "hvs-token-vua-dan" });
    bench.call("keystore.answer", answer).await;
    let report = tokio::time::timeout(Duration::from_secs(10), sending)
        .await
        .expect("the request must go on without asking again")
        .unwrap()
        .unwrap();
    assert_eq!(report["state"], "answered", "{report}");
    let last = store_server.requests().pop().unwrap();
    assert_eq!(last.header("x-vault-token"), Some("hvs-token-vua-dan"));
}

/// A browser sign-in connection. Without a port the app picks one, so parallel test suites do not
/// fight over 8250.
async fn browser_store(bench: &Bench, server: &Server) -> String {
    let auth = json!({ "method": "oidc", "redirect": "http://127.0.0.1/oidc/callback" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": server.url(""), "auth": auth },
    });
    let added = bench.call("keystore.add", params).await;
    added["id"].as_str().unwrap().to_owned()
}

fn callback_of(server: &Server) -> String {
    let begun = server.requests().into_iter().rev();
    let begun = begun
        .into_iter()
        .find(|one| one.target() == "/v1/auth/oidc/oidc/auth_url")
        .unwrap();
    let begun: Value = serde_json::from_slice(&begun.body).unwrap();
    begun["redirect_uri"].as_str().unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_that_cannot_begin_leaves_nothing_waiting() {
    let server = Server::start();
    server.reply(
        "/v1/auth/oidc/oidc/auth_url",
        Reply::json(&json!({ "data": { "auth_url": "" } })),
    );
    let bench = Bench::new().await;
    let store = browser_store(&bench, &server).await;
    let mut events = bench.app.events();
    let error = bench.fails("keystore.signIn", json!({ "id": store })).await;
    assert!(error.message.contains("allowed_redirect_uris"), "{error}");
    heard(&mut events, |event| matches!(event, AppEvent::VaultChanged)).await;
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed["stores"][0]["state"]["type"], "signedOut");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stray_answer_does_not_end_the_sign_in() {
    let server = Server::start();
    server.reply(
        "/v1/auth/oidc/oidc/auth_url",
        Reply::json(
            &json!({ "data": { "auth_url": "https://idp.example.com/?state=st-7&nonce=n" } }),
        ),
    );
    server.reply(
        "/v1/auth/oidc/oidc/callback",
        Reply::json(&json!({ "auth": { "client_token": "phien", "lease_duration": 3600 } })),
    );
    let bench = Bench::new().await;
    let store = browser_store(&bench, &server).await;
    bench.call("keystore.signIn", json!({ "id": store })).await;
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed["stores"][0]["state"]["type"], "signingIn");
    let callback = callback_of(&server);
    let open = async |query: &str| {
        let address = format!("{callback}?{query}");
        tokio::task::spawn_blocking(move || visit(&address))
            .await
            .unwrap()
    };
    assert!(open("state=khac&code=c").await.contains("400"));
    assert!(open("state=st-7&code=c").await.contains("200 OK"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_secret_id_replaces_the_one_of_the_role() {
    let store_server = vault_server(&[VALUE]);
    store_server.reply(
        "/v1/auth/approle/login",
        Reply::json(&json!({ "auth": { "client_token": "phien", "lease_duration": 3600 } })),
    );
    let server = Server::start();
    let bench = Bench::new().await;
    let auth = json!({ "method": "appRole", "roleId": "vai-tro" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, store, "Khóa prod", place).await;
    let step = bench.call("keystore.signIn", json!({ "id": store })).await;
    assert_eq!(step["step"], "secretId");
    let answer = json!({ "id": store, "value": "secret-id-moi" });
    bench.call("keystore.answer", answer).await;
    let report = bench.send(draft(server.url("/a"))).await;
    assert_eq!(report["state"], "answered", "{report}");
    let requests = store_server.requests();
    let login = requests
        .iter()
        .find(|one| one.target().ends_with("approle/login"))
        .unwrap();
    assert!(login.text().contains("secret-id-moi"));
    assert_not_on_disk(bench.dir(), "secret-id-moi");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_that_changed_in_the_store_replaces_the_kept_one() {
    let store_server = vault_server(&[VALUE]);
    store_server.reply(
        "/v1/auth/userpass/login/an",
        Reply::json(&json!({ "auth": { "client_token": "phien", "lease_duration": 1 } })),
    );
    let bench = Bench::new().await;
    let auth = json!({ "method": "password", "engine": "userpass", "username": "an" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
        "credentials": { "password": "mat-khau-cu" },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap();
    let answer = json!({ "id": store, "value": "mat-khau-moi" });
    bench.call("keystore.answer", answer).await;
    // A one-second session counts as expired, so the app signs in again with the stored password.
    bench.call("keystore.check", json!({ "id": store })).await;
    let requests = store_server.requests();
    let mut logins = requests
        .iter()
        .filter(|one| one.target().ends_with("login/an"));
    assert!(logins.next_back().unwrap().text().contains("mat-khau-moi"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_kept_only_in_memory_can_still_be_signed_out() {
    let store_server = vault_server(&[VALUE]);
    store_server.reply(
        "/v1/auth/userpass/login/an",
        Reply::json(&json!({ "auth": { "client_token": "phien-9", "lease_duration": 3600 } })),
    );
    let bench = Bench::new().await;
    let auth = json!({ "method": "password", "engine": "userpass", "username": "an" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
        "remember": false,
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap();
    let answer = json!({ "id": store, "value": "mat-khau" });
    bench.call("keystore.answer", answer).await;
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed["stores"][0]["signedIn"], true);
    bench.call("keystore.signOut", json!({ "id": store })).await;
    let bench = {
        bench
            .call(
                "keystore.answer",
                json!({ "id": store, "value": "mat-khau" }),
            )
            .await;
        bench.restart().await
    };
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(
        listed["stores"][0]["state"]["type"], "signedOut",
        "{listed}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_aws_profile_with_sso_signs_in_with_a_code_on_the_web() {
    let server = Server::start();
    server.reply(
        "/client/register",
        Reply::json(&json!({ "clientId": "may", "clientSecret": "bi-mat-may" })),
    );
    server.reply(
        "/device_authorization",
        Reply::json(&json!({
            "deviceCode": "ma-an", "userCode": "ABCD-EFGH", "verificationUri": "https://d.example/",
            "expiresIn": 600, "interval": 1,
        })),
    );
    server.reply(
        "/token",
        Reply::json(&json!({ "accessToken": "phien-sso", "expiresIn": 3600 })),
    );
    let bench = Bench::new().await;
    std::fs::create_dir_all(bench.aws()).unwrap();
    let profile = format!(
        "[profile cong-ty]\nsso_start_url = https://d-1.awsapps.com/start\nsso_region = us-east-1\n\
         sso_account_id = 123\nsso_role_name = doc\nregion = eu-west-1\nendpoint_url = {}\n",
        server.url("")
    );
    std::fs::write(bench.aws().join("config"), profile).unwrap();
    let params = json!({
        "name": "AWS công ty",
        "config": { "kind": "aws", "keys": { "source": "profile", "profile": "cong-ty" } },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap();
    let mut events = bench.app.events();
    let begun = bench.call("keystore.signIn", json!({ "id": store })).await;
    assert_eq!(begun["code"], "ABCD-EFGH");
    assert_eq!(begun["url"], "https://d.example/");
    heard(
        &mut events,
        |event| matches!(event, AppEvent::KeystoreSignIn { view } if view.error.is_none()),
    )
    .await;
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed["stores"][0]["state"]["type"], "ready", "{listed}");
    assert_not_on_disk(bench.dir(), "phien-sso");
}
