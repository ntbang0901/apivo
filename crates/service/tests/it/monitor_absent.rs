//! A monitor file breaks, vanishes or returns through Git while the clock keeps running.

use std::{fs, path::PathBuf};

use s1post_local::now;
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, request};

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

struct Alive {
    bench: Bench,
    server: Server,
    id: Value,
    file: PathBuf,
    text: String,
}

impl Alive {
    /// A monitor running every minute, enabled.
    async fn new() -> Self {
        let bench = Bench::new().await;
        let server = Server::start();
        let shop = bench
            .add(None, json!({ "kind": "collection", "name": "Đơn hàng" }))
            .await;
        bench
            .add(Some(&shop), request("Tạo đơn", server.url("/don")))
            .await;
        let schedule = json!({ "cron": "* * * * *", "timezone": "UTC" });
        let doc = json!({ "name": "Còn sống", "targets": [shop], "schedule": schedule });
        let saved = bench.call("monitor.save", json!({ "doc": doc })).await;
        let file = bench.root().join(saved["path"].as_str().unwrap());
        Self {
            text: fs::read_to_string(&file).unwrap(),
            id: json!({ "id": saved["id"] }),
            bench,
            server,
            file,
        }
    }

    async fn tick(&self, at: i64) {
        self.bench.app.tick(at).await.unwrap();
    }

    async fn call(&self, method: &str) -> Value {
        self.bench.call(method, self.id.clone()).await
    }

    /// Outcomes and notes, oldest first.
    async fn points(&self) -> Vec<(String, String)> {
        let params = json!({ "id": self.id["id"], "limit": 100 });
        let found = self.bench.call("monitor.points", params).await;
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        let all = found.as_array().unwrap().iter().rev();
        all.map(|point| (text(&point["outcome"]), text(&point["note"])))
            .collect()
    }

    async fn listed(&self) -> Value {
        self.bench.call("workspace.reload", json!({})).await;
        self.bench.call("monitor.list", json!({})).await[0].clone()
    }
}

/// Just after the next minute boundary.
fn soon() -> i64 {
    (now() / MINUTE + 1) * MINUTE + 1000
}

#[tokio::test(flavor = "multi_thread")]
async fn slots_passed_while_the_file_was_broken_are_not_blamed_on_the_machine() {
    let alive = Alive::new().await;
    let at = soon();
    fs::write(&alive.file, format!("{}<<<<<<< HEAD\n", alive.text)).unwrap();
    for minute in 0..10 {
        alive.tick(at + minute * MINUTE).await;
    }
    fs::write(&alive.file, &alive.text).unwrap();
    alive.tick(at + 10 * MINUTE).await;
    let points = alive.points().await;
    let outcomes: Vec<&str> = points.iter().map(|(outcome, _)| outcome.as_str()).collect();
    assert_eq!(outcomes, ["blocked", "passed"], "{points:?}");
    assert!(points[0].1.contains("line "), "{points:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn slots_passed_while_the_file_was_gone_are_not_blamed_on_the_machine() {
    let alive = Alive::new().await;
    let at = soon();
    fs::remove_file(&alive.file).unwrap();
    alive.tick(at + 10 * MINUTE).await;
    fs::write(&alive.file, &alive.text).unwrap();
    alive.tick(at + 11 * MINUTE).await;
    assert_eq!(alive.points().await, [("passed".into(), String::new())]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_monitor_whose_file_git_brings_back_is_there_but_off() {
    let alive = Alive::new().await;
    let at = soon();
    alive.tick(at).await;
    alive.call("monitor.remove").await;
    fs::write(&alive.file, &alive.text).unwrap();
    let back = alive.listed().await;
    assert_eq!(
        (&back["removedAt"], &back["enabled"]),
        (&json!(null), &json!(false))
    );

    // Editing it does not tell it to run again.
    let file = alive.call("monitor.read").await;
    let params = json!({ "id": alive.id["id"], "doc": file["doc"], "revision": file["revision"] });
    let saved = alive.bench.call("monitor.save", params).await;
    assert_eq!(saved["enabled"], false);
    alive.tick(at + 5 * MINUTE).await;
    assert_eq!(alive.server.requests().len(), 1);

    let params = json!({ "id": alive.id["id"], "on": true });
    let on = alive.bench.call("monitor.enable", params).await;
    assert_eq!(on["enabled"], true);
    alive.tick(at + 6 * MINUTE).await;
    assert_eq!(alive.server.requests().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn results_are_kept_when_the_file_is_back_before_the_trash_is_emptied() {
    let alive = Alive::new().await;
    let at = soon();
    alive.tick(at).await;
    alive.call("monitor.remove").await;
    fs::write(&alive.file, &alive.text).unwrap();
    alive.tick(at + 40 * DAY).await;
    assert_eq!(alive.points().await.len(), 1);
    assert_eq!(alive.listed().await["enabled"], false);

    alive.call("monitor.remove").await;
    alive.tick(at + 80 * DAY).await;
    assert!(alive.points().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_that_never_comes_is_said_so() {
    let alive = Alive::new().await;
    let never = alive.text.replace("* * * * *", "0 0 31 2 *");
    assert_ne!(never, alive.text);
    fs::write(&alive.file, never).unwrap();
    let why = "this schedule never comes due";
    assert_eq!(alive.listed().await["problem"], why);
    for minute in 0..3 {
        alive.tick(soon() + minute * MINUTE).await;
    }
    assert_eq!(alive.points().await, [("blocked".into(), why.into())]);
}
