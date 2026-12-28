//! Secrets used to get tokens only reach the token provider, and do not stay in the token store.

use std::sync::{Arc, Mutex};

use s1post_model::{Collection, Node};
use s1post_oauth::{Config, Token};
use s1post_runner::{Desk, Event, Listener, RunOptions, Runner, TokenInfo, TokenStore, Tokens};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::{
    FakeVault, VALUE, elsewhere, failure,
    support::{Ran, collection, config, get, item, options, run_with},
};

/// The token comes from `localhost`, the API is on `127.0.0.1`.
fn signed_in(server: &Server, extra: &Value) -> Value {
    let mut params = json!({
        "grant_type": "client_credentials", "accessTokenUrl": elsewhere(server, "/token"),
        "clientId": "app", "clientSecret": "{{vault:khóa app}}", "client_authentication": "body",
    });
    let fields = params.as_object_mut().unwrap();
    fields.extend(extra.as_object().unwrap().clone());
    let params: Vec<_> = fields
        .iter()
        .map(|(key, value)| json!({"key": key, "value": value}))
        .collect();
    json!({"method": "GET", "url": "{{base}}/a", "auth": {"type": "oauth2", "oauth2": params}})
}

fn token(value: &str) -> Reply {
    Reply::json(&json!({"access_token": value, "token_type": "bearer", "expires_in": 3600}))
}

/// Keeps what was handed to the token store.
#[derive(Clone, Default)]
struct Shelf(Arc<Mutex<Vec<TokenInfo>>>);

impl TokenStore for Shelf {
    fn load(&self, _: &str) -> Result<Option<Token>, String> {
        Ok(None)
    }

    fn save(&self, info: &TokenInfo, _: &Token) -> Result<(), String> {
        self.0.lock().unwrap().push(info.clone());
        Ok(())
    }
}

impl Shelf {
    fn last(&self) -> TokenInfo {
        self.0.lock().unwrap().last().unwrap().clone()
    }
}

async fn run(server: &Server, vault: &Arc<FakeVault>, shelf: &Shelf, request: Value) -> Ran {
    let mut config = config();
    config.tokens = Arc::new(Tokens::new(shelf.clone()));
    let options = RunOptions {
        vault: Some(vault.clone()),
        ..options(server)
    };
    run_with(
        config,
        collection(&[item("A", request, json!([]))]),
        options,
    )
    .await
}

/// A request's way of getting a token, as when stored.
fn saved(request: &Value) -> Config {
    let all = Collection::from_value(&collection(&[item("A", request.clone(), json!([]))]));
    let Some(Node::Item(item)) = all.unwrap().nodes.into_iter().next() else {
        unreachable!()
    };
    Config::read(&item.request.auth.unwrap()).unwrap().unwrap()
}

struct Silent;

impl Listener for Silent {
    fn on(&self, _: &Event) {}
}

fn desk(server: &Server) -> Desk {
    let mut any = get("A", "/a");
    any["id"] = "a".into();
    let all = Collection::from_value(&collection(&[any])).unwrap();
    let runner = Runner::new(config()).unwrap();
    runner
        .desk(&all, "a", &options(server), Arc::new(Silent))
        .unwrap()
}

#[tokio::test]
async fn a_client_secret_may_be_limited_to_the_login_server() {
    let server = Server::start();
    server.reply("/token", token("t1"));
    let vault = Arc::new(FakeVault::with("khóa app", "giữ-kín", &["localhost"]));
    let request = signed_in(&server, &json!({}));
    let ran = run(&server, &vault, &Shelf::default(), request).await;
    assert_eq!(failure(&ran), "Answered");
    let requests = server.requests();
    assert!(
        requests[0]
            .text()
            .contains("client_secret=gi%E1%BB%AF-k%C3%ADn")
    );
    assert_eq!(requests[1].header("Authorization"), Some("Bearer t1"));
}

#[tokio::test]
async fn a_client_secret_does_not_reach_a_login_server_that_is_not_listed() {
    let server = Server::start();
    let host = elsewhere(&server, "").replace("http://", "");
    let refused = format!(
        "could not get a token: \"khóa app\" from the vault may not be sent to {host}, so the request was not sent"
    );
    // A three-character or function-transformed value cannot be found by text.
    for (value, secret) in [
        (VALUE, "{{vault:khóa app}}"),
        ("abc", "{{vault:khóa app}}"),
        (VALUE, "{{vault:khóa app | hex}}"),
    ] {
        for way in ["body", "header"] {
            let vault = Arc::new(FakeVault::with("khóa app", value, &["127.0.0.1"]));
            let extra = json!({"client_authentication": way, "clientSecret": secret});
            let request = signed_in(&server, &extra);
            let ran = run(&server, &vault, &Shelf::default(), request).await;
            assert_eq!(failure(&ran), refused, "{secret} {way}");
        }
    }
    assert_eq!(server.trail(), "");
}

#[tokio::test]
async fn an_item_for_the_api_does_not_stand_in_the_way_of_the_login() {
    let server = Server::start();
    server.reply("/token", token("t1"));
    let vault = Arc::new(FakeVault::with("khóa app", "giữ-kín", &["localhost"]));
    vault.put("khóa api", "chỉ-cho-api", &["127.0.0.1"]);
    let mut request = signed_in(&server, &json!({"headerPrefix": "{{vault:khóa api}}"}));
    request["header"] = json!([{"key": "X-Key", "value": "{{vault:khóa api}}"}]);
    let ran = run(&server, &vault, &Shelf::default(), request).await;
    assert_eq!(failure(&ran), "Answered");
    assert_eq!(server.trail(), "/token /a");
}

#[tokio::test]
async fn a_saved_login_names_the_item_instead_of_its_value() {
    let server = Server::start();
    server.reply("/token", token("t1"));
    let shelf = Shelf::default();
    let vault = Arc::new(FakeVault::with("khóa app", " giữ-kín ", &[]));
    vault.put("nơi nhận", "api-riêng", &[]);
    let request = signed_in(&server, &json!({"scope": "đọc {{vault:nơi nhận}}"}));
    run(&server, &vault, &shelf, request).await;
    let info = shelf.last();
    let shown = format!("{info:?}");
    assert!(
        !shown.contains("giữ-kín") && !shown.contains("api-riêng"),
        "{shown}"
    );
    let config = *info.config.unwrap();
    assert_eq!(config.client_secret.as_deref(), Some("{{vault:khóa app}}"));
    assert_eq!(config.scope.as_deref(), Some("đọc {{vault:nơi nhận}}"));

    // After the secret changes in the vault, the next refresh uses the new value.
    vault.put("khóa app", " đã-đổi ", &["127.0.0.1"]);
    let mut desk = desk(&server);
    let config = desk.refill(config, &*vault).await.unwrap();
    assert_eq!(config.client_secret.as_deref(), Some("đã-đổi"));
    assert_eq!(config.scope.as_deref(), Some("đọc api-riêng"));
    let refused = desk.fetch(&config).await.unwrap_err().to_string();
    assert!(
        refused.contains("may not be sent to localhost"),
        "{refused}"
    );
}

#[tokio::test]
async fn a_login_with_a_changed_secret_is_not_saved() {
    let server = Server::start();
    server.reply("/token", token("t1"));
    let shelf = Shelf::default();
    let vault = Arc::new(FakeVault::with("khóa app", VALUE, &[]));
    let secret = json!({"clientSecret": "{{vault:khóa app | base64}}"});
    let ran = run(&server, &vault, &shelf, signed_in(&server, &secret)).await;
    assert_eq!(failure(&ran), "Answered");
    assert_eq!(shelf.last().config, None);
}

#[tokio::test]
async fn an_item_that_is_gone_is_named_when_refreshing() {
    let server = Server::start();
    server.reply("/token", token("t1"));
    let shelf = Shelf::default();
    let vault = Arc::new(FakeVault::with("khóa app", VALUE, &[]));
    run(&server, &vault, &shelf, signed_in(&server, &json!({}))).await;
    let config = *shelf.last().config.unwrap();
    let refused = desk(&server).refill(config, &FakeVault::default()).await;
    assert_eq!(
        refused.unwrap_err().to_string(),
        "could not get a token: the vault has no usable item for: vault:khóa app"
    );
}

#[tokio::test]
async fn the_vault_is_opened_only_once_a_pasted_token_is_refused() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("khóa app", "giữ-kín", &[]));
    let request = signed_in(&server, &json!({"accessToken": "dán-sẵn"}));
    run(&server, &vault, &Shelf::default(), request.clone()).await;
    assert_eq!(server.trail(), "/a");
    assert!(vault.asked.lock().unwrap().is_empty());

    let server = Server::start();
    server.reply("/a", Reply::text("").status(401));
    server.reply("/a", Reply::text("").status(200));
    server.reply("/token", token("t2"));
    let request = signed_in(&server, &json!({"accessToken": "dán-sẵn"}));
    run(&server, &vault, &Shelf::default(), request).await;
    assert_eq!(server.trail(), "/a /token /a");
    let requests = server.requests();
    assert!(
        requests[1]
            .text()
            .contains("client_secret=gi%E1%BB%AF-k%C3%ADn")
    );
    assert_eq!(requests[2].header("Authorization"), Some("Bearer t2"));
    assert_eq!(*vault.asked.lock().unwrap(), ["khóa app"]);
}

#[tokio::test]
async fn a_locked_vault_stops_the_login() {
    let server = Server::start();
    let vault = Arc::new(FakeVault {
        locked: true,
        ..FakeVault::default()
    });
    let request = signed_in(&server, &json!({}));
    let ran = run(&server, &vault, &Shelf::default(), request).await;
    assert_eq!(failure(&ran), "the vault is locked");
    assert_eq!(server.trail(), "");
}

#[tokio::test]
async fn the_page_opened_in_a_browser_is_checked_too() {
    let server = Server::start();
    let vault = FakeVault::with("tên app", "app-riêng", &["dang-nhap.vi-du.vn"]);
    vault.put("khóa app", VALUE, &["token.vi-du.vn"]);
    let config = signed_in(&server, &json!({"clientId": "{{vault:tên app}}"}));
    let mut desk = desk(&server);
    desk.refill(saved(&config), &vault).await.unwrap();
    let page = |host: &str| format!("https://{host}/login?client_id=app-ri%C3%AAng&state=x");
    // The client secret is not in this address, so its host list blocks nothing.
    desk.check_page(&page("dang-nhap.vi-du.vn")).unwrap();
    assert_eq!(
        desk.check_page(&page("vi-du.vn")).unwrap_err().to_string(),
        "could not get a token: \"tên app\" from the vault may not be sent to vi-du.vn, so the sign-in page was not opened"
    );
}
