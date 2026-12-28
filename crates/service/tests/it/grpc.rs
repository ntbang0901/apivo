//! gRPC through exactly the calls the UI uses.

use std::{fs, time::Duration};

use base64::{Engine, prelude::BASE64_STANDARD};
use s1post_testkit::{
    Reply, Server,
    grpc::{GrpcServer, GrpcSetup, Reflect, SHOP_FILES, shop_schema},
};
use serde_json::{Value, json};

use crate::support::{
    Bench,
    leaks::{assert_not_on_disk, assert_nowhere},
};

const VALUE: &str = "gia-tri-rat-kin-9f3a";

fn request(url: &str, method: &str, message: &str) -> Value {
    json!({ "doc": {
        "name": "Đơn",
        "url": url,
        "method": method,
        "messages": [{ "text": message }],
    } })
}

fn echo(server: &GrpcServer, message: &str) -> Value {
    request(&server.url(), "shop.v1.Orders/Echo", message)
}

async fn definition(bench: &Bench, request: &Value, extra: Value) -> Value {
    let mut params = json!({ "request": request });
    for (key, value) in extra.as_object().unwrap() {
        params[key] = value.clone();
    }
    bench.call("grpc.definition", params).await
}

fn methods(definition: &Value) -> Vec<String> {
    let services = definition["services"].as_array().unwrap();
    let methods = services
        .iter()
        .flat_map(|service| service["methods"].as_array().unwrap());
    methods
        .map(|method| method["path"].as_str().unwrap().to_owned())
        .collect()
}

async fn call(bench: &Bench, request: Value) -> Value {
    call_as(bench, "goi", request).await
}

/// `send` is also the name of the call's message log.
async fn call_as(bench: &Bench, send: &str, request: Value) -> Value {
    let params = json!({ "send": send, "log": send, "request": request });
    bench.call("grpc.call", params).await
}

/// The log rows, as `(side, text)`.
async fn lines(bench: &Bench) -> Vec<(String, String)> {
    lines_of(bench, "goi").await
}

async fn lines_of(bench: &Bench, log: &str) -> Vec<(String, String)> {
    let params = json!({ "log": log, "from": 0, "count": 100 });
    let page = bench.call("live.page", params).await;
    let rows = page["rows"].as_array().cloned().unwrap_or_default();
    rows.iter()
        .map(|row| {
            let text = |key: &str| row[key].as_str().unwrap_or_default().to_owned();
            (text("side"), text("preview"))
        })
        .collect()
}

async fn wait_for(bench: &Bench, log: &str, wanted: &str) {
    for _ in 0..500 {
        let lines = lines_of(bench, log).await;
        if lines.iter().any(|(_, text)| text.contains(wanted)) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("cannot find {wanted}: {:?}", lines_of(bench, log).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn definition_is_asked_from_the_server_once_and_survives_a_restart() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let request = echo(&server, "{}");
    let unasked = definition(&bench, &request, json!({})).await;
    assert_eq!(unasked["source"], "server");
    assert_eq!(unasked["services"], json!([]));
    assert_eq!(
        unasked["address"]["reading"]["reason"],
        "No TLS, from the address"
    );

    let asked = definition(&bench, &request, json!({ "ask": true, "auto": true })).await;
    assert!(
        methods(&asked).contains(&"shop.v1.Orders/Echo".to_owned()),
        "{asked}"
    );
    let calls = server.calls().len();
    // The console says which request made the app ask the server.
    let console = bench.call("console.list", json!({})).await;
    let asked_line = console[0].clone();
    assert_eq!(asked_line["name"], "Đơn", "{console}");
    assert_eq!(asked_line["send"], "");
    let bench = bench.restart().await;
    drop(server);
    let kept = definition(&bench, &request, json!({ "ask": true })).await;
    assert_eq!(methods(&kept), methods(&asked));
    assert!(kept["fetchedAt"].is_i64());
    assert!(calls > 0);

    let shape = json!({ "key": kept["key"], "type": "shop.v1.Order" });
    let shape_of = bench.call("grpc.shape", shape.clone()).await;
    assert_eq!(shape_of["root"], "shop.v1.Order");
    let sample = bench.call("grpc.sample", shape).await;
    assert!(
        sample.as_str().unwrap().contains("customer_name"),
        "{sample}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn reload_that_fails_keeps_the_list_and_says_why() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let request = echo(&server, "{}");
    let asked = definition(&bench, &request, json!({ "ask": true })).await;
    drop(server);
    let reloaded = definition(&bench, &request, json!({ "ask": true, "refresh": true })).await;
    assert_eq!(methods(&reloaded), methods(&asked), "{reloaded}");
    assert!(reloaded["fetchedAt"].is_i64(), "{reloaded}");
    assert!(reloaded["error"].is_string(), "{reloaded}");
}

#[tokio::test(flavor = "multi_thread")]
async fn refusals_of_the_server_are_told_in_one_sentence() {
    let server = GrpcServer::start_with(GrpcSetup {
        reflect: Reflect::Off,
        ..GrpcSetup::default()
    });
    let bench = Bench::new().await;
    let found = definition(&bench, &echo(&server, "{}"), json!({ "ask": true })).await;
    assert_eq!(
        found["error"],
        "the server does not have reflection turned on. Choose a .proto file to get the method list"
    );
    let report = call(&bench, echo(&server, "{}")).await;
    let choose_files = json!({ "kind": "definition" });
    assert_eq!(report["grpc"]["hint"], choose_files, "{report}");
    let mut lost = echo(&server, "{}");
    lost["doc"]["definition"] = json!({ "files": ["proto/khong-co.proto"] });
    let report = call(&bench, lost).await;
    assert_eq!(report["grpc"]["hint"], choose_files, "{report}");
    let plain = request(&format!("grpcs://{}", server.host()), "a.B/C", "{}");
    let found = definition(&bench, &plain, json!({ "ask": true })).await;
    assert_eq!(found["hint"], json!({ "kind": "usePlain" }), "{found}");
    let report = call(&bench, plain).await;
    assert_eq!(
        report["grpc"]["hint"],
        json!({ "kind": "usePlain" }),
        "{report}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_method_the_server_does_not_have_leads_to_the_definition() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let report = call(
        &bench,
        request(&server.url(), "shop.v1.Orders/KhongCo", "{}"),
    )
    .await;
    assert_eq!(
        report["grpc"]["hint"],
        json!({ "kind": "definition" }),
        "{report}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn metadata_that_cannot_be_sent_stops_the_call_but_not_the_method_list() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let mut request = echo(&server, "{}");
    request["doc"]["metadata"] = json!([{ "name": "x-ghi-chu", "value": "đơn gấp" }]);
    let found = definition(&bench, &request, json!({ "ask": true })).await;
    assert!(
        methods(&found).contains(&"shop.v1.Orders/Echo".to_owned()),
        "{found}"
    );
    let report = call(&bench, request).await;
    assert!(
        report
            .to_string()
            .contains("x-ghi-chu has non-ASCII characters"),
        "{report}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn plain_call_to_a_tls_server_offers_to_retry_with_tls() {
    let server = GrpcServer::start_with(GrpcSetup {
        tls: true,
        ..GrpcSetup::default()
    });
    let bench = Bench::new().await;
    let plain = format!("grpc://{}", server.host());
    let report = call(&bench, request(&plain, "shop.v1.Orders/Echo", "{}")).await;
    assert_eq!(
        report["grpc"]["hint"],
        json!({ "kind": "useTls" }),
        "{report}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn app_does_not_ask_by_itself_in_a_careful_environment_or_when_switched_off() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let live = json!({ "kind": "environment", "name": "Thật", "careful": true, "variables": [] });
    let live = bench.add(None, live).await;
    let mut request = echo(&server, "{}");
    request["environment"] = json!(live);
    let found = definition(&bench, &request, json!({ "ask": true, "auto": true })).await;
    assert_eq!(found["services"], json!([]));
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["grpcReflection"] = json!(false);
    let set = json!({ "settings": settings });
    bench.call("settings.set", set).await;
    let request = echo(&server, "{}");
    let found = definition(&bench, &request, json!({ "ask": true, "auto": true })).await;
    assert_eq!(found["services"], json!([]));
    assert!(server.calls().is_empty());
    let found = definition(&bench, &request, json!({ "ask": true })).await;
    assert!(!methods(&found).is_empty(), "invoking by hand still asks");
}

#[tokio::test(flavor = "multi_thread")]
async fn call_reports_status_body_message_log_and_console() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    bench
        .add(
            None,
            json!({ "kind": "environment", "name": "E", "variables": [] }),
        )
        .await;
    let report = call(&bench, echo(&server, r#"{"customer_name": "An"}"#)).await;
    assert_eq!(report["state"], "answered", "{report}");
    assert_eq!(report["grpc"]["code"], 0);
    assert_eq!(report["grpc"]["name"], "OK");
    assert_eq!(report["response"]["language"], "json");
    assert_eq!(report["hops"][0]["version"], "HTTP/2", "{report}");
    assert!(
        report["hops"][0]["connection"]["remote"].is_string(),
        "{report}"
    );
    let body = bench
        .call("response.text", json!({ "id": report["id"] }))
        .await;
    assert!(body["text"].as_str().unwrap().contains("An"), "{body}");
    let lines = lines(&bench).await;
    let texts: Vec<&str> = lines.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(texts[0], "Connected, HTTP/2, no TLS");
    assert_eq!(*texts.last().unwrap(), "Server closed: 0 OK");
    assert_eq!(lines.iter().filter(|(side, _)| side == "sent").count(), 1);
    assert_eq!(
        lines.iter().filter(|(side, _)| side == "received").count(),
        1
    );
    let console = bench.call("console.list", json!({})).await.to_string();
    assert!(console.contains("gRPC shop.v1.Orders/Echo"), "{console}");
}

#[tokio::test(flavor = "multi_thread")]
async fn open_stream_takes_commands_and_cancel_closes_it() {
    let server = GrpcServer::start();
    let bench = std::sync::Arc::new(Bench::new().await);
    let chat = request(&server.url(), "shop.v1.Orders/Chat", "{}");
    let running = {
        let (bench, chat) = (bench.clone(), chat.clone());
        tokio::spawn(async move { call(&bench, chat).await })
    };
    wait_for(&bench, "goi", "Connected").await;
    let say = json!({ "send": "goi", "text": "{\"id\": \"5\"}" });
    bench.call("grpc.say", say.clone()).await;
    wait_for(&bench, "goi", "The server sent metadata").await;
    bench.call("grpc.finish", json!({ "send": "goi" })).await;
    let report = running.await.unwrap();
    assert_eq!(report["grpc"]["received"], 1, "{report}");
    assert_eq!(
        bench.fails("grpc.say", say).await.message,
        "this call is closed"
    );

    let running = {
        let bench = bench.clone();
        tokio::spawn(async move { call_as(&bench, "huy", chat).await })
    };
    wait_for(&bench, "huy", "Connected").await;
    bench.call("request.cancel", json!({ "send": "huy" })).await;
    let report = running.await.unwrap();
    assert_eq!(report["grpc"]["closedBy"], "you", "{report}");
}

fn upload(files: &[(&str, &str)]) -> Value {
    let files: Vec<Value> = files
        .iter()
        .map(|(path, text)| json!({ "path": path, "content": BASE64_STANDARD.encode(text) }))
        .collect();
    json!({ "files": files })
}

#[tokio::test(flavor = "multi_thread")]
async fn definition_comes_from_links_and_descriptor_sets() {
    let bench = Bench::new().await;
    let web = Server::start();
    for (path, text) in SHOP_FILES {
        let path = path.replace("vendor/", "api/");
        web.reply(&format!("/{path}"), Reply::text(text));
    }
    let set = shop_schema().to_set();
    web.reply("/shop.protoset", Reply::text(set.clone()));
    web.reply("/gone.proto", Reply::new(404));
    let chosen =
        json!({ "files": [{ "path": "shop.protoset", "content": BASE64_STANDARD.encode(&set) }] });
    let added = bench.call("grpc.add", chosen).await;

    let mut request = request("localhost:1", "shop.v1.Orders/Echo", "{}");
    let links = [web.url("/api/shop.proto"), web.url("/shop.protoset")];
    for file in links
        .iter()
        .chain([&added["files"][0].as_str().unwrap().to_owned()])
    {
        request["doc"]["definition"] = json!({ "files": [file] });
        let loaded = definition(&bench, &request, json!({})).await;
        assert_eq!(methods(&loaded).len(), 7, "{file}: {loaded}");
    }

    request["doc"]["definition"] = json!({ "files": [web.url("/gone.proto")] });
    let gone = definition(&bench, &request, json!({})).await;
    assert!(
        gone["problems"][0]["text"]
            .as_str()
            .unwrap()
            .contains("404"),
        "{gone}"
    );
    drop(web);
    request["doc"]["definition"] = json!({ "files": [links[0]] });
    let kept = definition(&bench, &request, json!({})).await;
    assert_eq!(methods(&kept).len(), 7, "{kept}");
}

#[tokio::test(flavor = "multi_thread")]
async fn files_are_copied_missing_imports_are_named_and_edits_are_seen() {
    let bench = Bench::new().await;
    let [shop, money, page] = SHOP_FILES.map(|(_, text)| text);
    let chosen = [("api/shop.proto", shop), ("api/shared/money.proto", money)];
    let added = bench.call("grpc.add", upload(&chosen)).await;
    assert_eq!(added["files"], json!(["proto/api"]));
    let mut request = request("localhost:1", "shop.v1.Orders/Echo", "{}");
    request["doc"]["definition"] =
        json!({ "files": added["files"], "importPaths": added["importPaths"] });
    let broken = definition(&bench, &request, json!({})).await;
    assert_eq!(broken["source"], "files");
    assert_eq!(
        broken["problems"][0]["missing"], "common/page.proto",
        "{broken}"
    );

    let mut more = upload(&[
        ("vendor/common/page.proto", page),
        ("vendor/notes.txt", "x"),
    ]);
    more["missing"] = json!(["common/page.proto"]);
    let found = bench.call("grpc.add", more).await;
    assert_eq!(found["importPaths"], json!(["proto"]));
    assert_eq!(found["missed"], json!([]));
    request["doc"]["definition"]["importPaths"] = json!(["proto/api", "proto"]);
    let loaded = definition(&bench, &request, json!({})).await;
    assert_eq!(methods(&loaded).len(), 7, "{loaded}");

    let file = bench.root().join("proto/api/shop.proto");
    let edited = shop.replace(
        "rpc Echo(",
        "rpc Again(Order) returns (Order);\n  rpc Echo(",
    );
    tokio::time::sleep(Duration::from_millis(20)).await;
    fs::write(&file, edited).unwrap();
    let reread = definition(&bench, &request, json!({})).await;
    assert_eq!(methods(&reread).len(), 8, "{reread}");

    let conflicting = bench.call("grpc.add", upload(&chosen)).await;
    assert_eq!(conflicting["conflicts"][0]["path"], "proto/api/shop.proto");
    assert!(fs::read_to_string(&file).unwrap().contains("rpc Again("));
    let mut overwrite = upload(&chosen);
    overwrite["overwrite"] = json!(true);
    bench.call("grpc.add", overwrite).await;
    assert!(!fs::read_to_string(&file).unwrap().contains("rpc Again("));
    let picked = tempfile::tempdir().unwrap();
    fs::create_dir_all(picked.path().join("api/.git")).unwrap();
    fs::write(picked.path().join("api/x.proto"), "syntax = \"proto3\";").unwrap();
    fs::write(picked.path().join("api/.git/y.proto"), "").unwrap();
    let paths = json!({ "paths": [picked.path().join("api")], "overwrite": true });
    let added = bench.call("grpc.add", paths).await;
    assert_eq!(added["files"], json!(["proto/api"]));
    assert!(bench.root().join("proto/api/x.proto").exists());
    assert!(!bench.root().join("proto/api/.git").exists());
    let escape = upload(&[("../../x.proto", "")]);
    assert_eq!(
        bench.fails("grpc.add", escape).await.message,
        "the file name ../../x.proto cannot be used"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chosen_file_is_copied_with_the_imports_found_around_it() {
    let bench = Bench::new().await;
    let [shop, money, page] = SHOP_FILES.map(|(_, text)| text);
    let outside = tempfile::tempdir().unwrap();
    for (path, text) in [
        ("api/shop.proto", shop),
        ("api/shared/money.proto", money),
        // In the parent directory, so only found by walking up from the chosen file.
        ("common/page.proto", page),
        ("api/unrelated.proto", "syntax = \"proto3\";"),
    ] {
        let file = outside.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let chosen = json!({ "paths": [outside.path().join("api/shop.proto")] });
    let added = bench.call("grpc.add", chosen).await;
    assert_eq!(added["files"], json!(["proto/shop.proto"]), "{added}");
    assert_eq!(added["importPaths"], json!(["proto"]));
    for copied in ["proto/shared/money.proto", "proto/common/page.proto"] {
        assert!(bench.root().join(copied).exists(), "missing {copied}");
    }
    assert!(!bench.root().join("proto/unrelated.proto").exists());
    let mut request = request("localhost:1", "shop.v1.Orders/Echo", "{}");
    request["doc"]["definition"] =
        json!({ "files": added["files"], "importPaths": added["importPaths"] });
    let loaded = definition(&bench, &request, json!({})).await;
    assert_eq!(methods(&loaded).len(), 7, "{loaded}");

    // Choosing a whole directory also takes imports outside it.
    let chosen = json!({ "paths": [outside.path().join("api")], "overwrite": true });
    let added = bench.call("grpc.add", chosen).await;
    assert_eq!(added["files"], json!(["proto/api"]), "{added}");
    assert_eq!(added["importPaths"], json!(["proto/api", "proto"]));
    request["doc"]["definition"] =
        json!({ "files": added["files"], "importPaths": added["importPaths"] });
    let loaded = definition(&bench, &request, json!({})).await;
    assert_eq!(methods(&loaded).len(), 7, "{loaded}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_used_in_place_leaves_out_hidden_folders_and_libraries() {
    let bench = Bench::new().await;
    let outside = tempfile::tempdir().unwrap();
    for (path, text) in [
        (
            "a.proto",
            "syntax = \"proto3\";\npackage a;\nmessage M {}\nservice S { rpc Go(M) returns (M); }",
        ),
        ("node_modules/x/hong.proto", "không phải proto"),
        (".git/hong.proto", "không phải proto"),
    ] {
        let file = outside.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let mut request = request("localhost:1", "a.S/Go", "{}");
    request["doc"]["definition"] = json!({ "files": [outside.path()] });
    let view = definition(&bench, &request, json!({})).await;
    assert_eq!(methods(&view), ["a.S/Go"], "{view}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_definition_file_that_is_gone_is_named_in_the_reason() {
    let bench = Bench::new().await;
    let mut request = request("localhost:1", "shop.v1.Orders/Echo", "{}");
    request["doc"]["definition"] = json!({ "files": ["proto/khong-co.proto"] });
    let view = definition(&bench, &request, json!({})).await;
    assert_eq!(
        view["error"], "proto/khong-co.proto: could not read this file",
        "{view}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_use_the_definition_of_their_collection() {
    let server = GrpcServer::start_with(GrpcSetup {
        reflect: Reflect::Off,
        ..GrpcSetup::default()
    });
    let bench = Bench::new().await;
    for (path, text) in SHOP_FILES {
        let file = bench.root().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let definition_of_shop =
        json!({ "files": ["api/shop.proto"], "importPaths": ["api", "vendor"] });
    let shop = json!({
        "kind": "collection",
        "name": "Cửa hàng",
        "grpc": { "definition": definition_of_shop },
    });
    let shop = bench.add(None, shop).await;
    let mut request = echo(&server, r#"{"id": "1"}"#);
    request["parent"] = json!(shop);
    let found = definition(&bench, &request, json!({})).await;
    assert_eq!(found["from"], "Cửa hàng");
    let report = call(&bench, request).await;
    assert_eq!(report["grpc"]["code"], 0, "{report}");
}

#[tokio::test(flavor = "multi_thread")]
async fn vault_values_reach_the_server_and_nothing_else() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let item = json!({ "name": "khóa", "value": VALUE, "domains": [] });
    bench.call("vault.add", item).await;
    let message = r#"{"customer_name": "{{vault:khóa}}"}"#;
    let mut request = echo(&server, message);
    request["doc"]["metadata"] = json!([{ "name": "x-khoa", "value": "{{vault:khóa}}" }]);
    definition(&bench, &request, json!({ "ask": true })).await;
    let report = call(&bench, request).await;
    assert_eq!(report["grpc"]["code"], 0, "{report}");
    let calls = server.calls();
    let sent = calls.last().unwrap();
    assert_eq!(sent.header("x-khoa"), Some(VALUE));
    assert!(
        sent.messages[0]
            .windows(VALUE.len())
            .any(|part| part == VALUE.as_bytes())
    );
    let body = bench
        .call("response.text", json!({ "id": report["id"] }))
        .await;
    let console = bench.call("console.list", json!({})).await;
    let log = format!("{:?}", lines(&bench).await);
    let first = bench
        .call("live.message", json!({ "log": "goi", "seq": 2 }))
        .await;
    for (shown, place) in [
        (report.to_string(), "kết quả"),
        (body.to_string(), "body"),
        (console.to_string(), "console"),
        (log, "kho tin"),
        (first.to_string(), "một tin"),
    ] {
        assert_nowhere(shown.as_bytes(), VALUE, place);
    }
    assert_not_on_disk(bench.dir(), VALUE);
}

#[tokio::test(flavor = "multi_thread")]
async fn vault_value_for_another_host_is_not_sent() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let item = json!({ "name": "khóa", "value": VALUE, "domains": ["https://api.vi-du.vn"] });
    bench.call("vault.add", item).await;
    let report = call(
        &bench,
        echo(&server, r#"{"customer_name": "{{vault:khóa}}"}"#),
    )
    .await;
    assert_eq!(report["state"], "notSent", "{report}");
    assert_eq!(report["error"]["kind"], "vaultHost", "{report}");
    let calls = server.calls();
    assert!(calls.iter().all(|call| !call.path.starts_with("/shop.")));
    assert!(calls.iter().all(|call| call.header("x-khoa").is_none()));
    assert_nowhere(report.to_string().as_bytes(), VALUE, "report");
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_in_messages_are_asked_and_the_answers_are_sent() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let mut request = echo(&server, r#"{ "customer_name": "{{?Tên khách}}" }"#);
    request["doc"]["metadata"] = json!([{ "name": "x-ma", "value": "{{?Mã}}" }]);
    let mut outgoing = request.clone();
    outgoing["doc"]["kind"] = json!("grpc");
    let asked = bench.call("request.questions", outgoing).await;
    let mut names: Vec<&str> = asked
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Mã", "Tên khách"]);

    request["answers"] = json!({ "Tên khách": "Lan", "Mã": "42" });
    let report = call(&bench, request).await;
    assert_eq!(report["grpc"]["code"], 0, "{report}");
    let lines = lines(&bench).await;
    assert!(
        lines
            .iter()
            .any(|(side, text)| side == "sent" && text.contains("Lan")),
        "{lines:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn message_with_a_question_nobody_answered_is_not_sent() {
    let server = GrpcServer::start();
    let bench = Bench::new().await;
    let report = call(
        &bench,
        echo(&server, r#"{ "customer_name": "{{?Tên khách}}" }"#),
    )
    .await;
    assert_eq!(report["state"], "notSent", "{report}");
    let why = report["error"]["message"].as_str().unwrap();
    assert!(why.contains("Tên khách"), "{why}");
}

#[tokio::test(flavor = "multi_thread")]
async fn certificate_trouble_keeps_its_kind_even_when_the_server_is_still_being_asked() {
    let server = GrpcServer::start_with(GrpcSetup {
        tls: true,
        ..GrpcSetup::default()
    });
    let bench = Bench::new().await;
    // No definition stored, so the call asks the server and fails right there.
    let report = call(&bench, echo(&server, "{}")).await;
    assert_eq!(report["error"]["kind"], "certificate", "{report}");

    let demanding = GrpcServer::start_with(GrpcSetup {
        tls: true,
        client_certificate: true,
        ..GrpcSetup::default()
    });
    let mut request = echo(&demanding, "{}");
    request["doc"]["settings"] = json!({ "verifyTls": false });
    let report = call(&bench, request).await;
    assert_eq!(report["error"]["kind"], "clientCertificate", "{report}");
    let why = report["error"]["message"].as_str().unwrap();
    let hint = report["error"]["hint"].as_str().unwrap_or_default();
    assert!(
        format!("{why} {hint}").contains("client certificate"),
        "{report}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn client_certificate_from_settings_is_presented_like_for_http() {
    let server = GrpcServer::start_with(GrpcSetup {
        tls: true,
        client_certificate: true,
        ..GrpcSetup::default()
    });
    let bench = Bench::new().await;
    let certificates = server.certificates().unwrap();
    let folder = bench.root();
    let cert = folder.join("client.pem");
    let key = folder.join("client.key");
    fs::write(&cert, certificates.client_pem()).unwrap();
    fs::write(&key, certificates.client_key_pem()).unwrap();
    let mut settings = bench.call("settings.get", json!({})).await;
    // gRPC users write hosts with the scheme they type in the address field.
    settings["certificates"] = json!([{
        "id": "c1", "host": server.url(), "cert": cert, "key": key, "enabled": true,
    }]);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    let mut request = echo(&server, "{}");
    request["doc"]["settings"] = json!({ "verifyTls": false });
    let report = call(&bench, request).await;
    assert_eq!(report["grpc"]["code"], 0, "{report}");
    let client = &report["hops"][0]["connection"]["tls"]["client"];
    assert!(client["certificate"]["subject"].is_string(), "{client}");
}
