use serde_json::{Value, json};

use s1post_testkit::{Reply, Server};

use crate::support::{Bench, request};

fn page_params(set: &Value) -> Value {
    let theme = json!({
        "dark": true, "background": "#111", "surface": "#222", "text": "#eee",
        "border": "#444", "accent": "#69f",
    });
    let words = json!({
        "title": "Trang", "error": "Lỗi", "blocked": "Chặn", "blockedWhy": "vì",
        "broken": "Hỏng", "line": "Dòng",
    });
    json!({
        "template": set["template"], "data": set["data"], "options": set["options"],
        "theme": theme, "language": "vi", "words": words,
    })
}

async fn page_of(bench: &Bench, set: &Value) -> (String, String) {
    let built = bench.call("visualizer.page", page_params(set)).await;
    let name = built["name"].as_str().unwrap().to_owned();
    let blob = bench.app.blob(&name).unwrap();
    (name, String::from_utf8(blob.bytes.to_vec()).unwrap())
}

/// Server trả hai cuốn sách, request có script sẽ được thêm sau.
async fn books(server: &Server, script: &str) -> Value {
    server.reply(
        "/sach",
        Reply::json(&json!({ "items": [
            { "id": 1, "tên": "Số đỏ", "giá tiền": 90000, "nhãn": ["cũ"] },
            { "id": 2, "tên": "Tắt đèn", "giá tiền": 70000, "nhãn": [] },
        ] })),
    );
    let mut doc = request("Sách", server.url("/sach"));
    doc["scripts"] = json!({ "afterResponse": script });
    doc
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sample_table_runs_and_shows_the_response() {
    let bench = Bench::new().await;
    let server = Server::start();
    let doc = books(&server, "").await;
    let report = bench.send(json!({ "doc": doc })).await;
    assert_eq!(report["visualizer"], Value::Null);
    let params = json!({ "id": report["id"], "name": "Tên", "value": "Giá trị" });
    let script = bench.call("visualizer.sample", params).await;
    let script = script.as_str().unwrap();

    let doc = books(&server, script).await;
    let report = bench.send(json!({ "doc": doc })).await;
    let set = &report["visualizer"];
    assert_eq!(set["data"]["rows"][0]["tên"], "Số đỏ", "{report}");
    assert_eq!(set["data"]["rows"][0]["nhãn"], "[\"cũ\"]");
    let template = set["template"].as_str().unwrap();
    assert!(template.contains("{{[giá tiền]}}"), "{template}");

    let (_, page) = page_of(&bench, set).await;
    assert!(page.contains("Số đỏ"));
    assert!(page.contains("s1postRender()"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_is_saved_as_a_file_that_opens_by_itself() {
    let bench = Bench::new().await;
    let set =
        json!({ "template": "<h1>{{a}}</h1>", "data": { "a": "</script>" }, "options": null });
    let (name, page) = page_of(&bench, &set).await;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("trang.html");
    bench
        .call("visualizer.save", json!({ "name": name, "path": path }))
        .await;
    let saved = std::fs::read_to_string(&path).unwrap();
    assert_eq!(saved, page);
    assert!(saved.contains("Content-Security-Policy"));
    assert!(!saved.contains("src=\"http"));

    let gone = json!({ "name": "visualizer/khong-co", "path": path });
    let error = bench.fails("visualizer.save", gone).await;
    assert!(error.message.contains("không còn"), "{}", error.message);
}
