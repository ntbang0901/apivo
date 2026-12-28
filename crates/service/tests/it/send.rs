use std::{fs, time::Duration};

use s1post_service::AppEvent;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

async fn shop(bench: &Bench, extra: Value) -> String {
    let mut doc = json!({ "kind": "collection", "name": "Cửa hàng" });
    doc.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    bench.add(None, doc).await
}

/// An unsaved request, without `kind`.
fn draft(url: impl Into<String>, extra: Value) -> Value {
    let mut doc = json!({ "name": "Nháp", "method": "GET", "url": url.into() });
    doc.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    doc
}

#[tokio::test(flavor = "multi_thread")]
async fn the_draft_is_sent_with_what_the_collection_gives_it() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = shop(
        &bench,
        json!({
            "auth": { "type": "bearer", "token": "{{token}}" },
            "variables": [{ "name": "base", "value": server.url("") }, { "name": "token", "value": "cu" }],
            "scripts": { "beforeRequest": "pm.request.headers.add({ key: 'X-Goc', value: 'co' })" },
        }),
    )
    .await;
    let id = bench
        .add(Some(&shop), request("Xem", "{{base}}/da-luu"))
        .await;
    let set = json!({ "scope": shop, "name": "token", "value": "moi", "secret": false });
    bench.call("variables.set", set).await;

    let test = "pm.test('đúng mã', () => pm.response.to.have.status(200))";
    let doc = draft(
        "{{base}}/dang-sua",
        json!({ "scripts": { "afterResponse": test } }),
    );
    let report = bench.send(json!({ "doc": doc, "item": id })).await;
    let sent = &server.requests()[0];
    assert_eq!(sent.target(), "/dang-sua");
    assert_eq!(sent.header("authorization"), Some("Bearer moi"));
    assert_eq!(sent.header("x-goc"), Some("co"));
    assert_eq!(report["state"], "answered");
    assert_eq!(report["response"]["status"], 200);
    assert_eq!(report["response"]["reason"], "OK");
    assert_eq!(report["response"]["language"], "json");
    assert_eq!(report["tests"][0]["name"], "đúng mã");
    assert_eq!(report["tests"][0]["state"], "passed");
    assert_eq!(report["hops"].as_array().unwrap().len(), 1);
    assert!(report["elapsed"].as_f64().unwrap() > 0.0);
    // A trial send must not change the saved file.
    assert_eq!(bench.node(&id).await["url"], "{{base}}/da-luu");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unsaved_request_can_use_a_folder_or_stand_alone() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let folder = json!({
        "kind": "folder", "name": "Đơn",
        "auth": { "type": "apikey", "key": "X-Khoa", "value": "k", "in": "header" },
    });
    let folder = bench.add(Some(&shop), folder).await;
    let doc = draft(server.url("/moi"), json!({}));
    bench.send(json!({ "doc": doc, "parent": folder })).await;
    bench.send(json!({ "doc": doc })).await;
    let requests = server.requests();
    assert_eq!(requests[0].header("x-khoa"), Some("k"));
    assert_eq!(requests[1].header("x-khoa"), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn scripts_change_the_values_of_this_machine_only() {
    let server = Server::start();
    let bench = Bench::new().await;
    let environment = json!({
        "kind": "environment", "name": "Thử",
        "variables": [{ "name": "a", "value": "1" }, { "name": "kin", "secret": true }, { "name": "bo", "value": "x" }],
    });
    let environment = bench.add(None, environment).await;
    let before = bench.files();
    let script = "pm.environment.set('a', 'hai'); pm.environment.set('moi', 3); \
                  pm.environment.set('kin', 'bi-mat'); pm.environment.unset('bo'); \
                  pm.globals.set('g', { x: 1 });";
    let doc = draft(
        server.url("/"),
        json!({ "scripts": { "afterResponse": script } }),
    );
    let mut events = bench.app.events();
    let compose = json!({ "doc": doc, "environment": environment });
    bench.send(compose.clone()).await;

    let event = heard(&mut events, |event| {
        matches!(event, AppEvent::ValuesChanged { .. })
    })
    .await;
    let AppEvent::ValuesChanged { scopes } = event else {
        unreachable!()
    };
    assert_eq!(scopes, [environment.clone(), "globals".into()]);
    assert_eq!(bench.files(), before);
    let bench = bench.restart().await;
    let list = bench
        .call("variables.visible", json!({ "environment": environment }))
        .await;
    let value = |name: &str| {
        let mut rows = list.as_array().unwrap().iter();
        rows.find(|row| row["name"] == name)
            .map(|row| row["value"].clone())
    };
    assert_eq!(value("a"), Some(json!("hai")));
    assert_eq!(value("moi"), Some(json!(3)));
    assert_eq!(value("g"), Some(json!({ "x": 1 })));
    assert_eq!(value("bo"), None);
    let name = json!({ "scope": environment, "name": "kin" });
    assert_eq!(bench.call("variables.reveal", name).await, "bi-mat");

    // The next send sees what the scripts left.
    let doc = draft(
        server.url("/{{a}}/{{moi}}/{{bo}}"),
        json!({ "headers": [{ "name": "X-Kin", "value": "{{kin}}" }] }),
    );
    bench
        .send(json!({ "doc": doc, "environment": environment }))
        .await;
    let sent = server.requests().pop().unwrap();
    assert_eq!(sent.target(), "/hai/3/%7B%7Bbo%7D%7D");
    assert_eq!(sent.header("x-kin"), Some("bi-mat"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_can_run_another_request_of_the_collection() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let login = bench
        .add(Some(&shop), request("Đăng nhập", server.url("/dang-nhap")))
        .await;
    let script = format!("await pm.execution.runRequest('{login}')");
    let doc = draft(
        server.url("/don"),
        json!({ "scripts": { "beforeRequest": script } }),
    );
    let report = bench.send(json!({ "doc": doc, "parent": shop })).await;
    assert_eq!(server.trail(), "/dang-nhap /don");
    // Only the request's own exchange is in the result.
    assert_eq!(report["hops"].as_array().unwrap().len(), 1);
    assert_eq!(report["scriptErrors"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_send_can_be_cancelled() {
    let server = Server::with_replies(&json!({ "/cham": { "delay": 20_000 } }));
    let bench = Bench::new().await;
    let params =
        json!({ "send": "x", "request": { "doc": draft(server.url("/cham"), json!({})) } });
    let app = bench.app.clone();
    let workspace = bench.workspace.clone();
    let sending =
        tokio::spawn(async move { app.call(Some(&workspace), "request.send", params).await });
    while server.requests().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(
        bench.call("request.cancel", json!({ "send": "x" })).await,
        true
    );
    let report = sending.await.unwrap().unwrap();
    assert_eq!(report["state"], "cancelled");
    assert_eq!(
        bench.call("request.cancel", json!({ "send": "x" })).await,
        false
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_nearest_time_limit_wins() {
    let server = Server::with_replies(&json!({ "/cham": { "delay": 2_000 } }));
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({ "settings": { "timeoutMs": 100 } })).await;
    let doc = draft(server.url("/cham"), json!({}));
    let report = bench.send(json!({ "doc": doc, "parent": shop })).await;
    assert_eq!(report["state"], "failed");
    assert_eq!(report["error"]["code"], "ESOCKETTIMEDOUT");
    assert!(report["error"]["hint"].is_string());
    let doc = draft(
        server.url("/cham"),
        json!({ "settings": { "timeoutMs": 0 } }),
    );
    let report = bench.send(json!({ "doc": doc, "parent": shop })).await;
    assert_eq!(report["state"], "answered");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_cannot_be_sent_says_why() {
    let bench = Bench::new().await;
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let doc = draft(format!("http://127.0.0.1:{port}/"), json!({}));
    let report = bench.send(json!({ "doc": doc })).await;
    assert_eq!(report["state"], "failed");
    assert_eq!(report["error"]["code"], "ECONNREFUSED");
    assert!(report["error"]["hint"].as_str().unwrap().contains("port"));
    assert_eq!(report["response"], Value::Null);

    let report = bench.send(json!({ "doc": draft("", json!({})) })).await;
    assert_eq!(report["state"], "notSent");
    assert!(!report["error"]["message"].as_str().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn cookies_are_kept_after_a_restart() {
    let replies =
        json!({ "/vao": { "headers": [["Set-Cookie", "phien=1; Path=/; Max-Age=600"]] } });
    let server = Server::with_replies(&replies);
    let bench = Bench::new().await;
    let send = |path: &str| json!({ "doc": draft(server.url(path), json!({})) });
    bench.send(send("/vao")).await;
    let bench = bench.restart().await;
    bench.send(send("/sau")).await;
    let sent = server.requests().pop().unwrap();
    assert_eq!(sent.header("cookie"), Some("phien=1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_preview_shows_automatic_headers_and_sends_nothing() {
    let server = Server::start();
    let bench = Bench::new().await;
    let script = "pm.environment.set('a', 'script không được chạy')";
    let shop = shop(
        &bench,
        json!({
            "variables": [{ "name": "a", "value": "1" }],
            "auth": { "type": "bearer", "token": "t" },
            "scripts": { "beforeRequest": script },
        }),
    )
    .await;
    let doc = draft(
        server.url("/xem?a={{a}}"),
        json!({
            "method": "POST",
            "headers": [{ "name": "Accept", "value": "text/plain" }],
            "body": { "type": "json", "text": "{\"a\": {{a}}}" },
        }),
    );
    let view = bench
        .call("request.preview", json!({ "doc": doc, "parent": shop }))
        .await;
    assert_eq!(view["method"], "POST");
    assert_eq!(view["url"], server.url("/xem?a=1"));
    assert_eq!(view["body"]["text"], "{\"a\": 1}");
    assert_eq!(view["error"], Value::Null);
    let header = |name: &str| {
        let mut rows = view["headers"].as_array().unwrap().iter();
        rows.find(|row| row["name"].as_str().unwrap().eq_ignore_ascii_case(name))
            .cloned()
            .unwrap_or_default()
    };
    assert_eq!(
        header("accept"),
        json!({
            "name": "Accept", "value": "text/plain",
            "secret": false, "auto": false, "replaces": false,
        })
    );
    assert_eq!(header("authorization")["value"], "Bearer t");
    assert_eq!(header("authorization")["auto"], true);
    assert_eq!(header("authorization")["secret"], true);
    assert_eq!(header("content-type")["value"], "application/json");
    assert_eq!(header("user-agent")["auto"], true);
    assert!(server.requests().is_empty());
    assert_eq!(bench.call("console.list", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_typed_header_that_the_auth_replaces_is_pointed_out() {
    let bench = Bench::new().await;
    let headers = json!([{ "name": "authorization", "value": "Basic cũ" }]);
    let doc = draft(
        "https://a.test",
        json!({ "headers": headers, "auth": { "type": "bearer", "token": "mới" } }),
    );
    let view = bench.call("request.preview", json!({ "doc": doc })).await;
    let mut sent = view["headers"].as_array().unwrap().iter();
    let row = sent.find(|row| row["name"] == "Authorization").unwrap();
    assert_eq!(row["value"], "Bearer mới");
    assert_eq!(
        (&row["auto"], &row["replaces"]),
        (&json!(true), &json!(true))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_address_shown_before_sending_hides_secret_values() {
    let bench = Bench::new().await;
    let shop = shop(
        &bench,
        json!({ "variables": [{ "name": "khoa", "secret": true }, { "name": "trang", "value": "7" }] }),
    )
    .await;
    let set =
        json!({ "scope": shop, "name": "khoa", "value": "kín & chuoi-rat-kin", "secret": true });
    bench.call("variables.set", set).await;
    let doc = draft(
        "https://a.test/don/{{khoa}}?key={{khoa}}&page={{trang}}",
        json!({}),
    );
    let view = bench
        .call("request.preview", json!({ "doc": doc, "parent": shop }))
        .await;
    let url = view["url"].as_str().unwrap();
    assert!(url.contains("page=7"), "{url}");
    assert!(!url.contains("chuoi-rat-kin"), "{url}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_preview_keeps_the_headers_a_typed_row_stands_in_for() {
    let bench = Bench::new().await;
    let headers = json!([
        { "name": "accept", "value": "text/csv" },
        { "name": "User-Agent", "value": "mine", "enabled": false },
    ]);
    let doc = draft("https://a.test", json!({ "headers": headers }));
    let view = bench.call("request.preview", json!({ "doc": doc })).await;
    let shadowed = view["shadowed"].as_array().unwrap();
    let names: Vec<&str> = shadowed
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Accept"]);
    assert_eq!(shadowed[0]["value"], "*/*");
    let plain = draft("https://a.test", json!({}));
    let view = bench.call("request.preview", json!({ "doc": plain })).await;
    assert_eq!(view["shadowed"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn headers_that_hold_a_secret_are_marked() {
    let headers = json!([
        ["Set-Cookie", "phien=abc"],
        ["X-Lap-Lai", "khóa là chuoi-rat-kin"]
    ]);
    let server = Server::with_replies(&json!({ "/don": { "headers": headers } }));
    let bench = Bench::new().await;
    let shop = shop(
        &bench,
        json!({ "variables": [{ "name": "khoa", "secret": true }] }),
    )
    .await;
    let set = json!({ "scope": shop, "name": "khoa", "value": "chuoi-rat-kin", "secret": true });
    bench.call("variables.set", set).await;
    let doc = draft(
        server.url("/don"),
        json!({ "headers": [
            { "name": "Cookie", "value": "a=1" },
            { "name": "X-Ky", "value": "v1 {{khoa}}" },
            { "name": "X-Trang", "value": "2" },
        ] }),
    );
    let report = bench.send(json!({ "doc": doc, "parent": shop })).await;
    let marked = |headers: &Value| -> Vec<String> {
        let rows = headers.as_array().unwrap().iter();
        let secret = rows.filter(|row| row["secret"] == true);
        secret
            .map(|row| row["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(marked(&report["hops"][0]["headers"]), ["Cookie", "X-Ky"]);
    // Cookies the server just returned are what the user wants to see.
    assert_eq!(marked(&report["response"]["headers"]), ["X-Lap-Lai"]);
    let console = bench.call("console.list", json!({})).await;
    assert_eq!(
        marked(&console[0]["body"]["hops"][0]["headers"]),
        ["Cookie", "X-Ky"]
    );
    let opened = bench
        .call("history.open", json!({ "id": report["history"] }))
        .await;
    let kept = &opened["report"]["hops"][0]["headers"];
    assert!(kept.to_string().contains("v1 ****"));
    assert!(marked(kept).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_console_tells_everything_that_happened() {
    let server = Server::with_replies(
        &json!({ "/cu": { "status": 302, "headers": [["Location", "/moi"]] } }),
    );
    let bench = Bench::new().await;
    let script = format!(
        "console.warn('chú ý', {{ a: 1 }}); await pm.sendRequest('{}'); \
         pm.test('sai', () => pm.expect(1).to.equal(2)); throw new Error('hỏng');",
        server.url("/phu")
    );
    let doc = draft(
        server.url("/cu"),
        json!({ "scripts": { "afterResponse": script } }),
    );
    let mut events = bench.app.events();
    let report = bench.send(json!({ "doc": doc })).await;
    let AppEvent::Console { entries } = heard(&mut events, |event| {
        matches!(event, AppEvent::Console { .. })
    })
    .await
    else {
        unreachable!()
    };
    assert_eq!(entries.len(), 1);
    let list = bench.call("console.list", json!({})).await;
    let list = list.as_array().unwrap();
    let kinds: Vec<_> = list
        .iter()
        .map(|entry| entry["body"]["type"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["traffic", "log", "traffic", "testFailed", "scriptError"]
    );
    assert_eq!(list[0]["body"]["source"], "request");
    assert_eq!(list[0]["body"]["hops"].as_array().unwrap().len(), 2);
    assert_eq!(list[1]["body"]["level"], "warn");
    assert_eq!(list[1]["body"]["values"], json!(["chú ý", { "a": 1 }]));
    assert_eq!(list[2]["body"]["source"], "script");
    assert_eq!(list[3]["body"]["test"]["message"], "expected 1 to equal 2");
    assert_eq!(list[4]["body"]["problem"]["message"], "hỏng");
    assert_eq!(report["hops"].as_array().unwrap().len(), 2);
    assert_eq!(report["scriptErrors"][0]["phase"], "afterResponse");
    bench.call("console.clear", json!({})).await;
    assert_eq!(bench.call("console.list", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn more_tokens_than_can_be_remembered_are_mentioned() {
    let token = |n: usize| json!({ "token": format!("Kh0a-{n}-xYz") });
    let tokens: Vec<Value> = (0..10_001).map(token).collect();
    let server = Server::start();
    server.reply("/nhieu", Reply::text(json!(tokens).to_string()));
    server.reply("/it", Reply::text(json!(tokens[1..]).to_string()));
    let bench = Bench::new().await;
    for (path, told) in [("/it", 0), ("/nhieu", 1)] {
        bench
            .send(json!({ "doc": draft(server.url(path), json!({})) }))
            .await;
        let list = bench.call("console.list", json!({})).await;
        let warnings = list.as_array().unwrap().iter();
        let count = warnings
            .filter(|entry| entry["body"]["type"] == "warning")
            .count();
        assert_eq!(count, told, "{path}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_can_be_read_and_saved_as_it_came() {
    let server = Server::start();
    server.reply(
        "/anh",
        Reply::from_json(
            &json!({ "headers": [["Content-Type", "image/png"]], "bodyBase64": "iVBORw0KGgoA/w==" }),
        ),
    );
    let bench = Bench::new().await;
    let report = bench
        .send(json!({ "doc": draft(server.url("/anh"), json!({})) }))
        .await;
    assert_eq!(report["response"]["language"], "image");
    let id = report["id"].as_str().unwrap();
    let text = bench.call("response.text", json!({ "id": id })).await;
    assert_eq!(text["text"], Value::Null);
    let blob = bench.app.blob(&format!("response/{id}")).unwrap();
    assert_eq!(blob.mime, "image/png");
    let path = bench.data_dir().join("anh.png");
    bench
        .call("response.save", json!({ "id": id, "path": path }))
        .await;
    assert_eq!(fs::read(path).unwrap(), blob.bytes);
}

/// The file written to disk must equal what the server received.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_embedded_in_the_request_is_saved_as_it_is_sent() {
    let server = Server::start();
    let bench = Bench::new().await;
    // Non-base64 content is sent as is.
    for (content, expected) in [("bsO0aSBkdW5n", "nôi dung"), ("chữ thường", "chữ thường")]
    {
        let part = json!({ "name": "f", "type": "file", "content": content, "fileName": "a.txt" });
        let body = json!({ "type": "multipart", "parts": [part] });
        let doc = draft(server.url("/f"), json!({ "method": "POST", "body": body }));
        bench.send(json!({ "doc": doc })).await;
        let sent = server.requests().pop().unwrap();
        assert!(sent.text().contains(expected), "{}", sent.text());

        let path = bench.root().join("ra.txt");
        let params = json!({ "path": path, "content": content });
        bench.call("request.saveFile", params).await;
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }
    let nowhere = json!({ "path": bench.root().join("không có/a.txt"), "content": "eA==" });
    let error = bench.fails("request.saveFile", nowhere).await;
    assert!(error.message.contains("a.txt"), "{error:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_old_url_processor_reaches_the_send_the_preview_and_the_code() {
    let server = Server::start();
    let bench = Bench::new().await;
    let change = json!({ "change": { "send": { "urlRules": "old" } } });
    bench.call("settings.change", change).await;
    let typed = server.url("/?q=a(b)*c%zz");
    let encoded = server.url("/?q=a%28b%29%2Ac%25zz");
    let compose = json!({ "doc": draft(typed.clone(), json!({})) });

    let view = bench.call("request.preview", compose.clone()).await;
    assert_eq!(view["url"], encoded);
    let params = json!({ "request": compose, "target": "curl", "resolve": true, "secrets": false });
    let code = bench.call("snippet.create", params).await;
    let code = code["code"].as_str().unwrap();
    assert!(code.contains("a%28b%29%2Ac%25zz"), "{code}");
    bench.send(compose).await;

    let own = json!({ "settings": { "urlRules": "new" } });
    bench.send(json!({ "doc": draft(typed, own) })).await;
    let targets: Vec<String> = server
        .requests()
        .iter()
        .map(|one| one.target().to_owned())
        .collect();
    assert_eq!(targets, ["/?q=a%28b%29%2Ac%25zz", "/?q=a(b)*c%zz"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn app_settings_reach_the_next_send() {
    let server = Server::start();
    let bench = Bench::new().await;
    let compose = json!({ "doc": draft(server.url("/"), json!({})) });
    bench.send(compose.clone()).await;
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["sendNoCache"] = json!(false);
    settings["requestIdHeader"] = json!("X-Ma-Gui");
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    let bench = bench.restart().await;
    bench.send(compose).await;
    let requests = server.requests();
    assert_eq!(requests[0].header("cache-control"), Some("no-cache"));
    assert_eq!(requests[0].header("x-ma-gui"), None);
    assert_eq!(requests[1].header("cache-control"), None);
    assert!(requests[1].header("x-ma-gui").is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_send_tells_where_it_is_until_the_answer_comes() {
    // Accepts connections and never answers, so the TLS handshake never completes.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let place = silent.local_addr().unwrap().to_string();
    let server = Server::with_replies(&json!({ "/cham": { "delay": 400 } }));
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    for (send, url) in [
        ("chậm", server.url("/cham")),
        ("kẹt", format!("https://{place}/")),
    ] {
        let params = json!({ "send": send, "request": { "doc": draft(url, json!({})) } });
        let (app, workspace) = (bench.app.clone(), bench.workspace.clone());
        tokio::spawn(async move { app.call(Some(&workspace), "request.send", params).await });
        heard(&mut events, |event| match event {
            AppEvent::Sending {
                send: from,
                connecting,
            } if from == send => match send {
                "chậm" => connecting.is_none(),
                _ => connecting.as_ref() == Some(&place),
            },
            _ => false,
        })
        .await;
    }
    let cancelled = bench.call("request.cancel", json!({ "send": "kẹt" })).await;
    assert_eq!(cancelled, true);
}
