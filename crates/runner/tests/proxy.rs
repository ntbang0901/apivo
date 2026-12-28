//! The proxy of a collection or folder replaces the app's setting.

mod support;

use s1post_core::Scope;
use s1post_runner::{ItemOutcome, RunOptions};
use s1post_testkit::Server;
use serde_json::{Value, json};
use support::{Ran, after, collection, config, get, run_with, scripted};

const AN: &str = "Basic YW46cyNjcmV0";

fn through(proxy: Value) -> Value {
    json!({ "s1postProxy": proxy })
}

fn custom() -> Value {
    through(json!({
        "mode": "custom", "url": "{{proxy}}", "username": "an", "password": "{{matkhau}}"
    }))
}

fn with_settings(mut collection: Value, settings: Value) -> Value {
    collection["protocolProfileBehavior"] = settings;
    collection
}

fn options(server: &Server, proxy: &Server) -> RunOptions {
    let environment = [
        ("base", server.url("")),
        ("proxy", proxy.url("")),
        ("matkhau", "s#cret".to_owned()),
    ];
    RunOptions {
        environment: environment.into_iter().collect::<Scope>(),
        ..RunOptions::default()
    }
}

async fn run(collection: Value, options: RunOptions) -> Ran {
    run_with(config(), collection, options).await
}

fn not_sent(ran: &Ran) -> &str {
    match &ran.reports()[0].outcome {
        ItemOutcome::NotSent(reason) => reason,
        other => panic!("should not have been sent: {other:?}"),
    }
}

#[tokio::test]
async fn requests_and_script_requests_go_through_the_proxy() {
    let (server, proxy) = (Server::start(), Server::start());
    let script = "pm.sendRequest(pm.environment.get('base') + '/token', () => {});";
    let items = [scripted("Đơn hàng", "/don", &[after(script)])];
    let ran = run(
        with_settings(collection(&items), custom()),
        options(&server, &proxy),
    )
    .await;
    assert_eq!(ran.script_errors(), Vec::<String>::new());
    assert!(server.requests().is_empty());
    let seen = proxy.requests();
    let lines: Vec<_> = seen.iter().map(|one| one.target().to_owned()).collect();
    assert_eq!(lines, [server.url("/don"), server.url("/token")]);
    for one in &seen {
        assert_eq!(one.header("Proxy-Authorization"), Some(AN));
    }
}

#[tokio::test]
async fn a_folder_may_go_straight_while_its_collection_uses_a_proxy() {
    let (server, proxy) = (Server::start(), Server::start());
    let folder = json!({
        "name": "Trong nhà",
        "protocolProfileBehavior": through(json!({ "mode": "direct" })),
        "item": [get("Kho", "/kho")],
    });
    let items = [folder, get("Đơn hàng", "/don")];
    run(
        with_settings(collection(&items), custom()),
        options(&server, &proxy),
    )
    .await;
    assert_eq!(server.requests()[0].target(), "/kho");
    assert_eq!(proxy.requests()[0].target(), server.url("/don"));
}

#[tokio::test]
async fn an_address_that_cannot_be_read_stops_the_request() {
    let (server, proxy) = (Server::start(), Server::start());
    for (address, reason) in [
        ("{{chưa-có}}", "{{chưa-có}}"),
        ("https://proxy.test:1", "https://"),
    ] {
        let settings = through(json!({ "mode": "custom", "url": address }));
        let ran = run(
            with_settings(collection(&[get("Đơn hàng", "/don")]), settings),
            options(&server, &proxy),
        )
        .await;
        let said = not_sent(&ran);
        assert!(
            said.contains("proxy") && said.contains(reason),
            "{address}: {said}"
        );
    }
    assert!(server.requests().is_empty() && proxy.requests().is_empty());
}

#[tokio::test]
async fn whoever_runs_may_ignore_the_saved_proxy() {
    let (server, proxy) = (Server::start(), Server::start());
    let options = RunOptions {
        ignore_saved_proxy: true,
        ..options(&server, &proxy)
    };
    run(
        with_settings(collection(&[get("Đơn hàng", "/don")]), custom()),
        options,
    )
    .await;
    assert_eq!(server.requests().len(), 1);
    assert!(proxy.requests().is_empty());
}
