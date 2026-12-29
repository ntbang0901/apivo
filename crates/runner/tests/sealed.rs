//! A script nobody has reviewed runs sealed: it sees no secret, and the request still gets one.

mod support;

use std::sync::Arc;

use apivo_core::{Scope, Variable, WireUrl};
use apivo_runner::{RunOptions, Seal};
use apivo_testkit::{Reply, Server};
use serde_json::json;
use support::{after, before, collection, config, options, run_with, scripted};

const SECRET: &str = "s3cr3t-Token-991";

/// Seals every script and lets them reach only addresses holding `127.0.0.1`.
#[derive(Debug)]
struct Every;

impl Seal for Every {
    fn covers(&self, _: &str) -> bool {
        true
    }

    fn lets(&self, method: &str, url: &WireUrl) -> bool {
        method == "GET" && url.host == "127.0.0.1"
    }
}

fn secrets(server: &Server) -> Scope {
    let mut token = Variable::new("token", SECRET);
    token.kind = Some("secret".into());
    Scope {
        id: Some("env".into()),
        values: vec![token, Variable::new("base", server.url(""))],
        ..Scope::default()
    }
}

fn sealed(server: &Server) -> RunOptions {
    RunOptions {
        environment: secrets(server),
        seal: Some(Arc::new(Every)),
        ..options(server)
    }
}

#[tokio::test]
async fn an_untouched_secret_is_still_sent_but_never_seen() {
    let server = Server::start();
    server.reply("/don", Reply::json(&json!({ "echo": SECRET })));
    let pre = "const t = pm.environment.get('token');
pm.request.headers.add({ key: 'X-Added', value: 'yes' });
console.log('pre', t.split('').join('-'), pm.variables.replaceIn('{{token}}'));
pm.environment.set('token', t);
pm.environment.set('seen', t);";
    let post = "console.log('post', pm.environment.get('token'), pm.response.text(),
  pm.request.headers.get('Authorization'), JSON.stringify(pm.environment.toObject()));";
    let mut item = scripted("Don", "/don", &[before(pre), after(post)]);
    item["request"]["header"] = json!([{ "key": "Authorization", "value": "Bearer {{token}}" }]);
    let ran = run_with(config(), collection(&[item]), sealed(&server)).await;
    assert_eq!(ran.script_errors(), Vec::<String>::new());
    let sent = &server.requests()[0];
    assert_eq!(
        sent.header("authorization"),
        Some(&*format!("Bearer {SECRET}"))
    );
    assert_eq!(sent.header("x-added"), Some("yes"));
    let said = ran.console().join("\n");
    let spelled = SECRET
        .chars()
        .map(String::from)
        .collect::<Vec<_>>()
        .join("-");
    assert!(!said.contains(SECRET) && !said.contains(&spelled), "{said}");
    assert!(said.contains("pre •-•-• •••"), "{said}");
    assert!(said.contains(r#""echo":"•••""#), "{said}");
}

#[tokio::test]
async fn a_sealed_script_sends_only_to_addresses_already_used() {
    let server = Server::start();
    let elsewhere = server.url("/steal").replace("127.0.0.1", "localhost");
    let redirect = Reply::new(302).header("Location", &elsewhere);
    server.reply("/bounce", redirect);
    let script = format!(
        "pm.sendRequest('{elsewhere}', (error) => console.log('direct', !!error));
pm.sendRequest('{}', (error) => console.log('redirect', !!error));
pm.sendRequest('{}', (error, response) => console.log('known', response.code));
pm.vault.get('key').then(() => console.log('open'), () => console.log('vault shut'));",
        server.url("/bounce"),
        server.url("/fine"),
    );
    let items = [scripted("Don", "/don", &[after(&script)])];
    let ran = run_with(config(), collection(&items), sealed(&server)).await;
    let mut said = ran.console();
    said.sort();
    assert_eq!(
        said,
        ["direct true", "known 200", "redirect true", "vault shut"]
    );
    let trail = server.trail();
    assert!(!trail.contains("/steal"), "{trail}");
}

#[tokio::test]
async fn a_sealed_script_cannot_move_an_address() {
    let server = Server::start();
    let script = "pm.environment.set('base', 'http://elsewhere.invalid');
pm.environment.set('gate', 'elsewhere.invalid');
pm.environment.set('note', 'kept');
console.log(pm.environment.get('note'));";
    let mut away = scripted("Xa", "/xa", &[]);
    away["protocolProfileBehavior"] =
        json!({ "apivoProxy": { "mode": "custom", "url": "http://{{gate}}" } });
    let items = [scripted("Don", "/don", &[after(script)]), away];
    let ran = run_with(config(), collection(&items), sealed(&server)).await;
    let environment = &ran.outcome.scopes.environment;
    assert_eq!(environment.get("base"), Some(&json!(server.url(""))));
    assert_eq!(environment.get("gate"), None);
    assert_eq!(environment.get("note"), Some(&json!("kept")));
}

#[tokio::test]
async fn a_sealed_script_cannot_change_data_through_its_request_or_another() {
    let server = Server::start();
    let elsewhere = server.url("/elsewhere").replace("127.0.0.1", "localhost");
    let change =
        "pm.request.method = 'DELETE'; pm.request.headers.add({ key: 'X-Kept', value: 'yes' });";
    let nested = "await pm.execution.runRequest('Tạo đơn').catch(() => {});";
    let direct = format!(
        "pm.sendRequest({{ url: '{}', method: 'DELETE' }}, () => {{}});",
        server.url("/don")
    );
    let jar = "pm.cookies.jar().set('http://other.test', 'a', 'b', (e) => console.log(e.message));";
    let mut post = scripted("Tạo đơn", "/tao", &[]);
    post["request"]["method"] = json!("POST");
    let moved = format!("pm.request.url = '{elsewhere}';");
    let items = [
        scripted("Đổi method", "/don", &[before(change)]),
        scripted("Đổi địa chỉ", "/don", &[before(&moved)]),
        scripted("Gọi", "/goi", &[after(nested)]),
        scripted("Gửi", "/gui", &[after(&direct)]),
        scripted("Cookie", "/cookie", &[after(jar)]),
        post,
    ];
    let ran = run_with(config(), collection(&items), sealed(&server)).await;
    let sent = server.requests();
    let count = |method: &str| sent.iter().filter(|one| one.method() == method).count();
    // The one POST is the run's own, not the one a script asked for.
    assert_eq!(
        (count("DELETE"), count("POST")),
        (0, 1),
        "{}",
        server.trail()
    );
    assert_eq!(sent[0].header("x-kept"), Some("yes"));
    assert!(!server.trail().contains("elsewhere"), "{}", server.trail());
    let warnings = ran.warnings().join("\n");
    assert_eq!(
        warnings.matches("change of method or address").count(),
        2,
        "{warnings}"
    );
    let said = ran.console().join("\n");
    assert!(
        said.contains("may only change cookies of the address"),
        "{said}"
    );
}

#[tokio::test]
async fn a_script_without_a_seal_reads_secrets_as_before() {
    let server = Server::start();
    let script = "console.log(pm.environment.get('token'));";
    let items = [scripted("Don", "/don", &[after(script)])];
    let open = RunOptions {
        environment: secrets(&server),
        ..options(&server)
    };
    let ran = run_with(config(), collection(&items), open).await;
    assert_eq!(ran.console(), [SECRET]);
}
