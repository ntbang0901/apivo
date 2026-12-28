use serde_json::{Value, json};

use s1post_testkit::{Reply, Server};

use crate::support::{
    Bench, request,
    runs::{item, run},
};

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

/// The server returns two books; the request with a script is added later.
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
async fn a_body_with_nothing_to_tabulate_is_refused() {
    let bench = Bench::new().await;
    let server = Server::start();
    for (at, body) in [json!(5), json!("chữ"), json!([]), json!({}), json!(null)]
        .iter()
        .enumerate()
    {
        let path = format!("/{at}");
        server.reply(&path, Reply::json(body));
        let report = bench
            .send(json!({ "doc": request("Xem", server.url(&path)) }))
            .await;
        let params = json!({ "id": report["id"], "name": "Tên", "value": "Giá trị" });
        let error = bench.fails("visualizer.sample", params).await;
        assert!(error.message.contains("table"), "{body}: {}", error.message);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn secret_values_stay_out_of_the_page() {
    let bench = Bench::new().await;
    let server = Server::start();
    let environment = json!({ "kind": "environment", "name": "Thử", "variables": [
        { "name": "kin", "value": "chuoi-rat-kin-91", "secret": true },
        { "name": "thuong", "value": "ai-cung-xem" },
    ] });
    let environment = bench.add(None, environment).await;
    let set =
        json!({ "scope": environment, "name": "kin", "value": "chuoi-rat-kin-91", "secret": true });
    bench.call("variables.set", set).await;
    let script = "pm.visualizer.set('<p>{{a}} ' + pm.environment.get('kin') + '</p>', {
        a: pm.environment.get('kin'),
        b: ['Bearer ' + pm.environment.get('kin'), pm.environment.get('thuong')],
    }, { c: pm.environment.get('kin') });";
    let doc = books(&server, script).await;
    let request = json!({ "doc": doc, "environment": environment });
    let sent = bench.send(request.clone()).await;
    let again = json!({ "request": request, "report": sent });
    let again = bench.call("request.retest", again).await;
    for report in [sent, again] {
        let set = &report["visualizer"];
        assert_eq!(set["data"]["a"], "****", "{report}");
        assert_eq!(set["data"]["b"][1], "ai-cung-xem", "{report}");
        assert!(!set.to_string().contains("chuoi-rat-kin-91"), "{set}");
        let (_, page) = page_of(&bench, set).await;
        assert!(!page.contains("chuoi-rat-kin-91"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_of_a_collection_run_hides_secrets_too() {
    let bench = Bench::new().await;
    let server = Server::start();
    let environment = json!({ "kind": "environment", "name": "Thử", "variables": [
        { "name": "kin", "value": "chuoi-rat-kin-91", "secret": true },
    ] });
    let environment = bench.add(None, environment).await;
    let set =
        json!({ "scope": environment, "name": "kin", "value": "chuoi-rat-kin-91", "secret": true });
    bench.call("variables.set", set).await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let script = "pm.visualizer.set('<p>' + pm.environment.get('kin') + '</p>', {
        a: pm.environment.get('kin'), b: ['Bearer ' + pm.environment.get('kin')],
    }, { c: pm.environment.get('kin') });";
    bench.add(Some(&shop), books(&server, script).await).await;
    let params = json!({ "targets": [shop], "config": {}, "environment": environment });
    let opened = run(&bench, params).await;
    let view = item(&bench, &opened, 0).await;
    let set = &view["report"]["visualizer"];
    assert_eq!(set["data"]["a"], "****", "{view}");
    assert!(!view.to_string().contains("chuoi-rat-kin-91"), "{view}");
}

/// The server data is already shown in the response pane, so the page masks nothing the user has
/// not marked secret.
#[tokio::test(flavor = "multi_thread")]
async fn what_the_server_sent_is_shown_as_it_is() {
    let bench = Bench::new().await;
    let server = Server::start();
    server.reply(
        "/dang-nhap",
        Reply::json(&json!({ "access_token": "phien-moi-7c1d9e" })),
    );
    let mut doc = request("Đăng nhập", server.url("/dang-nhap"));
    doc["scripts"] =
        json!({ "afterResponse": "pm.visualizer.set('{{access_token}}', pm.response.json())" });
    let report = bench.send(json!({ "doc": doc })).await;
    let data = &report["visualizer"]["data"];
    assert_eq!(data["access_token"], "phien-moi-7c1d9e", "{report}");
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
    assert!(error.message.contains("no longer"), "{}", error.message);
}
