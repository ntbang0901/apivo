mod support;

use std::{sync::Arc, time::Duration};

use s1post_keystore::{Kind, Place, Status, TroubleKind};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{Memory, keeper, keeper_at, store, vault};

const HOUR: Duration = Duration::from_secs(3600);

fn place(text: &str) -> Place {
    Place::read(Kind::HashiCorp, text).unwrap()
}

fn kv2(fields: Value) -> Reply {
    Reply::json(&json!({ "data": { "data": fields, "metadata": { "version": 3 } } }))
}

fn mount(server: &Server, path: &str, kind: &str, version: &str) {
    server.reply(
        &format!("/v1/sys/internal/ui/mounts/{path}"),
        Reply::json(&json!({ "data": {
            "path": format!("{}/", path.split('/').next().unwrap()), "type": kind,
            "options": { "version": version },
        } })),
    );
}

fn token() -> Value {
    json!({ "method": "token" })
}

fn typed() -> Value {
    json!({ "token": "hvs-test-token" })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bare_path_is_looked_up_and_many_readers_cause_one_call() {
    let server = Server::start();
    mount(&server, "secret/app/prod", "kv", "2");
    server.reply(
        "/v1/secret/data/app/prod",
        kv2(json!({ "password": "password-1", "user": "an" })).delay(Duration::from_millis(80)),
    );
    let keeper = Arc::new(keeper());
    let sessions = Arc::new(Memory::default());
    let store = Arc::new(store(vault(server.url(""), token()), typed()));

    let mut readers = tokio::task::JoinSet::new();
    for at in 0..20 {
        let (keeper, sessions, store) = (keeper.clone(), sessions.clone(), store.clone());
        readers.spawn(async move {
            let field = if at % 2 == 0 { "password" } else { "user" };
            let place = place(&format!("secret/app/prod#{field}"));
            keeper
                .read(&store, &place, HOUR, &*sessions)
                .await
                .unwrap()
                .value
        });
    }
    let mut got = vec![];
    while let Some(value) = readers.join_next().await {
        got.push(value.unwrap());
    }
    assert_eq!(
        got.iter().filter(|value| *value == "password-1").count(),
        10
    );
    let sent = server.requests();
    assert_eq!(sent.len(), 2, "{}", server.trail());
    assert_eq!(sent[1].header("x-vault-token"), Some("hvs-test-token"));
    assert_eq!(sent[1].header("x-vault-namespace"), Some("team-a"));
    assert_eq!(sent[1].header("x-vault-request"), Some("true"));

    let password = place("secret/app/prod#password");
    assert_eq!(
        keeper.peek("store-1", &password, HOUR).as_deref(),
        Some("password-1")
    );
    assert!(keeper.age("store-1", &password).is_some());
    keeper.forget(Some("store-1"));
    assert_eq!(keeper.peek("store-1", &password, HOUR), None);
    keeper
        .read(&store, &password, HOUR, &*sessions)
        .await
        .unwrap();
    keeper
        .read(&store, &password, Duration::ZERO, &*sessions)
        .await
        .unwrap();
    assert_eq!(server.requests().len(), 6, "{}", server.trail());

    let full = keeper.resolve(&store, &password, &*sessions).await.unwrap();
    assert_eq!(full.to_string(), "kv2:secret:app/prod#password");
    let log = sessions.log();
    assert!(
        !log.contains("password-1") && !log.contains("hvs-token"),
        "{log}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn kv1_an_old_version_and_a_pasted_data_path_are_read() {
    let server = Server::start();
    server.reply(
        "/v1/old/app",
        Reply::json(&json!({ "data": { "key": 12345 }, "lease_duration": 3600 })),
    );
    server.reply(
        "/v1/secret/data/app?version=2",
        kv2(json!({ "key": "second version" })),
    );
    server.reply(
        "/v1/secret/data/data/app",
        Reply::new(404).body(r#"{"errors":[]}"#),
    );
    server.reply("/v1/secret/data/app", kv2(json!({ "key": "latest" })));
    server.reply(
        "/v1/secret/data/deleted",
        Reply::new(404).body(r#"{"data":{"data":null,"metadata":{"deletion_time":"x"}}}"#),
    );
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(vault(server.url(""), token()), typed());
    let read = async |text: &str| {
        let found = keeper.read(&store, &place(text), HOUR, &sessions).await;
        found
            .map(|found| found.value)
            .map_err(|trouble| trouble.message)
    };
    assert_eq!(read("kv1:old:app").await.unwrap(), "12345");
    assert_eq!(
        read("kv2:secret:app?version=2#key").await.unwrap(),
        "second version"
    );
    assert_eq!(read("kv2:secret:data/app").await.unwrap(), "latest");
    let gone = read("kv2:secret:deleted").await.unwrap_err();
    assert!(
        gone.contains("was deleted") && gone.contains("secret/data/deleted"),
        "{gone}"
    );
    let wrong = read("kv2:secret:app#missing").await.unwrap_err();
    assert!(wrong.contains("It has: key"), "{wrong}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_read_tells_an_expired_token_from_a_missing_right() {
    let server = Server::start();
    let denied = || Reply::new(403).body(r#"{"errors":["permission denied"]}"#);
    server.reply("/v1/secret/data/private", denied());
    server.reply(
        "/v1/auth/token/lookup-self",
        Reply::json(&json!({ "data": {} })),
    );
    server.reply("/v1/auth/token/lookup-self", denied());
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(vault(server.url(""), token()), typed());
    let kin = place("kv2:secret:private");
    let right = keeper
        .read(&store, &kin, HOUR, &sessions)
        .await
        .err()
        .unwrap();
    assert_eq!(right.kind, TroubleKind::Denied);
    assert!(right.message.contains("needs read permission"), "{right}");
    let gone = keeper
        .read(&store, &kin, HOUR, &sessions)
        .await
        .err()
        .unwrap();
    assert_eq!(gone.kind, TroubleKind::SignIn);
}

fn auth(token: &str, seconds: u32) -> Reply {
    Reply::json(&json!({ "auth": {
        "client_token": token, "lease_duration": seconds, "renewable": true,
    } }))
}

#[tokio::test(flavor = "multi_thread")]
async fn app_role_signs_in_alone_and_renews_before_it_runs_out() {
    let server = Server::start();
    server.reply("/v1/auth/approle/login", auth("session-1", 1));
    server.reply("/v1/auth/token/renew-self", auth("session-2", 3600));
    server.reply("/v1/secret/data/a", kv2(json!({ "k": "v" })));
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(
        vault(
            server.url(""),
            json!({ "method": "appRole", "roleId": "role-id" }),
        ),
        json!({ "secretId": "secret-id" }),
    );
    let at = place("kv2:secret:a");
    // A one-second session counts as expired at once, so the next call signs in again.
    keeper
        .read(&store, &at, Duration::ZERO, &sessions)
        .await
        .unwrap();
    let login = &server.requests()[0];
    assert!(
        login.text().contains(r#""role_id":"role-id""#),
        "{}",
        login.text()
    );
    assert!(login.header("x-vault-token").is_none());
    keeper
        .read(&store, &at, Duration::ZERO, &sessions)
        .await
        .unwrap();
    assert_eq!(server.trail().matches("approle/login").count(), 2);

    let mut old = sessions.kept.lock().unwrap()["store-1"].clone();
    old.expires_at = Some(old.expires_at.unwrap() + 3_000_000);
    old.more = json!({ "ttl": 36_000 });
    sessions.kept.lock().unwrap().insert("store-1".into(), old);
    keeper
        .read(&store, &at, Duration::ZERO, &sessions)
        .await
        .unwrap();
    assert!(server.trail().contains("renew-self"), "{}", server.trail());
    let last = server.requests().pop().unwrap();
    assert_eq!(last.header("x-vault-token"), Some("session-2"));
    assert!(!sessions.log().contains("secret-id"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_is_typed_once_and_the_session_is_kept() {
    let server = Server::start();
    server.reply("/v1/auth/ldap/login/an", auth("session", 3600));
    server.reply("/v1/secret/data/a", kv2(json!({ "k": "v" })));
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(
        vault(
            server.url(""),
            json!({ "method": "password", "engine": "ldap", "username": "an" }),
        ),
        json!({}),
    );
    let at = place("kv2:secret:a");
    assert_eq!(keeper.status(&store, &sessions), Status::SignedOut);
    let need = keeper
        .read(&store, &at, HOUR, &sessions)
        .await
        .err()
        .unwrap();
    assert_eq!(need.kind, TroubleKind::SignIn);
    keeper
        .enter(&store, "typed-password", &sessions)
        .await
        .unwrap();
    assert!(matches!(
        keeper.status(&store, &sessions),
        Status::Ready { until: Some(_) }
    ));
    assert_eq!(
        keeper
            .read(&store, &at, HOUR, &sessions)
            .await
            .unwrap()
            .value,
        "v"
    );
    assert!(!format!("{:?}{}", sessions.kept, sessions.log()).contains("typed-password"));
    keeper.sign_out(&store, &sessions);
    assert_eq!(keeper.status(&store, &sessions), Status::SignedOut);
    assert!(keeper.read(&store, &at, HOUR, &sessions).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_browser_login_of_vault_accepts_only_its_own_answer() {
    let server = Server::start();
    server.reply(
        "/v1/auth/oidc/oidc/auth_url",
        Reply::json(&json!({ "data": {
            "auth_url": "https://idp.example.com/a?state=st-1&nonce=no-1&client_id=x",
        } })),
    );
    server.reply("/v1/auth/oidc/oidc/callback", auth("session", 3600));
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(
        vault(server.url(""), json!({ "method": "oidc", "role": "dev" })),
        json!({}),
    );
    let redirect = s1post_keystore::Keeper::redirect(&store).unwrap();
    assert_eq!(redirect, "http://localhost:8250/oidc/callback");
    let browser = keeper
        .begin_browser(&store, redirect, &sessions)
        .await
        .unwrap();
    assert!(browser.url.starts_with("https://idp.example.com/a?"));
    let asked: Value = serde_json::from_slice(&server.requests()[0].body).unwrap();
    assert_eq!(asked["role"], "dev");
    let client_nonce = asked["client_nonce"].as_str().unwrap().to_owned();

    let wrong = keeper
        .finish_browser(
            &store,
            &browser,
            "/oidc/callback?state=other&code=c",
            &sessions,
        )
        .await
        .err()
        .unwrap();
    assert!(wrong.message.contains("state does not match"), "{wrong}");
    assert!(browser.stray("/oidc/callback?code=c").is_some());
    assert!(browser.stray("/oidc/callback?state=st-1&error=x").is_none());
    keeper
        .finish_browser(
            &store,
            &browser,
            "/oidc/callback?state=st-1&code=swap-code",
            &sessions,
        )
        .await
        .unwrap();
    let back = server.requests().pop().unwrap();
    for part in [
        "state=st-1",
        "nonce=no-1",
        "code=swap-code",
        &format!("client_nonce={client_nonce}"),
    ] {
        assert!(back.target().contains(part), "{}", back.target());
    }
    assert!(matches!(
        keeper.status(&store, &sessions),
        Status::Ready { .. }
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn folders_and_field_names_are_listed_without_values() {
    let server = Server::start();
    server.reply(
        "/v1/sys/internal/ui/mounts",
        Reply::json(&json!({ "data": { "secret": {
            "secret/": { "type": "kv", "options": { "version": "2" } },
            "database/": { "type": "database" },
        } } })),
    );
    server.reply(
        "/v1/secret/metadata/app?list=true",
        Reply::json(&json!({ "data": { "keys": ["prod", "cũ/", "a#b"] } })),
    );
    server.reply(
        "/v1/secret/metadata/empty?list=true",
        Reply::new(404).body(r#"{"errors":[]}"#),
    );
    server.reply(
        "/v1/secret/data/app/prod",
        kv2(json!({ "user": "an", "password": "hidden" })),
    );
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(vault(server.url(""), token()), typed());
    let browse = async |at: &str| {
        let page = keeper
            .browse(&store, at, None, "", &sessions)
            .await
            .unwrap();
        page.entries
            .into_iter()
            .map(|entry| format!("{} {} {}", entry.name, entry.place, entry.folder))
            .collect::<Vec<_>>()
    };
    assert_eq!(browse("").await, ["secret/ kv2:secret: true"]);
    assert_eq!(
        browse("kv2:secret:app/").await,
        [
            "prod kv2:secret:app/prod false",
            "cũ/ kv2:secret:app/cũ/ true",
            "a#b kv2:secret:app/a%23b false",
        ]
    );
    assert!(browse("kv2:secret:empty/").await.is_empty());
    server.reply(
        "/v1/secret/metadata/50%25%20c%C5%A9%3F?list=true",
        Reply::json(&json!({ "data": { "keys": ["inside"] } })),
    );
    assert_eq!(
        browse("kv2:secret:50%25 cũ%3F/").await,
        ["inside kv2:secret:50%25 cũ%3F/inside false"]
    );
    server.reply("/v1/secret/metadata/forbidden?list=true", Reply::new(403));
    server.reply("/v1/auth/token/lookup-self", Reply::json(&json!({})));
    let denied = keeper.browse(&store, "kv2:secret:forbidden/", None, "", &sessions);
    let denied = denied.await.err().unwrap();
    assert!(denied.message.contains("list permission"), "{denied}");
    assert_eq!(
        browse("kv2:secret:app/prod").await,
        [
            "user kv2:secret:app/prod#user false",
            "password kv2:secret:app/prod#password false",
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_for_a_value_someone_else_is_reading_is_told_too() {
    let server = Server::start();
    let slow = kv2(json!({ "k": "v" })).delay(Duration::from_millis(400));
    server.reply("/v1/secret/data/a", slow);
    let keeper = keeper();
    let store = store(vault(server.url(""), token()), typed());
    let at = place("kv2:secret:a#k");
    let (first, second) = (Memory::default(), Memory::default());
    let (one, two) = tokio::join!(keeper.read(&store, &at, HOUR, &first), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        keeper.read(&store, &at, HOUR, &second).await
    });
    assert_eq!(
        (one.unwrap().value, two.unwrap().value),
        ("v".into(), "v".into())
    );
    assert_eq!(*first.waits.lock().unwrap(), [false, true]);
    assert_eq!(*second.waits.lock().unwrap(), [false, true]);

    keeper.read(&store, &at, HOUR, &second).await.unwrap();
    assert_eq!(
        second.waits.lock().unwrap().len(),
        2,
        "a kept value has no wait"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dynamic_secret_gives_its_two_fields_from_one_lease() {
    let server = Server::start();
    let account = |name: &str| {
        Reply::json(&json!({
            "lease_id": "database/creds/ro/1", "lease_duration": 600,
            "data": { "username": name, "password": format!("{name}-mk") },
        }))
    };
    server.reply("/v1/database/creds/ro", account("v-1"));
    server.reply("/v1/database/creds/ro", account("v-2"));
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(vault(server.url(""), token()), typed());
    let read = async |field: &str| {
        let at = place(&format!("raw:database/creds/ro#{field}"));
        keeper
            .read(&store, &at, Duration::ZERO, &sessions)
            .await
            .unwrap()
            .value
    };
    assert_eq!(read("username").await, "v-1");
    assert_eq!(read("password").await, "v-1-mk");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_standby_node_is_followed_once_and_a_sealed_vault_is_named() {
    let real = Server::start();
    real.reply(
        "/v1/secret/data/a",
        kv2(json!({ "k": "from the primary node" })),
    );
    let standby = Server::start();
    standby.reply(
        "/v1/secret/data/a",
        Reply::new(307).header("Location", real.url("/v1/secret/data/a")),
    );
    standby.reply(
        "/v1/secret/data/sealed",
        Reply::new(503).body(r#"{"errors":["Vault is sealed"]}"#),
    );
    standby.reply("/v1/sys/health", Reply::new(503));
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(vault(standby.url(""), token()), typed());
    let found = keeper
        .read(&store, &place("kv2:secret:a"), HOUR, &sessions)
        .await
        .unwrap();
    assert_eq!(found.value, "from the primary node");
    let sealed = keeper
        .read(&store, &place("kv2:secret:sealed"), HOUR, &sessions)
        .await;
    let sealed = sealed.err().unwrap();
    assert!(sealed.message.contains("sealed"), "{sealed}");
    assert!(keeper.check(&store, &sessions).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_jwt_from_the_company_provider_is_traded_for_a_vault_token() {
    let server = Server::start();
    server.reply(
        "/idp/.well-known/openid-configuration",
        Reply::json(&json!({
            "authorization_endpoint": "https://idp.example.com/authorize",
            "token_endpoint": server.url("/idp/token"),
        })),
    );
    server.reply(
        "/idp/token",
        Reply::json(&json!({ "access_token": "access", "id_token": "the-id-token" })),
    );
    server.reply("/v1/auth/jwt/login", auth("session-jwt", 3600));
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(
        vault(
            server.url(""),
            json!({ "method": "jwt", "issuer": server.url("/idp"), "clientId": "app-id", "role": "dev" }),
        ),
        json!({}),
    );
    let redirect = "http://127.0.0.1:9/callback".to_owned();
    let browser = keeper
        .begin_browser(&store, redirect, &sessions)
        .await
        .unwrap();
    let page = url::Url::parse(&browser.url).unwrap();
    let query: std::collections::HashMap<_, _> = page.query_pairs().into_owned().collect();
    assert_eq!(query["scope"], "openid");
    assert_eq!(query["code_challenge_method"], "S256");
    let back = format!("/callback?code=swap-code&state={}", query["state"]);
    keeper
        .finish_browser(&store, &browser, &back, &sessions)
        .await
        .unwrap();
    let login = server.requests().pop().unwrap();
    let body: Value = serde_json::from_slice(&login.body).unwrap();
    assert_eq!(body, json!({ "jwt": "the-id-token", "role": "dev" }));
    assert!(matches!(
        keeper.status(&store, &sessions),
        Status::Ready { .. }
    ));
    assert!(
        !sessions.log().contains("the-id-token"),
        "{}",
        sessions.log()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_token_file_of_the_vault_command_is_read_and_its_troubles_name_that_command() {
    let server = Server::start();
    server.reply("/v1/secret/data/a", kv2(json!({ "k": "v" })));
    server.reply("/v1/secret/data/b", Reply::new(403));
    server.reply("/v1/auth/token/lookup-self", Reply::new(403));
    let home = tempfile::tempdir().unwrap();
    let keeper = keeper_at(Some(home.path().to_owned()), None, vec![]);
    let sessions = Memory::default();
    let auth = json!({ "method": "token", "fromFile": true });
    let store = store(vault(server.url(""), auth), json!({}));
    assert_eq!(
        keeper.step(&store),
        None,
        "the app cannot replace this file"
    );
    let read = async |at: &str| keeper.read(&store, &place(at), HOUR, &sessions).await;
    let missing = read("kv2:secret:a").await.err().unwrap();
    assert!(missing.message.contains("vault login"), "{missing}");
    assert!(server.requests().is_empty());

    std::fs::write(home.path().join(".vault-token"), "hvs-from-file\n").unwrap();
    assert_eq!(read("kv2:secret:a").await.unwrap().value, "v");
    let last = server.requests().pop().unwrap();
    assert_eq!(last.header("x-vault-token"), Some("hvs-from-file"));
    let expired = read("kv2:secret:b").await.err().unwrap();
    assert_eq!(expired.kind, TroubleKind::Denied);
    assert!(expired.message.contains("vault login"), "{expired}");
}

#[tokio::test(flavor = "multi_thread")]
async fn checking_with_a_dead_typed_token_is_a_failure_and_with_none_is_not_signed_in() {
    let server = Server::start();
    server.reply("/v1/sys/health", Reply::new(200));
    server.reply("/v1/auth/token/lookup-self", Reply::new(403));
    let keeper = keeper();
    let sessions = Memory::default();
    let dead = store(vault(server.url(""), token()), typed());
    let error = keeper.check(&dead, &sessions).await.err().unwrap();
    assert!(error.message.contains("expired"), "{error}");
    let empty = store(vault(server.url(""), token()), json!({}));
    let reach = keeper.check(&empty, &sessions).await.unwrap();
    assert!(!reach.signed_in, "{}", reach.detail);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_old_version_is_not_pretended_on_kv1() {
    let server = Server::start();
    server.reply("/v1/kv/a", Reply::json(&json!({ "data": { "k": "v" } })));
    let keeper = keeper();
    let store = store(vault(server.url(""), token()), typed());
    let old = place("kv1:kv:a?version=2");
    let error = keeper.read(&store, &old, HOUR, &Memory::default()).await;
    assert!(error.err().unwrap().message.contains("KV 1"));
    assert!(server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_error_that_repeats_a_credential_is_told_without_it() {
    let server = Server::start();
    server.reply(
        "/v1/kv/app",
        Reply::json(&json!({ "errors": ["proxy rejected X-Vault-Token hvs-test-token"] }))
            .status(500),
    );
    server.reply(
        "/v1/auth/approle/login",
        Reply::json(&json!({ "errors": ["invalid secret id: secret-id-1"] })).status(400),
    );
    let (keeper, sessions) = (keeper(), Memory::default());
    let place = place("kv1:kv:app#key");

    let typed = store(vault(server.url(""), token()), typed());
    let refused = keeper.read(&typed, &place, HOUR, &sessions).await;
    let message = refused.err().unwrap().message;
    assert!(message.contains("proxy rejected"), "{message}");
    assert!(!message.contains("hvs-test-token"), "{message}");

    let role = store(
        vault(
            server.url(""),
            json!({ "method": "appRole", "roleId": "role-1" }),
        ),
        json!({ "secretId": "secret-id-1" }),
    );
    let refused = keeper.read(&role, &place, HOUR, &sessions).await;
    let message = refused.err().unwrap().message;
    assert!(message.contains("invalid secret id"), "{message}");
    assert!(!message.contains("secret-id-1"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_never_reaches_a_server_it_was_not_opened_on() {
    let (old, new) = (Server::start(), Server::start());
    for (server, token) in [(&old, "token-of-old"), (&new, "token-of-new")] {
        server.reply(
            "/v1/auth/approle/login",
            auth(token, 3600).delay(Duration::from_millis(200)),
        );
        server.reply(
            "/v1/kv/app",
            Reply::json(&json!({ "data": { "key": "value" } })),
        );
    }
    let at = |server: &Server, remember| {
        let config = vault(
            server.url(""),
            json!({ "method": "appRole", "roleId": "role-1" }),
        );
        s1post_keystore::Store {
            remember,
            ..store(config, json!({ "secretId": "secret-id-1" }))
        }
    };
    let place = place("kv1:kv:app#key");
    for remember in [true, false] {
        let keeper = Arc::new(keeper());
        let sessions = Arc::new(Memory::default());
        let before = at(&old, remember);
        // The user edits the address while this login is still on its way.
        let slow = {
            let (keeper, sessions) = (keeper.clone(), sessions.clone());
            let (store, place) = (before.clone(), place.clone());
            tokio::spawn(async move { keeper.read(&store, &place, HOUR, &*sessions).await })
        };
        tokio::time::sleep(Duration::from_millis(50)).await;
        keeper.sign_out(&before, &*sessions);
        slow.await.unwrap().unwrap();

        let after = at(&new, remember);
        keeper.read(&after, &place, HOUR, &*sessions).await.unwrap();
    }
    for request in new.requests() {
        assert_ne!(
            request.header("x-vault-token"),
            Some("token-of-old"),
            "{}",
            new.trail()
        );
    }
}
