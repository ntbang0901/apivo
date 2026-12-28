//! Vault values only reach the hosts their item allows, whatever route they take.

#[path = "../support/mod.rs"]
mod support;

mod fill;
mod functions;
mod logins;
mod runs;

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use s1post_runner::{HostRule, ItemOutcome, RunOptions, ScriptAsker, Vault, VaultSecret};
use s1post_script::VaultCall;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{Ran, after, before, collection, config, item, options, run_with};

const VALUE: &str = "s3cr3t+/giá trị";

#[derive(Debug, Default)]
struct FakeVault {
    items: Mutex<BTreeMap<String, VaultSecret>>,
    asked: Mutex<Vec<String>>,
    /// Scripts are not allowed to read.
    denies: bool,
    /// The user refuses to unlock the vault.
    locked: bool,
}

impl FakeVault {
    fn with(name: &str, value: &str, hosts: &[&str]) -> Self {
        let vault = Self::default();
        vault.put(name, value, hosts);
        vault
    }

    fn put(&self, name: &str, value: &str, hosts: &[&str]) {
        let secret = VaultSecret {
            name: name.into(),
            value: value.into(),
            hosts: hosts
                .iter()
                .map(|host| HostRule::parse(host).unwrap())
                .collect(),
        };
        self.items.lock().unwrap().insert(name.into(), secret);
    }
}

#[async_trait]
impl Vault for FakeVault {
    async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String> {
        self.asked.lock().unwrap().push(name.into());
        if self.locked {
            return Err("the vault is locked".into());
        }
        Ok(self.items.lock().unwrap().get(name.trim()).cloned())
    }

    async fn script(
        &self,
        asker: &ScriptAsker,
        call: VaultCall,
    ) -> Result<Option<VaultSecret>, String> {
        assert!(asker.source.contains("pm.vault"));
        if self.denies {
            return Err("you declined".into());
        }
        let mut items = self.items.lock().unwrap();
        Ok(match call {
            VaultCall::Get { key } => items.get(&key).cloned(),
            VaultCall::Set { key, value } => {
                let old = items.get(&key).map(|old| old.hosts.clone());
                let secret = VaultSecret {
                    name: key.clone(),
                    value,
                    hosts: old.unwrap_or_default(),
                };
                items.insert(key, secret.clone());
                Some(secret)
            }
            VaultCall::Unset { key } => {
                items.remove(&key);
                None
            }
        })
    }
}

async fn run(server: &Server, vault: &Arc<FakeVault>, items: &[Value]) -> Ran {
    let options = RunOptions {
        vault: Some(vault.clone()),
        ..options(server)
    };
    run_with(config(), collection(items), options).await
}

/// `127.0.0.1` and `localhost` are one server but two hosts by name.
fn elsewhere(server: &Server, path: &str) -> String {
    server.url(path).replace("127.0.0.1", "localhost")
}

fn failure(ran: &Ran) -> String {
    match &ran.reports()[0].outcome {
        ItemOutcome::Failed(error) => error.to_string(),
        ItemOutcome::NotSent(reason) => reason.clone(),
        other => format!("{other:?}").chars().take(8).collect(),
    }
}

#[tokio::test]
async fn a_value_is_placed_in_every_part_of_a_request() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", VALUE, &["127.0.0.1"]));
    vault.put("tên có dấu 🔑", "mã-thứ-hai", &[]);
    let ran = run(&server, &vault, &[item(
        "A",
        json!({
            "method": "POST", "url": "{{base}}/a?k={{vault:token}}",
            "header": [
                {"key": "X-Key", "value": "{{vault:token}}"},
                {"key": "X-Off", "value": "{{vault:khong-dung}}", "disabled": true},
            ],
            "body": {"mode": "raw", "raw": "{\"k\": \"{{vault:tên có dấu 🔑}}\"}"},
            "auth": {"type": "basic", "basic": [
                {"key": "username", "value": "an"}, {"key": "password", "value": "{{gián tiếp}}"},
            ]},
        }),
        json!([before("pm.variables.set('gián tiếp', '{{vault:token}}')")]),
    )])
    .await;
    assert_eq!(failure(&ran), "Answered");
    let sent = &server.requests()[0];
    // The test server decodes headers as UTF-8 or Latin-1 depending on the text, so compare the ASCII part.
    assert!(sent.header("X-Key").unwrap().starts_with("s3cr3t+/gi"));
    assert!(sent.target().contains("k=s3cr3t"));
    assert_eq!(sent.text(), "{\"k\": \"mã-thứ-hai\"}");
    assert_eq!(
        sent.header("Authorization").unwrap(),
        "Basic YW46czNjcjN0Ky9nacOhIHRy4buL"
    );
    assert_eq!(*vault.asked.lock().unwrap(), ["token", "tên có dấu 🔑"]);
}

#[tokio::test]
async fn a_value_is_not_sent_to_a_host_that_is_not_listed() {
    let server = Server::start();
    let parts = [
        json!({"header": [{"key": "X-Key", "value": "{{vault:token}}"}]}),
        json!({"url": "{{base}}/a?k={{vault:token}}"}),
        json!({"method": "POST", "body": {"mode": "raw", "raw": "{{vault:token}}"}}),
        json!({"auth": {"type": "bearer", "bearer": [{"key": "token", "value": "{{vault:token}}"}]}}),
        // The signing key never goes on the network, but its signature does.
        json!({"auth": {"type": "awsv4", "awsv4": [
            {"key": "accessKey", "value": "a"}, {"key": "secretKey", "value": "{{vault:token}}"},
            {"key": "region", "value": "r"}, {"key": "service", "value": "s"},
        ]}}),
    ];
    // A three-character value cannot be found by text, so where it sits must be remembered, even when the
    // name in the template has stray spaces.
    for (value, place) in [
        (VALUE, "{{vault:token}}"),
        ("abc", "{{vault:token}}"),
        ("abc", "{{vault: token}}"),
    ] {
        for part in &parts {
            let part = part.to_string().replace("{{vault:token}}", place);
            let part: Value = serde_json::from_str(&part).unwrap();
            let mut request = json!({"method": "GET", "url": "{{base}}/a"});
            for (key, value) in part.as_object().unwrap() {
                request[key] = value.clone();
            }
            let vault = Arc::new(FakeVault::with("token", value, &["api.vi-du.vn"]));
            let ran = run(&server, &vault, &[item("A", request, json!([]))]).await;
            let host = server.host();
            assert_eq!(
                failure(&ran),
                format!(
                    "\"token\" from the vault may not be sent to {host}, so the request was not sent"
                )
            );
        }
    }
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_redirect_to_another_host_does_not_carry_the_value() {
    let server = Server::start();
    server.reply(
        "/r",
        Reply::new(302).header("Location", elsewhere(&server, "/kia")),
    );
    let vault = Arc::new(FakeVault::with("token", "abc", &["127.0.0.1"]));
    vault.put("tự do", "được-đi-khắp-nơi", &[]);
    let ran = run(&server, &vault, &[item(
        "A",
        json!({
            "method": "GET", "url": "{{base}}/r?k={{vault:token}}",
            "header": [
                {"key": "X-Key", "value": "{{vault:token}}"}, {"key": "X-Other", "value": "{{vault:tự do}}"},
            ],
            "auth": {"type": "apikey", "apikey": [
                {"key": "key", "value": "X-Api"}, {"key": "value", "value": "{{vault:token}}"},
            ]},
        }),
        json!([]),
    )])
    .await;
    // The path has parameters, so it misses the test server's reply table.
    assert_eq!(failure(&ran), "Answered");
    let requests = server.requests();
    let first = &requests[0];
    assert_eq!(
        (first.header("X-Key"), first.header("X-Api")),
        (Some("abc"), Some("abc"))
    );
    if let Some(second) = requests.get(1) {
        for name in ["X-Key", "X-Api", "Referer"] {
            assert_eq!(second.header(name), None, "{name}");
        }
        assert!(second.header("X-Other").is_some());
        assert!(ran.warnings().join("\n").contains("was not sent along"));
    } else {
        panic!("the test server must redirect: {:?}", ran.warnings());
    }
}

#[tokio::test]
async fn a_body_or_an_address_with_the_value_stops_at_the_redirect() {
    let server = Server::start();
    let post = |raw: &str| json!({"method": "POST", "url": "{{base}}/r", "body": {"mode": "raw", "raw": raw}});
    server.reply(
        "/r",
        Reply::new(307).header("Location", elsewhere(&server, "/kia")),
    );
    let vault = Arc::new(FakeVault::with("token", "dài-đủ-để-tìm", &["127.0.0.1"]));
    let ran = run(
        &server,
        &vault,
        &[item("A", post("{{vault:token}}"), json!([]))],
    )
    .await;
    assert!(failure(&ran).starts_with("the server redirected to localhost:"));
    assert_eq!(server.requests().len(), 1);

    // A trusted server copies the value into Location.
    let server = Server::start();
    server.reply(
        "/r",
        Reply::new(302).header(
            "Location",
            elsewhere(
                &server,
                "/kia?k=d%C3%A0i-%C4%91%E1%BB%A7-%C4%91%E1%BB%83-t%C3%ACm",
            ),
        ),
    );
    let ran = run(
        &server,
        &vault,
        &[item("A", post("{{vault:token}}"), json!([]))],
    )
    .await;
    assert!(failure(&ran).starts_with("the server redirected to localhost:"));
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_script_cannot_send_the_value_elsewhere() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", VALUE, &["api.vi-du.vn"]));
    let send = |what: &str| {
        format!(
            "const v = await pm.vault.get('token');
             pm.collectionVariables.set('chép', v);
             pm.sendRequest({what}, (error) => pm.test('gửi', () => {{ if (error) throw error; }}));"
        )
    };
    let base = server.url("");
    for (sent, what) in [
        format!("{{url: '{base}/x', header: {{'X-Key': v}}}}"),
        format!("'{base}/x?k=' + encodeURIComponent(v)"),
        format!("{{url: '{base}/x', method: 'POST', body: {{mode: 'raw', raw: JSON.stringify({{v}})}}}}"),
        format!("{{url: '{base}/x', header: {{'X-Key': btoa(unescape(encodeURIComponent('an:' + v)))}}}}"),
    ]
    .iter()
    .enumerate()
    {
        let ran = run(&server, &vault, &[support::scripted("A", "/a", &[before(&send(what))])]).await;
        assert_eq!(ran.tests(), ["-gửi"], "{what}");
        assert_eq!(server.requests().len(), sent + 1, "{what}");
        assert!(!server.trail().contains("/x"));
    }
    // A variable a script copied the value into cannot carry it away in a later request either.
    let ran = run(
        &server,
        &vault,
        &[
            support::scripted(
                "A",
                "/a",
                &[after(
                    "pm.collectionVariables.set('chép', await pm.vault.get('token'))",
                )],
            ),
            item(
                "B",
                json!({"method": "GET", "url": "{{base}}/b?k={{chép}}"}),
                json!([]),
            ),
        ],
    )
    .await;
    let last = ran.reports()[1].error().unwrap();
    assert!(last.contains("may not be sent to"), "{last}");
}

#[tokio::test]
async fn a_script_sees_only_what_it_was_given() {
    let server = Server::start();
    let request = json!({
        "method": "GET", "url": "{{base}}/a?k={{vault:token}}",
        "header": [{"key": "X-Key", "value": "{{vault:token}}"}],
    });
    let read = "console.log(pm.request.headers.get('X-Key'), pm.request.url.toString(),
                pm.variables.replaceIn('{{vault:token}}'))";
    let vault = Arc::new(FakeVault::with("token", "chỉ-người-dùng", &[]));
    let ran = run(
        &server,
        &vault,
        &[item("A", request, json!([before(read), after(read)]))],
    )
    .await;
    let console = ran.console().join("\n");
    assert!(
        !console.contains("chỉ-người-dùng") && !console.contains("ch%E1"),
        "{console}"
    );
    assert!(
        console.contains("{{vault:token}}") && console.contains("****"),
        "{console}"
    );
}

#[tokio::test]
async fn a_denied_script_gets_a_clear_error() {
    let server = Server::start();
    let vault = Arc::new(FakeVault {
        denies: true,
        ..FakeVault::with("token", VALUE, &[])
    });
    let script = "pm.test('két', async () => { await pm.vault.get('token'); });";
    let ran = run(
        &server,
        &vault,
        &[support::scripted("A", "/a", &[after(script)])],
    )
    .await;
    assert_eq!(ran.tests(), ["-két"]);
    assert_eq!(ran.reports()[0].failed_tests().count(), 1);
}

#[tokio::test]
async fn a_new_value_from_a_script_keeps_the_limits_of_the_item() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::with("token", VALUE, &["api.vi-du.vn"]));
    let script = "await pm.vault.set('token', 'giá-trị-đổi-mới');
        pm.variables.set('x', 'giá-trị-đổi-mới');";
    let request =
        json!({"method": "GET", "url": "{{base}}/a", "header": [{"key": "X", "value": "{{x}}"}]});
    let ran = run(
        &server,
        &vault,
        &[item("A", request, json!([before(script)]))],
    )
    .await;
    assert!(failure(&ran).contains("may not be sent to"));
}

#[tokio::test]
async fn a_locked_vault_stops_only_requests_that_need_it() {
    let server = Server::start();
    let vault = Arc::new(FakeVault {
        locked: true,
        ..FakeVault::with("token", VALUE, &[])
    });
    let secret = |value: &str| json!([{"key": "clientSecret", "value": value}, {"key": "accessToken", "value": "t"}]);
    let ran = run(
        &server,
        &vault,
        &[
            item(
                "A",
                json!({"method": "GET", "url": "{{base}}/a?k={{vault:token}}"}),
                json!([]),
            ),
            item(
                "B",
                json!({"method": "GET", "url": "{{base}}/b", "auth": {
                    "type": "oauth2", "oauth2": secret("{{vault:token}}"),
                }}),
                json!([]),
            ),
        ],
    )
    .await;
    assert_eq!(failure(&ran), "the vault is locked");
    assert_eq!(server.trail(), "/b");
}

#[tokio::test]
async fn a_missing_item_is_named() {
    let server = Server::start();
    let vault = Arc::new(FakeVault::default());
    let ran = run(&server, &vault, &[item(
        "A",
        json!({"method": "GET", "url": "{{base}}/a", "header": [{"key": "X", "value": "{{vault:lạ}}{{khác}}"}]}),
        json!([]),
    )])
    .await;
    let warnings = ran.warnings().join("\n");
    assert!(
        warnings.contains("undeclared variables: khác"),
        "{warnings}"
    );
    assert!(
        warnings.contains("no usable vault item for: vault:lạ"),
        "{warnings}"
    );
}
