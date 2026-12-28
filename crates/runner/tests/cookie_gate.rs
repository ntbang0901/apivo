//! A script may only read by itself the cookies of the request's host; other hosts need permission.

mod support;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use s1post_runner::{CookieGate, RunOptions, ScriptAsker};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{after, collection, config, options, run_with, scripted};

/// Allows exactly the hosts in `yes`, and remembers what was asked.
#[derive(Debug, Default)]
struct Gate {
    yes: Vec<&'static str>,
    asked: Mutex<Vec<String>>,
}

#[async_trait]
impl CookieGate for Gate {
    fn allows(&self, _: &ScriptAsker, _: &str) -> bool {
        false
    }

    async fn ask(&self, asker: &ScriptAsker, host: &str) -> bool {
        let asked = format!("{} {host}", asker.owner);
        self.asked.lock().unwrap().push(asked);
        self.yes.contains(&host)
    }
}

/// `127.0.0.1` is the request's host; `localhost` is the same server but another host.
fn elsewhere(server: &Server) -> String {
    server.url("").replace("127.0.0.1", "localhost")
}

async fn run(server: &Server, script: &str, gate: Option<Arc<Gate>>) -> Vec<String> {
    let items = [scripted("Đơn hàng", "/don", &[after(script)])];
    let gate = gate.map(|gate| gate as Arc<dyn CookieGate>);
    let options = RunOptions {
        cookie_gate: gate,
        ..options(server)
    };
    let ran = run_with(config(), collection(&items), options).await;
    assert_eq!(ran.script_errors(), Vec::<String>::new());
    ran.console()
}

fn reading(server: &Server) -> String {
    let other = elsewhere(server);
    let own = server.url("/");
    format!(
        "const jar = pm.cookies.jar();
const say = (label) => (error, found) => console.log(label, error ? error.message : found);
jar.set('{other}/', 'phien=bi-mat', () => {{
  jar.get('{other}/', 'phien', say('khác'));
  jar.getAll('{other}/', (error, found) => console.log('cả', error ? 'bị chặn' : found.count()));
}});
jar.set('{own}', 'gio=3', () => jar.get('{own}', 'gio', say('mình')));
jar.get('{other}/', 'khong_co', say('trống'));"
    )
}

#[tokio::test]
async fn a_cookie_of_another_host_is_read_only_after_permission() {
    let server = Server::start();
    let gate = Arc::new(Gate::default());
    let mut said = run(&server, &reading(&server), Some(gate.clone())).await;
    said.sort();
    let refused = "the script of \"Đơn hàng\" is not allowed to read cookies of localhost";
    assert_eq!(
        said,
        ["cả bị chặn", &format!("khác {refused}"), "mình 3", "trống "]
    );
    assert_eq!(
        *gate.asked.lock().unwrap(),
        ["Đơn hàng localhost", "Đơn hàng localhost"]
    );

    let allowed = Arc::new(Gate {
        yes: vec!["localhost"],
        ..Gate::default()
    });
    let mut said = run(&server, &reading(&server), Some(allowed)).await;
    said.sort();
    assert_eq!(said, ["cả 1", "khác bi-mat", "mình 3", "trống "]);
}

#[tokio::test]
async fn without_a_gate_scripts_read_every_cookie_like_newman() {
    let server = Server::start();
    let mut said = run(&server, &reading(&server), None).await;
    said.sort();
    assert_eq!(said, ["cả 1", "khác bi-mat", "mình 3", "trống "]);
}

#[tokio::test]
async fn a_reply_from_another_host_shows_only_the_cookies_it_just_set() {
    let server = Server::start();
    let set = Reply::new(200).header("Set-Cookie", "moi=1; Path=/");
    server.reply("/dang-nhap", set);
    let other = elsewhere(&server);
    let script = format!(
        "pm.cookies.jar().set('{other}/', 'phien=bi-mat', () => {{
  pm.sendRequest('{other}/dang-nhap', (error, response, {{ cookies }}) => {{
    console.log(cookies.map((cookie) => cookie.name).join(' '));
  }});
}});"
    );
    let gate = Arc::new(Gate::default());
    assert_eq!(run(&server, &script, Some(gate.clone())).await, ["moi"]);
    assert!(gate.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_script_that_points_a_variable_elsewhere_is_still_asked() {
    let server = Server::start();
    let other = elsewhere(&server);
    let script = format!(
        "pm.environment.set('base', '{other}');
const jar = pm.cookies.jar();
jar.set(pm.environment.get('base'), 'phien=bi-mat', () => {{
  jar.get(pm.environment.get('base'), 'phien', (error) => console.log(error && 'bị chặn'));
}});"
    );
    let gate = Arc::new(Gate::default());
    assert_eq!(run(&server, &script, Some(gate)).await, ["bị chặn"]);
    let trail: Value = json!(server.trail());
    assert_eq!(trail, "/don");
}
