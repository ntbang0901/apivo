//! The vault seen from the UI.

use std::{fs, time::Duration};

use s1post_service::{AppEvent, ErrorCode};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{
    Bench, heard,
    leaks::{assert_not_on_disk, assert_nowhere},
    request,
};

const VALUE: &str = "gia-tri+rat/kin 9f3a";

async fn put(bench: &Bench, name: &str, value: &str, domains: Value) -> String {
    let params = json!({ "name": name, "value": value, "domains": domains });
    let added = bench.call("vault.add", params).await;
    added["id"].as_str().unwrap().into()
}

fn draft(url: impl Into<String>, extra: Value) -> Value {
    let mut doc = json!({ "name": "Nháp", "method": "GET", "url": url.into() });
    let fields = extra.as_object().unwrap().clone();
    doc.as_object_mut().unwrap().extend(fields);
    json!({ "doc": doc })
}

fn header(value: &str) -> Value {
    json!({ "headers": [{ "name": "X-Khoa", "value": value }] })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_reaches_the_server_and_nothing_else() {
    let server = Server::start();
    server.reply("/lap-lai", Reply::text(format!("nhận {VALUE}")));
    let bench = Bench::new().await;
    put(&bench, "Khóa Stripe", VALUE, json!([])).await;
    let script = "console.log(pm.request.headers.get('X-Khoa'), pm.response.text());
        pm.visualizer.set('<b>{{x}}</b>', { x: pm.response.text() });
        pm.test(pm.response.text(), () => { throw new Error(pm.response.text()) });";
    let request = draft(
        format!("{}?khoa={{{{vault:Khóa Stripe}}}}", server.url("/lap-lai")),
        json!({
            "headers": [{ "name": "X-Khoa", "value": "{{vault:Khóa Stripe}}" }],
            "auth": { "type": "basic", "username": "an", "password": "{{vault:Khóa Stripe}}" },
            "scripts": { "afterResponse": script },
        }),
    );
    let preview = bench.call("request.preview", request.clone()).await;
    assert_nowhere(preview.to_string().as_bytes(), VALUE, "xem trước");

    let report = bench.send(request).await;
    let sent = &server.requests()[0];
    assert_eq!(sent.header("x-khoa"), Some(VALUE));
    assert!(sent.target().contains("khoa=gia-tri"), "{}", sent.target());
    assert_eq!(report["state"], "answered");
    let console = bench.call("console.list", json!({})).await;
    assert!(console.to_string().contains("nhận ****"));
    for (shown, place) in [(&report, "kết quả"), (&console, "console")] {
        assert_nowhere(shown.to_string().as_bytes(), VALUE, place);
    }
    let opened = bench
        .call("history.open", json!({ "id": report["history"] }))
        .await;
    assert_nowhere(opened.to_string().as_bytes(), VALUE, "lịch sử");
    let body = bench
        .call("response.text", json!({ "id": opened["report"]["id"] }))
        .await;
    assert!(body.to_string().contains("nhận ****"), "{body}");
    assert_not_on_disk(bench.dir(), VALUE);

    let used = &bench.call("vault.list", json!({})).await[0]["usedAt"];
    assert!(used.is_i64(), "{used}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_not_on_the_list_gets_nothing_until_allowed() {
    let server = Server::start();
    let other = Server::start();
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!(["https://api.vi-du.vn/a"])).await;
    let request = draft(server.url("/"), header("{{vault:khóa}}"));
    let report = bench.send(request.clone()).await;
    assert!(server.requests().is_empty());
    let error = &report["error"];
    assert_eq!(report["state"], "notSent", "nothing left the machine");
    assert_eq!(error["kind"], "vaultHost");
    assert_eq!(
        error["barred"],
        json!({ "name": "khóa", "host": server.host(), "redirected": false })
    );

    bench
        .call(
            "vault.allow",
            json!({ "name": "khóa", "host": error["barred"]["host"] }),
        )
        .await;
    let domains = &bench.call("vault.list", json!({})).await[0]["domains"];
    assert_eq!(*domains, json!(["api.vi-du.vn", server.host()]));
    let to_other = Reply::new(307).header("Location", other.url("/"));
    server.reply("/chuyen", to_other);
    assert_eq!(bench.send(request).await["state"], "answered");
    assert_eq!(server.requests()[0].header("x-khoa"), Some(VALUE));

    let moved = draft(server.url("/chuyen"), header("{{vault:khóa}}"));
    assert_eq!(bench.send(moved).await["state"], "answered");
    assert_eq!(other.requests()[0].header("x-khoa"), None);

    let script = format!(
        "pm.sendRequest({{ url: '{}', header: {{ 'X-Chep': pm.request.headers.get('X-Khoa') }} }}, () => {{}})",
        other.url("/chep")
    );
    let copied = draft(
        server.url("/"),
        json!({ "headers": [{ "name": "X-Khoa", "value": "{{vault:khóa}}" }], "scripts": { "afterResponse": script } }),
    );
    bench.send(copied).await;
    assert_eq!(other.requests()[1].header("x-chep"), Some("****"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_variable_can_point_into_the_vault() {
    let server = Server::start();
    let bench = Bench::new().await;
    put(&bench, "khóa thật", VALUE, json!([])).await;
    let env = json!({ "kind": "environment", "name": "Dev",
        "variables": [{ "name": "token", "value": "{{vault:khóa thật}}", "secret": true }] });
    let env = bench.add(None, env).await;
    assert!(bench.files().contains("{{vault:khóa thật}}"));
    let mut request = draft(server.url("/"), header("Bearer {{token}}"));
    request["environment"] = json!(env);
    let report = bench.send(request.clone()).await;
    let expected = format!("Bearer {VALUE}");
    assert_eq!(server.requests()[0].header("x-khoa"), Some(&*expected));
    assert_nowhere(report.to_string().as_bytes(), VALUE, "kết quả");

    let visible = bench
        .call("variables.visible", json!({ "environment": env }))
        .await;
    assert_eq!(visible[0]["fromVault"], "khóa thật");
    assert_eq!(visible[1]["name"], "vault:khóa thật");
    assert_eq!(visible[1]["origin"], "vault");
    let uses = bench.call("vault.uses", json!({})).await;
    assert_eq!(uses[0]["name"], "khóa thật");
    assert_eq!(uses[0]["item"], json!(env));
    assert_eq!(uses[0]["place"], "variables");

    // This machine's local value wins.
    let own = json!({ "scope": env, "name": "token", "value": "rieng-may-nay", "secret": true });
    bench.call("variables.set", own).await;
    bench.send(request).await;
    assert_eq!(
        server.requests()[1].header("x-khoa"),
        Some("Bearer rieng-may-nay")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn code_for_other_tools_never_holds_a_vault_value() {
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!([])).await;
    let signed = "{{$guid | hmacSha256(vault:khóa) | hex}}";
    let headers = json!([
        { "name": "X-Khoa", "value": "{{vault:khóa}}" }, { "name": "X-Ky", "value": signed },
    ]);
    let request = draft("https://a.test/", json!({ "headers": headers }));
    for (resolve, secrets) in [(true, true), (true, false), (false, false)] {
        let params =
            json!({ "request": request, "target": "curl", "resolve": resolve, "secrets": secrets });
        let snippet = bench.call("snippet.create", params).await.to_string();
        assert_nowhere(snippet.as_bytes(), VALUE, "code");
        assert!(!snippet.contains("\"missing\""), "{snippet}");
        assert!(snippet.contains(signed), "{snippet}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_function_makes_of_a_value_is_hidden_like_the_value() {
    let server = Server::start();
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!([])).await;
    let made = "6769612d7472692b7261742f6b696e2039663361";
    server.reply("/lap-lai", Reply::text(format!("nhận {made}")));
    let request = draft(
        server.url("/lap-lai"),
        header("{{vault:khóa | hex | lower}}"),
    );
    let preview = bench.call("request.preview", request.clone()).await;
    let report = bench.send(request).await;
    assert_eq!(server.requests()[0].header("x-khoa"), Some(made));
    let console = bench.call("console.list", json!({})).await;
    for (shown, place) in [
        (&preview, "xem trước"),
        (&report, "kết quả"),
        (&console, "console"),
    ] {
        assert_nowhere(shown.to_string().as_bytes(), made, place);
    }
    assert_not_on_disk(bench.dir(), made);
}

#[tokio::test(flavor = "multi_thread")]
async fn empty_and_disabled_items_are_named_instead_of_sent() {
    let server = Server::start();
    let bench = Bench::new().await;
    bench.call("vault.add", json!({ "name": "trống" })).await;
    let off = put(&bench, "tắt", VALUE, json!([])).await;
    bench
        .call("vault.change", json!({ "id": off, "enabled": false }))
        .await;
    let request = draft(
        server.url("/"),
        header("{{vault:trống}} {{vault:tắt}} {{vault:không có}}"),
    );
    let report = bench.send(request).await;
    let warnings = report["warnings"].to_string();
    for name in ["trống", "tắt", "không có"] {
        assert!(warnings.contains(&format!("vault:{name}")), "{warnings}");
    }
    assert!(!server.requests()[0].text().contains(VALUE));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_vault_makes_the_request_wait_for_the_password() {
    let server = Server::start();
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!([])).await;
    let code = bench
        .call("vault.setPassword", json!({ "password": "mật khẩu dài" }))
        .await["code"]
        .clone();
    bench.call("vault.lock", json!({})).await;
    let error = bench.fails("vault.add", json!({ "name": "x" })).await;
    assert_eq!(error.code, ErrorCode::VaultLocked);

    let plain = bench.send(draft(server.url("/khong-can"), json!({}))).await;
    assert_eq!(plain["state"], "answered");
    let request = draft(server.url("/can"), header("{{vault:khóa}}"));
    // No window to ask.
    let refused = bench.send(request.clone()).await;
    assert_eq!(refused["error"]["kind"], "vaultLocked");

    let mut events = bench.app.events();
    let unlock = async {
        let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
        heard(&mut events, asked).await;
        let waiting = bench.call("asks.list", json!({})).await;
        assert_eq!(
            waiting[0]["about"],
            json!({ "type": "unlock", "name": "khóa" })
        );
        let wrong = json!({ "words": "sai rồi nhé", "recovery": false });
        bench.fails("vault.unlock", wrong).await;
        let code = json!({ "words": code, "recovery": true });
        bench.call("vault.unlock", code).await;
        heard(&mut events, |event| {
            matches!(event, AppEvent::AskClosed { .. })
        })
        .await;
    };
    let (report, ()) = tokio::join!(bench.send(request.clone()), unlock);
    assert_eq!(report["state"], "answered");
    assert_eq!(server.requests()[1].header("x-khoa"), Some(VALUE));

    bench.call("vault.lock", json!({})).await;
    let deny = async {
        let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
        let AppEvent::Asked { ask } = heard(&mut events, asked).await else {
            unreachable!()
        };
        let params = json!({ "id": ask.id, "answer": "deny" });
        bench.call("asks.answer", params).await;
    };
    let (report, ()) = tokio::join!(bench.send(request), deny);
    assert_eq!(report["error"]["kind"], "vaultLocked");
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_a_send_takes_its_question_away() {
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!([])).await;
    bench
        .call("vault.setPassword", json!({ "password": "mật khẩu dài" }))
        .await;
    bench.call("vault.lock", json!({})).await;
    let mut events = bench.app.events();
    let cancel = async {
        let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
        heard(&mut events, asked).await;
        bench.call("request.cancel", json!({ "send": "gui" })).await;
        let closed = |event: &AppEvent| matches!(event, AppEvent::AskClosed { .. });
        heard(&mut events, closed).await;
    };
    let request = draft("http://127.0.0.1:9/", header("{{vault:khóa}}"));
    let (report, ()) = tokio::join!(bench.send(request), cancel);
    assert_eq!(report["state"], "cancelled");
    assert_eq!(bench.call("asks.list", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_last_window_refuses_what_it_was_asked() {
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!([])).await;
    bench
        .call("vault.setPassword", json!({ "password": "mật khẩu dài" }))
        .await;
    bench.call("vault.lock", json!({})).await;
    let mut events = bench.app.events();
    let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
    let close = async {
        heard(&mut events, asked).await;
        bench.call("workspace.close", json!({})).await;
        // Reopened in time, the question is still there.
        let path = json!({ "path": bench.root() });
        bench.app.call(None, "workspace.open", path).await.unwrap();
        let waiting = bench.call("asks.list", json!({})).await;
        assert_eq!(waiting.as_array().unwrap().len(), 1);
        bench.call("workspace.close", json!({})).await;
    };
    let request = draft("http://127.0.0.1:9/", header("{{vault:khóa}}"));
    let sending = async {
        let patience = Duration::from_secs(20);
        tokio::time::timeout(patience, bench.send(request)).await
    };
    let (report, ()) = tokio::join!(sending, close);
    let report = report.expect("the send must stop waiting");
    assert_eq!(report["error"]["kind"], "vaultLocked");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_survives_a_restart_and_a_reset_clears_every_value() {
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!(["a.test"])).await;
    let set = json!({ "password": "mật khẩu một" });
    bench.call("vault.setPassword", set).await;
    let bench = bench.restart().await;
    let state = bench.call("vault.state", json!({})).await;
    assert_eq!(state["locked"], true);
    let unlock = json!({ "words": "mật khẩu một", "recovery": false });
    bench.call("vault.unlock", unlock).await;

    let wrong = json!({ "password": "mật khẩu hai", "current": "sai" });
    bench.fails("vault.setPassword", wrong).await;
    let right = json!({ "password": "mật khẩu hai", "current": "mật khẩu một" });
    bench.call("vault.setPassword", right).await;
    let id = bench.call("vault.list", json!({})).await[0]["id"].clone();
    let value = bench.call("vault.reveal", json!({ "id": id })).await;
    assert_eq!(value, VALUE);

    bench.call("vault.lock", json!({})).await;
    bench.call("vault.reset", json!({})).await;
    let state = bench.call("vault.state", json!({})).await;
    assert_eq!(
        (&state["password"], &state["locked"]),
        (&json!(false), &json!(false))
    );
    let item = &bench.call("vault.list", json!({})).await[0];
    assert_eq!(item["name"], "khóa");
    assert_eq!(item["hasValue"], false);
    assert_eq!(item["domains"], json!(["a.test"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn names_are_checked_and_removed_items_come_back() {
    let bench = Bench::new().await;
    let id = put(&bench, "  khóa ", VALUE, json!([])).await;
    for name in ["khóa", "", "a}}b"] {
        bench.fails("vault.add", json!({ "name": name })).await;
    }
    let bad = json!({ "name": "x", "domains": ["a b"] });
    bench.fails("vault.add", bad).await;
    bench.call("vault.remove", json!({ "ids": [id] })).await;
    assert_eq!(bench.call("vault.list", json!({})).await, json!([]));
    // Another window still showing the just deleted item must learn that its action did not
    // succeed.
    for (method, params) in [
        ("vault.change", json!({ "id": id, "note": "mới" })),
        ("vault.setValue", json!({ "id": id, "value": "mới" })),
        ("vault.reveal", json!({ "id": id })),
    ] {
        let error = bench.fails(method, params).await;
        assert_eq!(error.code, ErrorCode::NotFound, "{method}");
    }
    bench.call("vault.restore", json!({ "ids": [id] })).await;
    let value = bench.call("vault.reveal", json!({ "id": id })).await;
    assert_eq!(value, VALUE);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_encrypted_file_brings_the_vault_to_another_machine() {
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!(["a.test"])).await;
    put(&bench, "chung", "cua-may-nay", json!([])).await;
    let sealed = bench.dir().join("ket.json");
    let plain = bench.dir().join("ket-ro.json");
    let none = json!({ "path": sealed });
    bench.fails("vault.export", none).await;
    let params = json!({ "path": sealed, "password": "mật khẩu file" });
    let done = bench.call("vault.export", params).await;
    assert_eq!(done["count"], 2);
    let text = fs::read(&sealed).unwrap();
    assert_nowhere(&text, VALUE, "file mã hóa");
    assert_nowhere(&text, "khóa", "file mã hóa");
    let params = json!({ "path": plain, "plain": true });
    bench.call("vault.export", params).await;
    assert!(fs::read_to_string(&plain).unwrap().contains(VALUE));
    #[cfg(unix)]
    for path in [&sealed, &plain] {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let other = Bench::new().await;
    put(&other, "chung", "cua-may-kia", json!([])).await;
    let look = other
        .call("vault.readImport", json!({ "path": sealed }))
        .await;
    assert_eq!(look["needsPassword"], true);
    let wrong = json!({ "path": sealed, "password": "sai" });
    other.fails("vault.readImport", wrong).await;
    let right = json!({ "path": sealed, "password": "mật khẩu file" });
    let look = other.call("vault.readImport", right).await;
    assert_eq!(look["items"][0]["name"], "chung");
    assert_eq!(look["items"][0]["taken"], true);
    assert_nowhere(look.to_string().as_bytes(), VALUE, "xem trước khi nhập");

    let import = |on_taken: &str| json!({ "path": sealed, "password": "mật khẩu file", "onTaken": on_taken });
    let done = other.call("vault.import", import("keep")).await;
    assert_eq!(done, json!({ "added": 1, "replaced": 0, "kept": 1 }));
    let items = other.call("vault.list", json!({})).await;
    let reveal = async |index: usize| {
        let params = json!({ "id": items[index]["id"] });
        other.call("vault.reveal", params).await
    };
    assert_eq!(reveal(0).await, "cua-may-kia");
    assert_eq!(reveal(1).await, VALUE);
    assert_eq!(items[1]["domains"], json!(["a.test"]));
    let done = other.call("vault.import", import("replace")).await;
    assert_eq!(done, json!({ "added": 0, "replaced": 2, "kept": 0 }));
    assert_eq!(reveal(0).await, "cua-may-nay");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_that_fails_halfway_changes_nothing() {
    let bench = Bench::new().await;
    put(&bench, "a", "old-value", json!(["old.test"])).await;
    let database = rusqlite::Connection::open(bench.data_dir().join("s1post.db")).unwrap();
    database
        .execute_batch(
            "CREATE TRIGGER full_disk BEFORE INSERT ON vault_item WHEN NEW.name = 'c'
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END",
        )
        .unwrap();
    let path = bench.dir().join("ket.json");
    let item = |name: &str| json!({ "name": name, "value": "new-value", "enabled": true });
    let file = json!({
        "format": "s1post-vault", "version": 1,
        "items": [item("a"), item("b"), item("c")],
    });
    fs::write(&path, file.to_string()).unwrap();
    bench
        .fails(
            "vault.import",
            json!({ "path": path, "onTaken": "replace" }),
        )
        .await;
    let items = bench.call("vault.list", json!({})).await;
    assert_eq!(items.as_array().unwrap().len(), 1, "{items}");
    assert_eq!(items[0]["domains"], json!(["old.test"]));
    let value = bench
        .call("vault.reveal", json!({ "id": items[0]["id"] }))
        .await;
    assert_eq!(value, "old-value");
}

#[tokio::test(flavor = "multi_thread")]
async fn broken_files_are_explained() {
    let bench = Bench::new().await;
    let path = bench.dir().join("hong.json");
    for text in [
        "",
        "không phải json",
        "[]",
        r#"{"ciphertext":"x"}"#,
        r#"{"format":"s1post-vault","version":9}"#,
        r#"{"format":"s1post-vault","version":1,"items":7}"#,
        r#"{"format":"s1post-vault","version":1,"sealed":{"kdf":"scrypt"}}"#,
    ] {
        fs::write(&path, text).unwrap();
        let params = json!({ "path": path, "password": "x" });
        bench.fails("vault.readImport", params).await;
    }
    let list = json!([
        { "key": "a", "value": "1" }, { "key": "a", "value": "2" }, { "key": "x}y", "value": "3" },
        { "key": "b", "value": "4", "domains": ["a b"] },
    ]);
    fs::write(&path, list.to_string()).unwrap();
    let look = bench
        .call("vault.readImport", json!({ "path": path }))
        .await;
    assert_eq!(look["items"].as_array().unwrap().len(), 1);
    assert_eq!(look["skipped"].as_array().unwrap().len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn hiding_in_the_console_can_be_turned_off_until_the_app_restarts() {
    let server = Server::start();
    let bench = Bench::new().await;
    put(&bench, "khóa", VALUE, json!([])).await;
    bench
        .call("vault.showInConsole", json!({ "on": true }))
        .await;
    let request = draft(server.url("/"), header("{{vault:khóa}}"));
    let report = bench.send(request).await;
    let console = bench.call("console.list", json!({})).await;
    assert!(console.to_string().contains(VALUE));
    assert_nowhere(report.to_string().as_bytes(), VALUE, "kết quả");
    let bench = bench.restart().await;
    let state = bench.call("vault.state", json!({})).await;
    assert_eq!(state["inConsole"], false);
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_not_on_disk(bench.data_dir(), VALUE);
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_requests_are_listed_where_an_item_is_used() {
    let bench = Bench::new().await;
    let mut doc = request("Xem đơn", "https://a.test/?k={{vault:khóa}}");
    doc["scripts"] = json!({ "beforeRequest": "pm.vault.get('khóa hai')" });
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let id = bench.add(Some(&shop), doc).await;
    let uses = bench.call("vault.uses", json!({})).await;
    let list = uses.as_array().unwrap();
    assert!(list.iter().all(|one| one["item"] == json!(id)));
    assert!(
        list.iter()
            .any(|one| one["name"] == "khóa hai" && one["place"] == "scripts")
    );
    assert!(
        list.iter()
            .any(|one| one["name"] == "khóa" && one["label"] == "Xem đơn")
    );
}
