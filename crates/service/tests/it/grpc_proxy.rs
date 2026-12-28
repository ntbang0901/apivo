//! A gRPC call goes through the proxy of its collection.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use s1post_testkit::grpc::GrpcServer;
use serde_json::{Value, json};

use crate::support::{Bench, leaks::assert_nowhere};

/// A proxy that only knows `CONNECT`, keeping the head of each request.
fn proxy() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let heads = seen.clone();
    thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let heads = heads.clone();
            thread::spawn(move || tunnel(client, &heads));
        }
    });
    (address, seen)
}

fn tunnel(mut client: TcpStream, heads: &Mutex<Vec<String>>) {
    let mut head = vec![];
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") && client.read_exact(&mut byte).is_ok() {
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let target = head.split(' ').nth(1).unwrap_or_default().to_owned();
    heads.lock().unwrap().push(head);
    let Ok(mut server) = TcpStream::connect(&target) else {
        return;
    };
    if client.write_all(b"HTTP/1.1 200 OK\r\n\r\n").is_err() {
        return;
    }
    let (Ok(mut from), Ok(mut to)) = (client.try_clone(), server.try_clone()) else {
        return;
    };
    thread::spawn(move || std::io::copy(&mut from, &mut to));
    let _ = std::io::copy(&mut server, &mut client);
}

async fn collection(bench: &Bench, proxy: Value) -> String {
    let shop = json!({ "kind": "collection", "name": "Cửa hàng", "settings": { "proxy": proxy } });
    bench.add(None, shop).await
}

fn request(server: &GrpcServer, parent: &str) -> Value {
    json!({
        "parent": parent,
        "doc": {
            "name": "Đơn",
            "url": server.url(),
            "method": "shop.v1.Orders/Echo",
            "messages": [{ "text": "{}" }],
        },
    })
}

async fn call(bench: &Bench, request: Value) -> Value {
    let params = json!({ "send": "goi", "log": "goi", "request": request });
    bench.call("grpc.call", params).await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_method_list_and_the_call_go_through_the_proxy_of_the_collection() {
    const VALUE: &str = "gia-tri-rat-kin-9f3a";
    let server = GrpcServer::start();
    let (address, seen) = proxy();
    let bench = Bench::new().await;
    let item = json!({ "name": "proxy", "value": VALUE, "domains": [] });
    bench.call("vault.add", item).await;
    let own = json!({
        "mode": "custom", "url": address, "username": "an", "password": "{{vault:proxy}}",
    });
    let request = request(&server, &collection(&bench, own).await);

    let asking = json!({ "request": request, "ask": true });
    let listed = bench.call("grpc.definition", asking).await;
    assert_ne!(listed["services"], json!([]), "{listed}");
    assert_eq!(seen.lock().unwrap().len(), 1);

    let report = call(&bench, request).await;
    assert_eq!(report["grpc"]["code"], 0, "{report}");
    let login = BASE64_STANDARD.encode(format!("an:{VALUE}"));
    let heads = seen.lock().unwrap().clone();
    for head in &heads {
        assert!(
            head.contains(&format!("CONNECT {} ", server.host())),
            "{head}"
        );
        assert!(head.contains(&login), "{head}");
    }
    let connection = &report["hops"][0]["connection"];
    assert!(
        connection
            .to_string()
            .contains(address.trim_start_matches("http://")),
        "{connection}"
    );
    let console = bench.call("console.list", json!({})).await;
    for (shown, place) in [(&report, "kết quả"), (&console, "console")] {
        assert_nowhere(shown.to_string().as_bytes(), VALUE, place);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_that_cannot_be_read_stops_the_call() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let own = json!({ "mode": "custom", "url": "{{chưa-có}}" });
    let request = request(&server, &collection(&bench, own).await);
    let report = call(&bench, request).await;
    assert_eq!(report["state"], "notSent", "{report}");
    let why = report["error"]["message"].as_str().unwrap();
    assert!(
        why.contains("proxy") && why.contains("{{chưa-có}}"),
        "{why}"
    );
    assert!(server.calls().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_in_the_proxy_are_asked_before_calling_and_before_sending() {
    let bench = Bench::new().await;
    let own = json!({ "mode": "custom", "url": "{{?Máy proxy}}" });
    let parent = collection(&bench, own).await;
    for kind in ["grpc", "request"] {
        let doc = json!({ "kind": kind, "name": "Đơn", "url": "127.0.0.1:1" });
        let outgoing = json!({ "parent": parent, "doc": doc });
        let asked = bench.call("request.questions", outgoing).await;
        assert_eq!(asked[0]["name"], "Máy proxy", "{kind}: {asked}");
    }
}
