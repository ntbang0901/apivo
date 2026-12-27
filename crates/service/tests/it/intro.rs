use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn address(bench: &Bench) -> String {
    let answer = bench.call("intro.sample", json!({})).await;
    answer["url"].as_str().unwrap().to_owned()
}

async fn body(bench: &Bench, url: String, method: &str, text: &str) -> Value {
    let mut request = request("thử", url);
    request["method"] = json!(method);
    request["body"] = json!({ "type": "json", "text": text });
    let report = bench.send(json!({ "doc": request })).await;
    assert_eq!(report["response"]["status"], 200, "{report}");
    let id = report["id"].as_str().unwrap();
    let blob = bench.app.blob(&format!("response/{id}")).unwrap();
    serde_json::from_slice(&blob.bytes).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_first_request_is_answered_on_this_machine() {
    let bench = Bench::new().await;
    let base = address(&bench).await;
    assert!(base.starts_with("http://127.0.0.1:"), "{base}");
    assert_eq!(address(&bench).await, base);

    let vietnamese = body(&bench, format!("{base}/xin-chao?ten=Bưởi"), "GET", "").await;
    assert_eq!(
        vietnamese["loiChao"],
        "Chào bạn! Đây là response đầu tiên của bạn."
    );
    assert_eq!(vietnamese["nhanDuoc"]["duongDan"], "/xin-chao");
    assert_eq!(vietnamese["nhanDuoc"]["thamSo"], "ten=B%C6%B0%E1%BB%9Fi");

    let english = body(&bench, format!("{base}/hello"), "POST", r#"{"a":1}"#).await;
    assert_eq!(english["message"], "Hello! This is your first response.");
    assert_eq!(english["received"]["method"], "POST");
    assert_eq!(english["received"]["body"], r#"{"a":1}"#);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_settings_file_neither_brings_nor_takes_the_introduction() {
    let bench = Bench::new().await;
    let seen = json!({ "step": 2, "done": true, "tourDue": false });
    let change = json!({ "change": { "intro": seen } });
    bench.call("settings.change", change).await;
    let path = bench.dir().join("cai-dat.json");
    let file = json!({ "s1post": "settings", "version": 1, "settings": {
        "zoom": 130, "intro": { "step": 0, "done": false, "tourDue": true },
    } });
    std::fs::write(&path, file.to_string()).unwrap();
    let read = bench.call("settings.read", json!({ "path": path })).await;
    assert_eq!(read["settings"]["zoom"], 130);
    assert_eq!(read["settings"]["intro"], seen);
    assert_eq!(read["skipped"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_port_of_last_time_is_taken_again_when_it_is_free() {
    let listen = || std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let free = listen().local_addr().unwrap().port();
    let bench = Bench::new().await;
    let answer = bench.call("intro.sample", json!({ "port": free })).await;
    assert_eq!(answer["url"], format!("http://127.0.0.1:{free}"));

    let holder = listen();
    let taken = holder.local_addr().unwrap().port();
    let other = Bench::new().await;
    let answer = other.call("intro.sample", json!({ "port": taken })).await;
    assert_ne!(answer["url"], format!("http://127.0.0.1:{taken}"));
}
