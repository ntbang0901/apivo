use std::sync::Arc;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, Response, StatusCode, header},
};
use s1post_bridge::{Bridge, new_token, router};
use s1post_local::FileKey;
use s1post_service::{App, Options, Shell};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

const TOKEN: &str = "test-token";

struct Bench {
    router: Router,
    app: App,
    dir: TempDir,
}

fn bench() -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let data_dir = dir.path().join("data");
    let app = App::start(Options {
        key: Arc::new(FileKey(data_dir.join("key"))),
        data_dir,
        shell: Shell::Off,
        program: None,
        bin_dirs: vec![],
    })
    .unwrap();
    let dist = dir.path().join("dist");
    std::fs::create_dir(&dist).unwrap();
    std::fs::write(dist.join("index.html"), "<title>s1post</title>").unwrap();
    let router = router(Bridge {
        app: app.clone(),
        token: TOKEN.into(),
        dist: Some(dist),
    });
    Bench { router, app, dir }
}

impl Bench {
    async fn ask(&self, request: Request<Body>) -> Response<Body> {
        self.router.clone().oneshot(request).await.unwrap()
    }

    async fn rpc(&self, workspace: Value, method: &str, params: Value) -> Value {
        let body = json!({ "workspace": workspace, "method": method, "params": params });
        let request = Request::post("/rpc")
            .header("host", "127.0.0.1:1")
            .header("authorization", format!("Bearer {TOKEN}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let reply = self.ask(request).await;
        assert_eq!(reply.status(), StatusCode::OK);
        serde_json::from_str(&text(reply).await).unwrap()
    }

    async fn workspace(&self) -> Value {
        let params = json!({ "path": self.dir.path().join("space"), "name": "Space" });
        self.rpc(Value::Null, "workspace.create", params).await["ok"]["id"].clone()
    }
}

async fn text(reply: Response<Body>) -> String {
    let bytes = to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn get(path: &str, host: &str) -> Request<Body> {
    Request::get(path)
        .header("host", host)
        .body(Body::empty())
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_returns_either_a_result_or_an_error() {
    let bench = bench();
    let id = bench.workspace().await;
    let info = bench.rpc(id, "workspace.info", Value::Null).await;
    assert_eq!(info["ok"]["name"], "Space");
    let lost = bench.rpc(Value::Null, "workspace.info", Value::Null).await;
    assert_eq!(lost["error"]["code"], "noWorkspace");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_given_without_the_token() {
    let bench = bench();
    for path in [
        "/events",
        "/blob/response/x",
        "/events?token=wrong",
        "/events?token=",
    ] {
        let reply = bench.ask(get(path, "127.0.0.1:1")).await;
        assert_eq!(reply.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
    let request = Request::post("/rpc")
        .header("host", "127.0.0.1:1")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"method":"app.info"}"#))
        .unwrap();
    assert_eq!(bench.ask(request).await.status(), StatusCode::UNAUTHORIZED);
}

/// A visualizer page can read its own address, so that address must not require the token.
#[tokio::test(flavor = "multi_thread")]
async fn a_visualizer_page_is_the_only_thing_served_without_the_token() {
    let bench = bench();
    let theme = json!({
        "dark": false, "background": "#fff", "surface": "#eee", "text": "#000",
        "border": "#ccc", "accent": "#06f",
    });
    let words = json!({
        "title": "Page", "error": "Error", "blocked": "Blocked", "blockedWhy": "why",
        "broken": "Broken", "line": "Line",
    });
    let params = json!({
        "template": "<p>{{a}}</p>", "data": { "a": 1 }, "options": null,
        "theme": theme, "language": "en", "words": words,
    });
    let built = bench.rpc(Value::Null, "visualizer.page", params).await;
    let name = built["ok"]["name"].as_str().unwrap().to_owned();

    let reply = bench
        .ask(get(&format!("/blob/{name}"), "127.0.0.1:1"))
        .await;
    assert_eq!(reply.status(), StatusCode::OK);
    let policy = reply.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(policy.starts_with("sandbox allow-scripts;"), "{policy}");
    assert!(text(reply).await.contains("s1postRender()"));

    for path in [
        "/blob/visualizer/missing",
        "/blob/visualizer/..%2Fresponse%2Fx",
        "/blob/visualizer/%2e%2e/response/x",
    ] {
        let reply = bench.ask(get(path, "127.0.0.1:1")).await;
        assert_eq!(reply.status(), StatusCode::NOT_FOUND, "{path}");
    }
    let foreign = bench.ask(get(&format!("/blob/{name}"), "evil.test")).await;
    assert_eq!(foreign.status(), StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_foreign_name_pointing_here_is_refused() {
    let bench = bench();
    for host in ["evil.test", "evil.test:80", "127.0.0.1.evil.test"] {
        let reply = bench
            .ask(get(&format!("/events?token={TOKEN}"), host))
            .await;
        assert_eq!(reply.status(), StatusCode::FORBIDDEN, "{host}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_is_served_with_a_strict_policy() {
    let bench = bench();
    let reply = bench.ask(get("/", "localhost:1")).await;
    assert_eq!(reply.status(), StatusCode::OK);
    let policy = reply.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap();
    assert!(policy.contains("script-src 'self'"));
    assert_eq!(text(reply).await, "<title>s1post</title>");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_body_is_served_as_untrusted_content() {
    let server = Server::start();
    // Non-ASCII on purpose: the body has to come back unchanged.
    let page = Reply::new(200)
        .header("Content-Type", "text/html")
        .body("<b>chào</b>");
    server.reply("/page", page);
    let bench = bench();
    let id = bench.workspace().await;
    let doc = json!({ "name": "Page", "method": "GET", "url": server.url("/page") });
    let params = json!({ "send": "1", "request": { "doc": doc } });
    let report = bench.rpc(id, "request.send", params).await;
    let path = format!(
        "/blob/response/{}?token={TOKEN}",
        report["ok"]["id"].as_str().unwrap()
    );
    let reply = bench.ask(get(&path, "127.0.0.1:1")).await;
    assert_eq!(reply.headers()[header::CONTENT_TYPE], "text/html");
    let policy = reply.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap();
    assert!(policy.starts_with("sandbox"), "{policy}");
    assert_eq!(text(reply).await, "<b>chào</b>");
}

#[tokio::test(flavor = "multi_thread")]
async fn events_arrive_one_per_line() {
    let bench = bench();
    let id = bench.workspace().await;
    let path = format!("/events?token={TOKEN}");
    let reply = bench.ask(get(&path, "127.0.0.1:1")).await;
    let doc = json!({ "kind": "collection", "name": "Shop" });
    let created = bench
        .rpc(
            id.clone(),
            "item.create",
            json!({ "doc": doc, "place": {} }),
        )
        .await;
    // Stopping the app ends the event stream, which lets it be read to the end.
    let Bench { router, app, dir } = bench;
    drop((router, app));
    let text = text(reply).await;
    let events: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events[0]["workspace"], id);
    assert_eq!(events[0]["event"]["type"], "itemsChanged");
    assert_eq!(events[0]["event"]["added"], json!([created["ok"]["id"]]));
    drop(dir);
}

#[test]
fn every_start_has_its_own_token() {
    let token = new_token().unwrap();
    assert_eq!(token.len(), 64);
    assert_ne!(token, new_token().unwrap());
}
