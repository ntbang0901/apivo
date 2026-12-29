use std::{sync::Arc, time::Duration};

use apivo_local::FileKey;
use apivo_socket::{Handshake, stream};
use apivo_store::Doc;
use apivo_testkit::socket::SocketServer;
use futures_util::StreamExt;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::Notify;

use super::{Opened, open};
use crate::{
    App, Options, Shell,
    ctx::Ctx,
    domain::{
        asks::Replies,
        request::{Place, plan::Plan, recorder::Recorder, report::SendReport, report::SendState},
    },
};

struct Bench {
    ctx: Ctx,
    workspace: String,
    _dir: TempDir,
}

impl Bench {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("may-nay");
        let app = App::start(Options {
            key: Arc::new(FileKey(data_dir.join("key"))),
            data_dir,
            shell: Shell::Off,
            program: None,
            bin_dirs: vec![],
        })
        .unwrap();
        let params = json!({ "path": dir.path().join("kho"), "name": "Kho" });
        let info = app.call(None, "workspace.create", params).await.unwrap();
        let workspace = info["id"].as_str().unwrap().to_owned();
        let ctx = Ctx {
            monitor: None,
            agent: None,
            space: app.space(&workspace),
            app,
        };
        Self {
            ctx,
            workspace,
            _dir: dir,
        }
    }

    async fn call(&self, method: &str, params: Value) -> Value {
        let result = self
            .ctx
            .app
            .call(Some(&self.workspace), method, params)
            .await;
        result.unwrap_or_else(|error| panic!("{method}: {}", error.message))
    }

    async fn open(&self, doc: Value, parent: Option<&str>) -> Result<Opened, SendReport> {
        let doc: Doc = serde_json::from_value(doc).unwrap();
        let place = Place {
            parent: parent.map(str::to_owned),
            ..Place::default()
        };
        let plan = Plan::of(&self.ctx, doc, &place).await.unwrap();
        let handshake = Handshake::new(vec!["gia.v2".into()]);
        open(
            &self.ctx,
            &plan,
            recorder(&self.ctx, &plan),
            &Replies::default(),
            &handshake,
            None,
            vec![],
            &Notify::new(),
        )
        .await
    }
}

fn recorder(ctx: &Ctx, plan: &Plan) -> Arc<Recorder> {
    Arc::new(Recorder::new(ctx.clone(), None, plan))
}

fn socket(url: String) -> Value {
    json!({ "kind": "websocket", "name": "Giá", "url": url })
}

fn refused(result: Result<Opened, SendReport>) -> SendReport {
    match result {
        Ok(opened) => panic!("should not have opened: {}", opened.url),
        Err(report) => report,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_handshake_carries_what_a_request_would() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let shop = json!({
        "kind": "collection",
        "name": "Cửa hàng",
        "variables": [{ "name": "may", "value": server.address().to_string() }],
        "auth": { "type": "bearer", "token": "thu-token" },
    });
    let params = json!({ "doc": shop, "place": {} });
    let shop = bench.call("item.create", params).await;
    let mut doc = socket("ws://{{may}}/headers".into());
    doc["headers"] = json!([
        { "name": "Origin", "value": "http://{{may}}" },
        { "name": "Connection", "value": "close" },
    ]);

    let opened = bench.open(doc, shop["id"].as_str()).await.ok().unwrap();
    let address = server.address().to_string();
    assert_eq!(opened.url.to_string(), format!("http://{address}/headers"));
    assert_eq!(opened.report.response.as_ref().unwrap().status, 101);
    assert_eq!(opened.protocol, None);

    let mut talk = stream(opened.io, 0).await;
    let told = talk.next().await.unwrap().unwrap().into_text().unwrap();
    let told: Value = serde_json::from_str(&told).unwrap();
    let headers = told["headers"].to_string().to_lowercase();
    for sent in [
        "bearer thu-token",
        &format!("http://{address}"),
        "gia.v2",
        r#"["connection","upgrade"]"#,
    ] {
        assert!(headers.contains(sent), "{sent}: {headers}");
    }
    assert!(!headers.contains("close"), "{headers}");
}

#[tokio::test(flavor = "multi_thread")]
async fn redirects_and_digest_work_as_they_do_for_a_request() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let moved = bench.open(socket(server.url("/redirect")), None).await;
    let moved = moved.ok().unwrap();
    assert_eq!(moved.url.path, "/echo");
    assert_eq!(moved.report.hops.len(), 2);

    let mut doc = socket(server.url("/digest"));
    doc["auth"] = json!({ "type": "digest", "username": "an", "password": "{{mk}}" });
    let opened = bench.open(doc, None).await.ok().unwrap();
    assert_eq!(opened.report.hops.len(), 2);
    let last = server.requests().pop().unwrap();
    assert!(last.header("Authorization").unwrap().starts_with("Digest "));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_does_not_open_says_why() {
    let server = SocketServer::start();
    let bench = Bench::new().await;

    let report = refused(bench.open(socket(server.url("/403")), None).await);
    assert_eq!(report.state, SendState::Failed);
    let why = report.error.unwrap().message;
    assert!(
        why.contains("Authorization") && why.contains("Origin"),
        "{why}"
    );
    assert_eq!(report.response.unwrap().status, 403);
    let kept = bench.ctx.app.responses().get(&report.id).unwrap();
    assert_eq!(kept.body, "không được vào".as_bytes());

    let report = refused(bench.open(socket(server.url("/wrong-accept")), None).await);
    assert_eq!(report.state, SendState::Failed);
    let why = report.error.unwrap().message;
    assert!(why.contains("Sec-WebSocket-Accept"), "{why}");

    let mut doc = socket(server.url("/silent"));
    doc["settings"] = json!({ "timeoutMs": 200 });
    let report = refused(bench.open(doc, None).await);
    assert_eq!(report.error.unwrap().code, "ESOCKETTIMEDOUT");
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_gives_up_the_handshake() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let doc: Doc = serde_json::from_value(socket(server.url("/silent"))).unwrap();
    let plan = Plan::of(&bench.ctx, doc, &Place::default()).await.unwrap();
    let stop = Notify::new();
    let handshake = Handshake::new(vec![]);
    let replies = Replies::default();
    let opening = open(
        &bench.ctx,
        &plan,
        recorder(&bench.ctx, &plan),
        &replies,
        &handshake,
        None,
        vec![],
        &stop,
    );
    let later = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop.notify_one();
    };
    let (result, ()) = tokio::join!(opening, later);
    assert_eq!(refused(result).state, SendState::Cancelled);
}
