use std::{fs, time::Duration};

use s1post_service::AppEvent;
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, heard};

fn cookie(name: &str, value: &str) -> Value {
    json!({
        "name": name, "value": value, "domain": "127.0.0.1", "hostOnly": true, "path": "/",
        "expires": null, "secure": false, "httpOnly": false, "sameSite": null,
    })
}

fn slot(cookie: &Value) -> Value {
    json!({ "name": cookie["name"], "domain": cookie["domain"], "path": cookie["path"] })
}

async fn put(bench: &Bench, cookie: Value) {
    let problem = bench.call("cookies.put", json!({ "cookie": cookie })).await;
    assert_eq!(problem, Value::Null);
}

async fn names(bench: &Bench) -> Vec<String> {
    let list = bench.call("cookies.list", json!({})).await;
    let list = list.as_array().unwrap().iter();
    list.map(|cookie| {
        let part = |key: &str| cookie[key].as_str().unwrap().to_owned();
        format!("{}={}", part("name"), part("value"))
    })
    .collect()
}

async fn send(bench: &Bench, url: String) -> Value {
    let doc = json!({ "name": "", "method": "GET", "url": url });
    bench.send(json!({ "doc": doc })).await
}

fn soon() -> i64 {
    s1post_local::now() + 3_600_000
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cookie_edited_by_hand_is_what_the_server_gets() {
    let replies = json!({ "/vao": { "headers": [["Set-Cookie", "phien=cu; Path=/; HttpOnly"]] } });
    let server = Server::with_replies(&replies);
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    send(&bench, server.url("/vao")).await;
    let list = bench.call("cookies.list", json!({})).await;
    assert_eq!(list[0]["domain"], "127.0.0.1");
    assert_eq!(list[0]["httpOnly"], true);
    let mut edited = list[0].clone();
    edited["value"] = json!("moi=1");
    let params = json!({ "cookie": edited, "replaces": slot(&list[0]) });
    assert_eq!(bench.call("cookies.put", params).await, Value::Null);
    for _ in 0..2 {
        heard(&mut events, |event| {
            matches!(event, AppEvent::CookiesChanged)
        })
        .await;
    }
    let bench = bench.restart().await;
    send(&bench, server.url("/sau")).await;
    let sent = server.requests().pop().unwrap();
    assert_eq!(sent.header("cookie"), Some("phien=moi=1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_moves_the_cookie_and_never_lands_on_another() {
    let bench = Bench::new().await;
    put(&bench, cookie("a", "1")).await;
    put(&bench, cookie("b", "2")).await;
    let old = slot(&cookie("a", "1"));
    let rename = |name: &str| json!({ "cookie": cookie(name, "1"), "replaces": old });
    let problem = bench.call("cookies.put", rename("b")).await;
    assert_eq!(problem["field"], "name");
    let again = bench
        .call("cookies.put", json!({ "cookie": cookie("b", "9") }))
        .await;
    assert_eq!(again["field"], "name");
    assert_eq!(names(&bench).await, ["a=1", "b=2"]);
    assert_eq!(bench.call("cookies.put", rename("c")).await, Value::Null);
    assert_eq!(names(&bench).await, ["b=2", "c=1"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_box_is_named() {
    let bench = Bench::new().await;
    for (key, value, field) in [
        ("name", json!(" "), "name"),
        ("name", json!("a=b"), "name"),
        ("name", json!("__Host-a"), "name"),
        ("value", json!("a;b"), "value"),
        ("value", json!("a\r\nX: 1"), "value"),
        ("domain", json!(""), "domain"),
        ("domain", json!("a b"), "domain"),
        ("domain", json!("https://a.test"), "domain"),
        ("path", json!("x"), "path"),
        ("expires", json!(1000), "expires"),
    ] {
        let mut draft = cookie("a", "1");
        draft[key] = value.clone();
        let problem = bench.call("cookies.put", json!({ "cookie": draft })).await;
        assert_eq!(problem["field"], field, "{key} = {value}");
        assert!(!problem["message"].as_str().unwrap().is_empty());
    }
    assert_eq!(names(&bench).await, [""; 0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cookie_that_cannot_reach_subdomains_is_refused_instead_of_narrowed() {
    let bench = Bench::new().await;
    for domain in ["localhost", "127.0.0.1", "co.uk"] {
        let mut narrow = cookie("a", "1");
        narrow["domain"] = json!(domain);
        put(&bench, narrow.clone()).await;
        let mut wide = narrow.clone();
        wide["hostOnly"] = json!(false);
        let params = json!({ "cookie": wide, "replaces": slot(&narrow) });
        let problem = bench.call("cookies.put", params).await;
        assert_eq!(problem["field"], "domain", "{domain}");
    }
    assert_eq!(names(&bench).await.len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn removed_cookies_come_back_as_they_were() {
    let bench = Bench::new().await;
    let mut shared = cookie("chung", "tiếng Việt 🍪");
    shared["domain"] = json!("Shop.Example");
    shared["hostOnly"] = json!(false);
    shared["secure"] = json!(true);
    shared["sameSite"] = json!("strict");
    shared["expires"] = json!(soon());
    put(&bench, shared.clone()).await;
    let mut deeper = shared.clone();
    deeper["path"] = json!("/sau");
    put(&bench, deeper).await;
    put(&bench, cookie("rieng", "1")).await;
    let before = bench.call("cookies.list", json!({})).await;
    assert_eq!(before[0]["domain"], "shop.example");
    let slots = json!({ "slots": [slot(&before[0]), slot(&before[2])] });
    let removed = bench.call("cookies.remove", slots).await;
    assert_eq!(removed.as_array().unwrap().len(), 2);
    assert_eq!(names(&bench).await.len(), 1);
    bench
        .call(
            "cookies.restore",
            json!({ "remove": [], "cookies": removed }),
        )
        .await;
    let after = bench.call("cookies.list", json!({})).await;
    for cookie in before.as_array().unwrap() {
        assert!(after.as_array().unwrap().contains(cookie), "{cookie}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pasting_can_be_undone() {
    let bench = Bench::new().await;
    put(&bench, cookie("a", "cu")).await;
    let paste = json!({ "text": "a=moi; b=2", "domain": "127.0.0.1" });
    let done = bench.call("cookies.paste", paste).await["done"].clone();
    assert_eq!(names(&bench).await, ["a=moi", "b=2"]);
    let undo = json!({ "remove": done["added"], "cookies": done["replaced"] });
    bench.call("cookies.restore", undo).await;
    assert_eq!(names(&bench).await, ["a=cu"]);
    let wrong = json!({ "text": "a=1; b", "domain": "127.0.0.1" });
    let answer = bench.call("cookies.paste", wrong).await;
    assert_eq!(answer["problem"]["field"], "text");
    assert_eq!(names(&bench).await, ["a=cu"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cookie_file_goes_out_and_comes_back() {
    let bench = Bench::new().await;
    let mut kept = cookie("a", "1");
    kept["expires"] = json!(soon());
    put(&bench, kept).await;
    let mut other = cookie("b", "2");
    other["domain"] = json!("b.test");
    put(&bench, other).await;
    let path = bench.data_dir().join("cookies.txt");
    fs::write(&path, "file cũ ai cũng đọc được").unwrap();
    let export = json!({ "path": path, "domain": "b.test" });
    assert_eq!(bench.call("cookies.export", export).await, 1);
    assert!(!fs::read_to_string(&path).unwrap().contains("127.0.0.1"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert_eq!(
        bench.call("cookies.export", json!({ "path": path })).await,
        2
    );
    let list = bench.call("cookies.list", json!({})).await;
    let slots: Vec<Value> = list.as_array().unwrap().iter().map(slot).collect();
    bench
        .call("cookies.remove", json!({ "slots": slots }))
        .await;
    let mut text = fs::read_to_string(&path).unwrap();
    text += "dòng hỏng\n";
    fs::write(&path, text).unwrap();
    let done = bench.call("cookies.import", json!({ "path": path })).await;
    assert_eq!(done["added"].as_array().unwrap().len(), 2);
    assert_eq!(done["skipped"][0]["line"], 5);
    assert_eq!(names(&bench).await.len(), 2);

    fs::write(&path, "không phải cookie").unwrap();
    let error = bench.fails("cookies.import", json!({ "path": path })).await;
    assert!(error.message.contains("line 1"), "{}", error.message);
    fs::write(&path, [0xff, 0xfe, 0]).unwrap();
    bench.fails("cookies.import", json!({ "path": path })).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn editing_while_requests_are_running_loses_nothing() {
    let mut replies = json!({});
    for number in 0..10 {
        let set = format!("may-chu-{number}=1; Path=/");
        replies[format!("/{number}")] =
            json!({ "delay": number * 5, "headers": [["Set-Cookie", set]] });
    }
    let server = Server::with_replies(&replies);
    let bench = Bench::new().await;
    let sending: Vec<_> = (0..10)
        .map(|number| {
            let (app, workspace) = (bench.app.clone(), bench.workspace.clone());
            let doc =
                json!({ "name": "", "method": "GET", "url": server.url(&format!("/{number}")) });
            let params = json!({ "send": number.to_string(), "request": { "doc": doc } });
            tokio::spawn(async move { app.call(Some(&workspace), "request.send", params).await })
        })
        .collect();
    for number in 0..10 {
        put(&bench, cookie(&format!("tay-{number}"), "1")).await;
        tokio::time::sleep(Duration::from_millis(3)).await;
    }
    for sent in sending {
        sent.await.unwrap().unwrap();
    }
    assert_eq!(names(&bench).await.len(), 20);
    // The copy on disk must be the latest too.
    let bench = bench.restart().await;
    assert_eq!(names(&bench).await.len(), 20);
}

/// Another process, like `s1post send`, writes into the machine store while the app is open.
fn kept_from_outside(bench: &Bench, name: &str, value: &str) {
    let db = s1post_local::Db::open_beside(
        &bench.data_dir().join(s1post_local::DATABASE),
        std::sync::Arc::new(s1post_local::FileKey(bench.data_dir().join("key"))),
    )
    .unwrap();
    let kept = db.cookies(&bench.workspace).unwrap();
    let mut kept: Value = kept.map_or_else(
        || json!({ "cookies": [] }),
        |text| serde_json::from_str(&text).unwrap(),
    );
    let list = kept["cookies"].as_array_mut().unwrap();
    list.retain(|one| one["key"] != name);
    list.push(json!({
        "key": name, "value": value, "domain": "127.0.0.1", "path": "/", "hostOnly": true,
    }));
    db.save_cookies(&bench.workspace, &kept).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn what_another_program_keeps_is_not_written_over() {
    let replies = json!({ "/vao": { "headers": [["Set-Cookie", "app=1; Path=/"]] } });
    let server = Server::with_replies(&replies);
    let bench = Bench::new().await;
    put(&bench, cookie("cu", "1")).await;

    kept_from_outside(&bench, "ngoai", "1");
    put(&bench, cookie("moi", "1")).await;
    let mut all = names(&bench).await;
    all.sort();
    assert_eq!(all, ["cu=1", "moi=1", "ngoai=1"]);

    // A cookie the app has not seen still goes with the next send.
    kept_from_outside(&bench, "sau", "1");
    let sent = send(&bench, server.url("/vao")).await;
    let header = sent.to_string();
    assert!(header.contains("sau=1"), "{header}");
    assert!(names(&bench).await.contains(&"sau=1".to_owned()));

    // One side changes a value, the other deletes another: both survive.
    kept_from_outside(&bench, "cu", "2");
    let old = cookie("moi", "1");
    bench
        .call("cookies.remove", json!({ "slots": [slot(&old)] }))
        .await;
    let left = names(&bench).await;
    assert!(left.contains(&"cu=2".to_owned()), "{left:?}");
    assert!(!left.contains(&"moi=1".to_owned()), "{left:?}");
}
