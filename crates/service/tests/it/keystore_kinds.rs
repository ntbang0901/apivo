//! Items from external stores in calls that are not HTTP requests.

use std::time::Duration;

use s1post_testkit::{Reply, Server, grpc::GrpcServer, socket::SocketServer};
use serde_json::{Value, json};

use crate::{
    keystore::{linked_vault, vault_server},
    support::{Bench, leaks::assert_nowhere},
};

const OLD: &str = "mat-khau-cu-5e5e";
const NEW: &str = "mat-khau-moi-6f6f";

/// Every external store line must be grouped with the send that needed it.
async fn assert_grouped(bench: &Bench, send: &str) {
    let console = bench.call("console.list", json!({})).await;
    let lines = console.as_array().unwrap().iter();
    let of_store: Vec<&Value> = lines
        .filter(|line| line["body"]["type"] == "keystore" && !line["body"]["item"].is_null())
        .collect();
    assert!(!of_store.is_empty(), "{console}");
    for line in of_store {
        assert_eq!(line["send"], send, "{console}");
    }
    for value in [OLD, NEW] {
        assert_nowhere(console.to_string().as_bytes(), value, "console");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grpc_call_sends_the_value_and_drops_it_once_refused() {
    let store_server = vault_server(&[OLD, NEW]);
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    bench.app.use_stale_after(Duration::ZERO);
    linked_vault(&bench, &store_server).await;
    let call = async |refuse: bool| {
        let doc = json!({
            "name": "Đơn", "url": server.url(), "method": "shop.v1.Orders/Echo",
            "messages": [{ "text": "{}" }],
            "metadata": [
                { "name": "x-khoa", "value": "{{vault:Khóa prod}}" },
                { "name": "x-refuse", "value": "16", "enabled": refuse },
            ],
        });
        let params = json!({ "send": "goi", "log": "goi", "request": { "doc": doc } });
        bench.call("grpc.call", params).await
    };
    let sent = || {
        let calls = server.calls();
        let last = calls.iter().rfind(|call| call.path.ends_with("Echo"));
        last.unwrap().header("x-khoa").unwrap().to_owned()
    };
    let answered = call(false).await;
    assert_eq!(answered["grpc"]["code"], 0, "{answered}");
    assert_eq!(answered["stale"], json!([]));
    assert_eq!(sent(), OLD);
    let refused = call(true).await;
    assert_eq!(refused["grpc"]["code"], 16, "{refused}");
    assert_eq!(refused["stale"][0]["name"], "Khóa prod", "{refused}");
    call(false).await;
    assert_eq!(sent(), NEW);
    assert_nowhere(answered.to_string().as_bytes(), OLD, "kết quả");
    assert_grouped(&bench, "goi").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_websocket_sends_the_value_and_drops_it_once_refused() {
    let store_server = vault_server(&[OLD, NEW]);
    let server = SocketServer::start();
    let gate = Server::start();
    gate.reply("/gia", Reply::new(401));
    let bench = Bench::new().await;
    bench.app.use_stale_after(Duration::ZERO);
    linked_vault(&bench, &store_server).await;
    let connect = async |url: String| {
        let headers = json!([{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }]);
        let doc = json!({ "kind": "websocket", "name": "Giá", "url": url, "headers": headers });
        let params = json!({ "session": "phien", "doc": doc, "place": {} });
        bench.call("socket.connect", params).await
    };
    assert_eq!(connect(server.url("/echo")).await["state"], "open");
    let refused = connect(gate.url("/gia").replace("http", "ws")).await;
    assert_eq!(gate.requests()[0].header("x-khoa"), Some(OLD));
    let stale = &refused["report"]["stale"];
    assert_eq!(stale[0]["name"], "Khóa prod", "{refused}");
    connect(server.url("/echo")).await;
    let requests = server.requests();
    assert_eq!(requests.last().unwrap().header("x-khoa"), Some(NEW));
    assert_grouped(&bench, "phien").await;
}
