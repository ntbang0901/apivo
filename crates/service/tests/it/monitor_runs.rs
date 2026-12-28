//! Scheduled runs send requests like manual ones: data files, file bodies, GraphQL, libraries in
//! scripts, OAuth tokens and the app's proxy.

use std::{fs, time::Duration};

use s1post_local::now;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

const MINUTE: i64 = 60_000;

/// Creates a per-minute monitor and moves the clock past `times` slots. Returns each run's outcome.
async fn scheduled(bench: &Bench, collection: &str, run: Value, times: i64) -> Vec<String> {
    scheduled_as(bench, collection, json!({ "run": run }), times).await
}

async fn scheduled_as(bench: &Bench, collection: &str, more: Value, times: i64) -> Vec<String> {
    let mut doc = json!({
        "name": "Đêm",
        "targets": [collection],
        "schedule": { "cron": "* * * * *", "timezone": "UTC" },
    });
    let more = more.as_object().unwrap().clone();
    doc.as_object_mut().unwrap().extend(more);
    let saved = bench.call("monitor.save", json!({ "doc": doc })).await;
    let first = (now() / MINUTE + 1) * MINUTE + 1000;
    for slot in 0..times {
        bench.app.tick(first + slot * MINUTE).await.unwrap();
    }
    let found = bench
        .call("monitor.points", json!({ "id": saved["id"] }))
        .await;
    let points = found.as_array().unwrap().iter();
    points
        .map(|point| point["outcome"].as_str().unwrap().to_owned())
        .collect()
}

async fn collection(bench: &Bench) -> String {
    let doc = json!({ "kind": "collection", "name": "Đơn hàng" });
    bench.add(None, doc).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_reads_the_files_and_libraries_its_requests_need() {
    let server = Server::start();
    let bench = Bench::new().await;
    fs::write(bench.root().join("khach.csv"), "ma\nk1\nk2\n").unwrap();
    fs::write(bench.root().join("don.bin"), "noi dung file").unwrap();
    let shop = collection(&bench).await;
    let mut upload = request("Gửi file", server.url("/tep?ma={{ma}}"));
    upload["method"] = "POST".into();
    upload["body"] = json!({ "type": "file", "file": "don.bin" });
    upload["scripts"] = json!({ "beforeRequest":
        "const _ = require('lodash'); pm.request.headers.add({ key: 'X-Hoa', value: _.toUpper(pm.iterationData.get('ma')) });" });
    bench.add(Some(&shop), upload).await;
    let mut ask = request("GraphQL", server.url("/graphql"));
    ask["method"] = "POST".into();
    ask["body"] = json!({ "type": "graphql", "query": "{ don(ma: \"{{ma}}\") { id } }" });
    bench.add(Some(&shop), ask).await;

    let run = json!({ "data": "khach.csv" });
    assert_eq!(scheduled(&bench, &shop, run, 1).await, ["passed"]);

    let sent = server.requests();
    let targets: Vec<&str> = sent.iter().map(|one| one.target()).collect();
    assert_eq!(
        targets,
        ["/tep?ma=k1", "/graphql", "/tep?ma=k2", "/graphql"]
    );
    assert_eq!(sent[0].header("x-hoa"), Some("K1"));
    assert!(sent[0].text().ends_with("noi dung file"));
    assert!(sent[3].text().contains("k2"), "{}", sent[3].text());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_gets_a_new_token_when_the_old_one_has_run_out() {
    let server = Server::start();
    let token = json!({ "access_token": "m1", "token_type": "Bearer", "expires_in": 1 });
    server.reply("/token", Reply::json(&token));
    let bench = Bench::new().await;
    let shop = collection(&bench).await;
    let mut login = request("Có token", server.url("/don"));
    login["auth"] = json!({
        "type": "oauth2", "grant_type": "client_credentials", "client_authentication": "body",
        "accessTokenUrl": server.url("/token"), "clientId": "app", "clientSecret": "b1mat-cua-app",
    });
    bench.add(Some(&shop), login).await;

    assert_eq!(
        scheduled(&bench, &shop, json!({}), 2).await,
        ["passed", "passed"]
    );

    let sent = server.requests();
    let targets: Vec<&str> = sent.iter().map(|one| one.target()).collect();
    assert_eq!(targets, ["/token", "/don", "/token", "/don"]);
    assert_eq!(sent[1].header("authorization"), Some("Bearer m1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_goes_through_the_proxy_set_in_the_app() {
    let proxy = Server::start();
    let bench = Bench::new().await;
    let shop = collection(&bench).await;
    let through = request("Qua proxy", "http://api.noi-bo.test/don");
    bench.add(Some(&shop), through).await;
    let (host, port) = proxy
        .host()
        .rsplit_once(':')
        .map(|(host, port)| (host.to_owned(), port.parse::<u16>().unwrap()))
        .unwrap();
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["proxy"] = json!({ "mode": "custom", "kind": "http", "host": host, "port": port });
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;

    assert_eq!(scheduled(&bench, &shop, json!({}), 1).await, ["passed"]);

    assert_eq!(proxy.requests()[0].target(), "http://api.noi-bo.test/don");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_sends_the_way_its_monitor_says() {
    let server = Server::start();
    server.reply("/hong", Reply::new(500));
    server.reply(
        "/doi",
        Reply::new(302).header("Location", server.url("/noi-moi")),
    );
    server.reply("/cham", Reply::text("xong").delay(Duration::from_secs(5)));
    let bench = Bench::new().await;

    let shop = collection(&bench).await;
    let mut broken = request("Hỏng", server.url("/hong"));
    broken["scripts"] = json!({ "afterResponse":
        "pm.test('được', () => pm.response.to.have.status(200));" });
    bench.add(Some(&shop), broken).await;
    bench
        .add(Some(&shop), request("Đổi chỗ", server.url("/doi")))
        .await;
    let more = json!({
        "run": { "retryTimes": 2, "delayMs": 300 },
        "send": { "followRedirects": false },
    });
    let started = now();
    assert_eq!(scheduled_as(&bench, &shop, more, 1).await, ["failed"]);
    assert!(
        now() - started >= 300,
        "there must be a pause between two requests"
    );
    let sent = server.requests();
    let targets: Vec<&str> = sent.iter().map(|one| one.target()).collect();
    assert_eq!(targets, ["/hong", "/hong", "/hong", "/doi"]);

    let slow = bench
        .add(None, json!({ "kind": "collection", "name": "Chậm" }))
        .await;
    bench
        .add(Some(&slow), request("Chờ mãi", server.url("/cham")))
        .await;
    let more = json!({ "run": { "timeoutMs": 500 } });
    let outcomes = scheduled_as(&bench, &slow, more, 1).await;
    assert_eq!(outcomes, ["timedOut"]);
}

/// There is only one background process, so a long run must not hold back other monitors.
#[tokio::test(flavor = "multi_thread")]
async fn a_slow_run_does_not_hold_back_the_monitor_that_comes_due_meanwhile() {
    let server = Server::start();
    server.reply("/cham", Reply::new(200).delay(Duration::from_secs(4)));
    let bench = Bench::new().await;
    let first = (now() / MINUTE + 1) * MINUTE;
    let mut monitors = vec![];
    for (name, path, cron) in [
        ("Chậm", "/cham", "* * * * *".to_owned()),
        (
            "Sau",
            "/nhanh",
            format!("{} * * * *", (first / MINUTE + 1) % 60),
        ),
    ] {
        let doc = json!({ "kind": "collection", "name": name });
        let shop = bench.add(None, doc).await;
        bench
            .add(Some(&shop), request(name, server.url(path)))
            .await;
        let schedule = json!({ "cron": cron, "timezone": "UTC" });
        let doc = json!({ "name": name, "targets": [shop], "schedule": schedule });
        let saved = bench.call("monitor.save", json!({ "doc": doc })).await;
        monitors.push(saved["id"].clone());
    }

    // One second before the second monitor's slot.
    bench.app.tick(first + MINUTE - 1000).await.unwrap();

    let mut first_of = vec![];
    for id in &monitors {
        let found = bench.call("monitor.points", json!({ "id": id })).await;
        let found = found.as_array().unwrap();
        let passed = found.iter().all(|point| point["outcome"] == "passed");
        assert!(passed && !found.is_empty(), "{found:?}");
        // Newest first.
        first_of.push(found.last().unwrap().clone());
    }
    let (slow, quick) = (&first_of[0], &first_of[1]);
    let slow_ended = slow["at"].as_i64().unwrap() + slow["elapsed"].as_i64().unwrap();
    assert!(quick["at"].as_i64().unwrap() < slow_ended, "{slow} {quick}");
}
