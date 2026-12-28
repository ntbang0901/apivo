//! Items from external stores used from the command line, with the same data folder as the app.

mod support;

use std::{fs, path::Path, sync::Arc};

use s1post_local::{DATABASE, Db, FileKey, NewVaultStore, StoreSecret};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{Place, Ran, get};

const VALUE: &str = "gia-tri-tu-kho-ngoai-5";
const TOKEN: &str = "hvs-token-cua-thu";

fn vault_server() -> Server {
    let server = Server::start();
    server.reply(
        "/v1/sys/internal/ui/mounts/secret/app/prod",
        Reply::json(&json!({ "data": {
            "path": "secret/", "type": "kv", "options": { "version": "2" },
        } })),
    );
    server.reply(
        "/v1/secret/data/app/prod",
        Reply::json(&json!({ "data": { "data": { "password": VALUE } } })),
    );
    server
}

fn db(place: &Place) -> Db {
    let dir = place.path("data");
    fs::create_dir_all(&dir).unwrap();
    Db::open_beside(&dir.join(DATABASE), Arc::new(FileKey(dir.join("key")))).unwrap()
}

/// A connection as the app creates it.
fn connect(place: &Place, name: &str, config: Value, credentials: Value) {
    let db = db(place);
    let key = db.vault_key().unwrap().unwrap();
    let new = NewVaultStore {
        name: name.into(),
        kind: config["kind"].as_str().unwrap().into(),
        config: config.to_string(),
    };
    let id = db.add_vault_store(&new).unwrap();
    db.set_store_secret(
        &key,
        &id,
        StoreSecret::Credentials,
        Some(&credentials.to_string()),
    )
    .unwrap();
}

fn hashicorp(place: &Place, server: &Server, auth: Value, credentials: Value) {
    let config = json!({
        "kind": "hashiCorp", "remember": true, "address": server.url(""), "auth": auth,
    });
    connect(place, "Vault công ty", config, credentials);
}

fn s1post(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command.env("S1POST_DATA", place.path("data"));
    command.output().unwrap().into()
}

fn run(place: &Place, more: &[&str]) -> Ran {
    let base = ["run", "c.json", "--verbose", "--report", "json=r.json"];
    s1post(place, &[&base[..], more].concat())
}

fn sends(header: &str) -> Value {
    let mut item = get("A", "/a", "");
    item["request"]["header"] = json!([{"key": "x-khoa", "value": header}]);
    item
}

fn assert_nowhere(dir: &Path, text: &str) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            assert_nowhere(&path, text);
        } else {
            let bytes = fs::read(&path).unwrap();
            let is_in = bytes.windows(text.len()).any(|at| at == text.as_bytes());
            assert!(!is_in, "{} holds the value", path.display());
        }
    }
}

#[test]
fn linking_checking_and_running_share_the_store_of_the_app() {
    let store = vault_server();
    let place = Place::new();
    hashicorp(
        &place,
        &store,
        json!({ "method": "token" }),
        json!({ "token": TOKEN }),
    );
    let link = [
        "secret",
        "link",
        "Khóa prod",
        "--from",
        "Vault công ty",
        "--at",
        "secret/app/prod#password",
    ];
    let ran = s1post(&place, &link).exits(0);
    assert!(
        ran.err.contains("kv2:secret:app/prod#password"),
        "{}",
        ran.err
    );

    let listed = s1post(&place, &["secret", "list"]).exits(0);
    assert!(listed.out.contains("SOURCE"), "{}", listed.out);
    assert!(
        listed
            .out
            .contains("Vault công ty: kv2:secret:app/prod#password")
    );
    let checked = s1post(&place, &["secret", "check"]).exits(0);
    assert_eq!(
        checked.out.trim(),
        format!("Khóa prod: fetched, {} characters", VALUE.len())
    );

    place.collection(json!([sends("{{vault:Khóa prod}}")]));
    let ran = run(&place, &[]).exits(0);
    assert_eq!(place.server.requests()[0].header("x-khoa"), Some(VALUE));
    let shown = format!("{}{}{}", ran.out, ran.err, place.read("r.json"));
    assert!(!shown.contains(VALUE) && !shown.contains(TOKEN), "{shown}");
    assert_nowhere(place.dir.path(), VALUE);
    assert_nowhere(place.dir.path(), TOKEN);

    let unknown = ["secret", "link", "B", "--from", "Không có", "--at", "a#b"];
    let ran = s1post(&place, &unknown);
    assert_ne!(ran.code, 0);
    assert!(ran.err.contains("Available: Vault công ty"), "{}", ran.err);
}

#[test]
fn a_store_that_needs_a_person_is_reported_and_nothing_is_sent() {
    let store = vault_server();
    let place = Place::new();
    hashicorp(&place, &store, json!({ "method": "oidc" }), json!({}));
    let link = [
        "secret",
        "link",
        "Khóa prod",
        "--from",
        "Vault công ty",
        "--at",
        "kv2:secret:app/prod#password",
    ];
    s1post(&place, &link).exits(0);
    place.collection(json!([
        sends("{{vault:Khóa prod}}"),
        sends("{{vault:Khóa prod}}")
    ]));
    let ran = run(&place, &[]);
    assert_ne!(ran.code, 0, "{ran:?}");
    let shown = format!("{}{}", ran.out, ran.err);
    assert!(shown.contains("Sign in once in the app"), "{shown}");
    assert!(place.server.requests().is_empty());
    assert!(store.requests().is_empty(), "{}", store.trail());
    let checked = s1post(&place, &["secret", "check"]).exits(1);
    assert!(
        checked.out.contains("not signed in to store"),
        "{}",
        checked.out
    );
}

#[test]
fn a_collection_cannot_read_the_tokens_of_the_stores_from_the_environment() {
    let place = Place::new();
    place.collection(json!([sends(
        "[{{env:VAULT_TOKEN}}{{env:OP_SERVICE_ACCOUNT_TOKEN}}]"
    )]));
    let mut command = place.command(&["run", "c.json", "--system-env"]);
    command
        .env("S1POST_DATA", place.path("data"))
        .env("VAULT_TOKEN", TOKEN)
        .env("OP_SERVICE_ACCOUNT_TOKEN", "ops-cua-thu");
    command.output().unwrap();
    let sent = place.server.requests();
    let header = sent[0].header("x-khoa").unwrap();
    assert!(
        !header.contains("token") && !header.contains("ops-"),
        "{header}"
    );
}

#[test]
fn checking_goes_through_the_proxy_of_the_environment_like_a_run() {
    let proxy = Server::start();
    let place = Place::new();
    let config = json!({
        "kind": "hashiCorp", "remember": true, "address": "http://kho.vi-du.invalid",
        "auth": { "method": "token" },
    });
    connect(&place, "Vault công ty", config, json!({ "token": TOKEN }));
    let link = [
        "secret",
        "link",
        "Khóa",
        "--from",
        "Vault công ty",
        "--at",
        "kv2:secret:a#b",
    ];
    s1post(&place, &link).exits(0);
    let mut command = place.command(&["secret", "check"]);
    command
        .env("S1POST_DATA", place.path("data"))
        .env("HTTP_PROXY", proxy.url(""));
    command.output().unwrap();
    assert!(
        proxy.trail().contains("kho.vi-du.invalid"),
        "{}",
        proxy.trail()
    );
}

#[test]
fn a_monitor_and_a_saved_request_read_a_store_that_is_a_command() {
    let place = support::monitors::workspace();
    let config =
        json!({ "kind": "command", "remember": true, "line": "/usr/bin/printf %s-tu-lenh {name}" });
    connect(&place, "Lệnh nhà", config, json!({}));
    let ran = |args: &[&str]| -> Ran {
        let mut command = place.command(args);
        command
            .current_dir(place.path("kho"))
            .env("S1POST_DATA", place.path("data"))
            .env("S1POST_BACKGROUND", place.path("nen"));
        command.output().unwrap().into()
    };
    let link = [
        "secret",
        "link",
        "Khóa prod",
        "--from",
        "Lệnh nhà",
        "--at",
        "prod",
    ];
    ran(&link).exits(0);
    let path = place.path("kho/collections/don-hang/r1.yaml");
    let request = fs::read_to_string(&path).unwrap();
    let headers = "headers:\n  - name: X-Khoa\n    value: '{{vault:Khóa prod}}'\n";
    fs::write(&path, request + headers).unwrap();
    let create = [
        "monitor",
        "create",
        "--collection",
        "Đơn hàng",
        "--no-run-now",
    ];
    ran(&create).exits(0);
    ran(&["monitor", "run", "Đơn hàng"]).exits(0);
    let sent = place.server.requests();
    assert_eq!(sent[0].header("x-khoa"), Some("prod-tu-lenh"));

    let ran = ran(&["send", "Tạo đơn", "--verbose"]).exits(0);
    let sent = place.server.requests();
    let last = sent.last().unwrap().header("x-khoa");
    assert_eq!(last, Some("prod-tu-lenh"));
    assert!(!ran.err.contains("prod-tu-lenh"), "{}", ran.err);
}
