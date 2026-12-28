//! One send's result must tell the user where to fix, without leaking secrets.

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, request, secure};

fn draft(url: impl Into<String>, extra: Value) -> Value {
    let mut doc = json!({ "name": "Nháp", "method": "GET", "url": url.into() });
    let extra = extra.as_object().unwrap().clone();
    doc.as_object_mut().unwrap().extend(extra);
    doc
}

/// Sends with a secret variable named `khoa`.
async fn with_secret(bench: &Bench, doc: Value) -> Value {
    let shop = json!({
        "kind": "collection", "name": "Kho", "variables": [{ "name": "khoa", "secret": true }],
    });
    let shop = bench.add(None, shop).await;
    let set = json!({ "scope": shop, "name": "khoa", "value": "chuoi-rat-kin", "secret": true });
    bench.call("variables.set", set).await;
    bench.send(json!({ "doc": doc, "parent": shop })).await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_untrusted_certificate_is_named_and_can_be_accepted() {
    let url = secure::start(10);
    let bench = Bench::new().await;
    let report = bench.send(json!({ "doc": draft(&url, json!({})) })).await;
    assert_eq!(report["error"]["kind"], "certificate");
    assert_eq!(report["error"]["code"], "DEPTH_ZERO_SELF_SIGNED_CERT");

    let settings = json!({ "settings": { "verifyTls": false } });
    let report = bench.send(json!({ "doc": draft(&url, settings) })).await;
    assert_eq!(report["state"], "answered");
    let certificate = &report["hops"][0]["connection"]["tls"]["certificates"][0];
    assert_eq!(certificate["subject"], "CN=Máy thử");
    assert_eq!(
        certificate["problems"],
        json!(["selfSigned", "expiresSoon"])
    );
}

/// An `https://` address of a server speaking only plain HTTP.
fn talks_plain_http() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 4096]);
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n");
        }
    });
    url
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failure_tells_the_screen_which_fix_to_offer() {
    let server = Server::start();
    let bench = Bench::new().await;
    let file = |path: &str| {
        let body = json!({ "type": "file", "file": path });
        draft(server.url("/"), json!({ "method": "POST", "body": body }))
    };
    let outside = bench.data_dir().join("ngoai.txt");
    std::fs::write(&outside, "x").unwrap();
    let plain = talks_plain_http();
    for (doc, state, kind) in [
        (draft(plain, json!({})), "failed", "notTls"),
        (draft("", json!({})), "notSent", "url"),
        (draft("http://", json!({})), "notSent", "url"),
        (file(outside.to_str().unwrap()), "notSent", "outsideFile"),
        (file("khong-co.txt"), "notSent", "file"),
        (file("."), "notSent", "file"),
    ] {
        let report = bench.send(json!({ "doc": doc })).await;
        let error = &report["error"];
        assert_eq!(report["state"], state, "{doc} {error}");
        assert_eq!(error["kind"], kind, "{doc} {error}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_certificate_file_is_reported_like_any_other_failure() {
    let bench = Bench::new().await;
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["caFiles"] = json!(["/khong/co/ca.pem"]);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    let report = bench
        .send(json!({ "doc": draft("http://a.test", json!({})) }))
        .await;
    assert_eq!(report["state"], "notSent");
    assert_eq!(report["error"]["kind"], "certificateFile");
    assert!(
        report["error"]["message"]
            .as_str()
            .unwrap()
            .contains("ca.pem")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_variables_are_listed_by_name() {
    let server = Server::start();
    let bench = Bench::new().await;
    let headers = json!({ "headers": [{ "name": "X-A", "value": "{{khách hàng}}" }] });
    let doc = draft(server.url("/{{ma don}}"), headers);
    let report = bench.send(json!({ "doc": doc })).await;
    let mut names: Vec<_> = report["missingVariables"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    names.sort_by_key(|name| name.to_string());
    assert_eq!(names, ["khách hàng", "ma don"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_vault_items_are_listed_by_name() {
    let server = Server::start();
    let bench = Bench::new().await;
    let headers = json!({ "headers": [
        { "name": "X-A", "value": "{{vault:Khóa, bản cũ}}" },
        { "name": "X-B", "value": "{{vault:Khóa mới}}" },
    ] });
    let report = bench
        .send(json!({ "doc": draft(server.url("/"), headers) }))
        .await;
    let expected = json!(["vault:Khóa, bản cũ", "vault:Khóa mới"]);
    assert_eq!(report["missingVariables"], expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_test_points_at_its_script() {
    let server = Server::start();
    let bench = Bench::new().await;
    let check = "// mở đầu\npm.test('ở trên', () => {\n  pm.expect(1).to.equal(2);\n});";
    let shop = json!({
        "kind": "collection", "name": "Kho", "scripts": { "afterResponse": check },
    });
    let shop = bench.add(None, shop).await;
    let id = bench
        .add(Some(&shop), request("Xem", server.url("/")))
        .await;
    let script = "\n\npm.test('ở đây', () => pm.expect(true).to.be.false);\nhỏng.gọi();";
    let doc = draft(
        server.url("/"),
        json!({ "name": "Xem", "scripts": { "afterResponse": script } }),
    );
    let report = bench.send(json!({ "doc": doc, "item": id })).await;
    let place = |row: &Value| json!([row["ownerId"], row["phase"], row["line"]]);
    let tests = &report["tests"];
    assert_eq!(place(&tests[0]), json!([shop, "afterResponse", 3]));
    assert_eq!(place(&tests[1]), json!([id, "afterResponse", 3]));
    let problem = &report["scriptErrors"][0];
    assert_eq!(place(problem), json!([id, "afterResponse", 4]));

    let console = bench.call("console.list", json!({})).await;
    let of = |kind: &str| {
        let rows = console.as_array().unwrap().iter();
        let found = rows.filter(|row| row["body"]["type"] == kind);
        found.map(|row| row["body"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(place(&of("testFailed")[0]["test"]), place(&tests[0]));
    assert_eq!(place(&of("testFailed")[1]["test"]), place(&tests[1]));
    assert_eq!(place(&of("scriptError")[0]["problem"]), place(problem));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_that_cannot_be_read_also_has_a_line() {
    let server = Server::start();
    let bench = Bench::new().await;
    let scripts = json!({ "scripts": { "beforeRequest": "const a = 1;\nconst = 2;" } });
    let doc = draft(server.url("/"), scripts);
    let report = bench.send(json!({ "doc": doc })).await;
    let problem = &report["scriptErrors"][0];
    assert_eq!(problem["phase"], "beforeRequest");
    assert_eq!(problem["line"], 2, "{problem}");
}

#[tokio::test(flavor = "multi_thread")]
async fn secrets_never_reach_the_console_unmasked() {
    let server = Server::with_replies(&json!({
        "/dau": { "status": 302, "headers": [["Location", "/sau?access_token=vua-cap"]] },
    }));
    let bench = Bench::new().await;
    let script = "console.log('in', { a: pm.variables.get('khoa') }, 1); \
                  pm.test('so ' + pm.variables.get('khoa'), () => pm.expect(pm.variables.get('khoa')).to.equal('x')); \
                  throw new Error(pm.variables.get('khoa'));";
    let doc = draft(
        server.url("/dau?api_key=go-thang&trang=1"),
        json!({
            "method": "POST",
            "body": { "type": "json", "text": "{\"password\": \"mat-khau\", \"khoa\": \"{{khoa}}\"}" },
            "scripts": { "afterResponse": script },
        }),
    );
    let report = with_secret(&bench, doc).await;
    let hop = &report["hops"][0];
    let masked = hop["maskedUrl"].as_str().unwrap();
    assert!(masked.ends_with("/dau?api_key=****&trang=1"), "{masked}");
    let body = hop["body"]["masked"].as_str().unwrap();
    assert_eq!(body, "{\"password\": \"****\", \"khoa\": \"****\"}");
    assert!(hop["bodyBytes"].as_u64().unwrap() > 0);
    let headers = hop["response"]["headers"].as_array().unwrap();
    let location = headers
        .iter()
        .find(|row| row["name"] == "Location")
        .unwrap();
    assert_eq!(location["secret"], true);
    assert!(report["hops"][1]["maskedUrl"].is_string());

    let console = bench.call("console.list", json!({})).await;
    let rows = console.as_array().unwrap();
    let log = rows
        .iter()
        .find(|row| row["body"]["type"] == "log")
        .unwrap();
    assert_eq!(log["body"]["masked"], json!(["in", { "a": "****" }, 1]));
    for row in rows {
        let body = &row["body"];
        if ["testFailed", "scriptError"].contains(&body["type"].as_str().unwrap()) {
            assert!(!body.to_string().contains("rat-kin"), "{body}");
        }
    }
    for part in ["tests", "scriptErrors"] {
        assert!(!report[part].to_string().contains("rat-kin"), "{part}");
    }
    let history = json!({ "id": report["history"] });
    let kept = bench.call("history.open", history).await["report"].to_string();
    for secret in ["rat-kin", "mat-khau", "go-thang"] {
        assert!(!kept.contains(secret), "{secret}: {kept}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_made_by_a_script_is_masked_everywhere() {
    let server = Server::start();
    let bench = Bench::new().await;
    let made = "tu-script-mot-hai-3";
    let before = format!(
        "console.log('sắp đặt', '{made}'); \
         pm.collectionVariables.set('khoa', '{made}'); \
         console.log('đã đặt', pm.collectionVariables.get('khoa'));"
    );
    let after = "const k = pm.collectionVariables.get('khoa'); \
                 pm.test('khóa ' + k, () => pm.expect(k).to.equal('x')); \
                 throw new Error('hỏng ' + k);";
    let doc = draft(
        server.url("/xem?ma={{khoa}}"),
        json!({
            "method": "POST",
            "headers": [{ "name": "X-Ma", "value": "{{khoa}}" }],
            "body": { "type": "text", "text": "ma {{khoa}}" },
            "scripts": { "beforeRequest": before, "afterResponse": after },
        }),
    );
    let report = with_secret(&bench, doc).await;

    let hop = &report["hops"][0];
    let masked = hop["maskedUrl"].as_str().unwrap();
    assert!(masked.ends_with("/xem?ma=****"), "{masked}");
    assert_eq!(hop["body"]["masked"], "ma ****");
    let headers = hop["headers"].as_array().unwrap();
    let mine = headers.iter().find(|row| row["name"] == "X-Ma").unwrap();
    assert_eq!(mine["secret"], true);
    for part in ["tests", "scriptErrors"] {
        assert!(!report[part].to_string().contains(made), "{part}");
    }

    let console = bench.call("console.list", json!({})).await;
    let of = |kind: &str| {
        let rows = console.as_array().unwrap().iter();
        let found = rows.filter(|row| row["body"]["type"] == kind);
        found.map(|row| row["body"].clone()).collect::<Vec<_>>()
    };
    let logs = of("log");
    assert_eq!(logs[0]["masked"], json!(["sắp đặt", "****"]));
    assert_eq!(logs[1]["masked"], json!(["đã đặt", "****"]));
    assert_eq!(of("traffic")[0]["hops"][0]["maskedUrl"], *masked);
    for kind in ["testFailed", "scriptError"] {
        let rows = of(kind);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].to_string().contains(made), "{}", rows[0]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_in_a_received_body_is_masked_in_the_console() {
    let server = Server::with_replies(&json!({
        "/dang-nhap": { "status": 200, "body": "{\"access_token\": \"vua-cap-1234\", \"loai\": \"x\"}" },
    }));
    let bench = Bench::new().await;
    let doc = draft(server.url("/dang-nhap"), json!({}));
    let report = bench.send(json!({ "doc": doc })).await;
    let body = &report["hops"][0]["response"]["body"];
    assert_eq!(
        body["masked"],
        "{\"access_token\": \"****\", \"loai\": \"x\"}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_typed_into_auth_is_masked_wherever_it_goes() {
    let server = Server::start();
    let bench = Bench::new().await;
    let auth = json!({ "type": "apikey", "key": "ma", "value": "khoa-go-thang-77", "in": "query" });
    let extra = json!({
        "auth": auth,
        "scripts": { "afterResponse": "console.log(pm.request.url.toString())" },
    });
    bench
        .send(json!({ "doc": draft(server.url("/xem"), extra) }))
        .await;
    let console = bench.call("console.list", json!({})).await;
    let rows = console.as_array().unwrap();
    let traffic = rows
        .iter()
        .find(|row| row["body"]["type"] == "traffic")
        .unwrap();
    let url = traffic["body"]["hops"][0]["maskedUrl"].as_str().unwrap();
    assert!(url.ends_with("?ma=****"), "{url}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_console_can_be_saved() {
    let bench = Bench::new().await;
    let path = bench.data_dir().join("nhật ký.txt");
    let params = json!({ "path": path, "text": "dòng một\n🙂" });
    bench.call("console.save", params).await;
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "dòng một\n🙂");
    let bad = json!({ "path": bench.data_dir(), "text": "" });
    let error = bench.fails("console.save", bad).await;
    assert!(error.message.starts_with("could not write"));
}
