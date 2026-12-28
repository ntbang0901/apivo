//! Monitors run on an injected clock, so no test waits for the next minute.

use std::{fs, path::Path, time::Duration};

use s1post_local::now;
use s1post_service::{AppEvent, PointOutcome};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

const MINUTE: i64 = 60_000;

/// Just after the next minute boundary: exactly one slot of a per-minute schedule has passed.
fn next_slot() -> i64 {
    (now() / MINUTE + 1) * MINUTE + 1000
}

struct Watched {
    bench: Bench,
    server: Server,
    collection: String,
}

impl Watched {
    async fn new() -> Self {
        let bench = Bench::new().await;
        let server = Server::start();
        let collection = bench
            .add(None, json!({ "kind": "collection", "name": "Đơn hàng" }))
            .await;
        let checked = json!({
            "kind": "request", "name": "Tạo đơn", "method": "GET", "url": server.url("/don"),
            "scripts": { "afterResponse": "pm.test('tạo được', () => pm.response.to.have.status(200));" },
        });
        bench.add(Some(&collection), checked).await;
        Self {
            bench,
            server,
            collection,
        }
    }

    fn doc(&self) -> Value {
        json!({
            "name": "Còn sống",
            "targets": [self.collection],
            "schedule": { "cron": "* * * * *", "timezone": "UTC" },
        })
    }

    async fn monitor(&self, doc: Value) -> String {
        let saved = self.bench.call("monitor.save", json!({ "doc": doc })).await;
        saved["id"].as_str().unwrap().into()
    }

    /// The runs, oldest first.
    async fn points(&self, monitor: &str) -> Vec<Value> {
        points(&self.bench, monitor).await
    }

    async fn outcomes(&self, monitor: &str) -> Vec<String> {
        let points = self.points(monitor).await;
        points
            .iter()
            .map(|point| point["outcome"].as_str().unwrap().to_owned())
            .collect()
    }

    async fn tick(&self, at: i64) {
        self.bench.app.tick(at).await.unwrap();
    }

    async fn summary(&self, monitor: &str) -> Value {
        let list = self.bench.call("monitor.list", json!({})).await;
        let found = list.as_array().unwrap().iter();
        found
            .into_iter()
            .find(|one| one["id"] == monitor)
            .cloned()
            .unwrap()
    }
}

async fn points(bench: &Bench, monitor: &str) -> Vec<Value> {
    let params = json!({ "id": monitor, "limit": 1000 });
    let found = bench.call("monitor.points", params).await;
    let mut found = found.as_array().unwrap().clone();
    found.reverse();
    found
}

#[tokio::test(flavor = "multi_thread")]
async fn a_due_monitor_runs_exactly_once() {
    let watched = Watched::new().await;
    let monitor = watched.monitor(watched.doc()).await;
    let at = next_slot();
    watched.tick(at).await;
    watched.tick(at).await;
    let points = watched.points(&monitor).await;
    assert_eq!(points.len(), 1, "{points:?}");
    assert_eq!(points[0]["outcome"], "passed");
    assert_eq!(points[0]["trigger"], "schedule");
    assert_eq!(points[0]["slot"], at - 1000);
    assert_eq!(
        (&points[0]["requests"], &points[0]["tests"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(watched.server.requests().len(), 1);

    let summary = watched.summary(&monitor).await;
    assert_eq!(summary["health"], "healthy");
    assert_eq!(summary["enabled"], true);
    assert!(summary["nextAt"].as_i64().unwrap() > now());
    let runs = watched.bench.call("run.list", json!({})).await;
    assert_eq!(
        runs,
        json!([]),
        "monitor runs do not enter the user's history"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failing_server_makes_the_monitor_unhealthy_until_it_recovers() {
    let watched = Watched::new().await;
    let monitor = watched.monitor(watched.doc()).await;
    watched.server.reply("/don", Reply::new(500));
    watched.tick(next_slot()).await;
    watched.tick(next_slot() + MINUTE).await;
    let summary = watched.summary(&monitor).await;
    assert_eq!(
        (&summary["health"], &summary["failures"]),
        (&json!("unhealthy"), &json!(2))
    );
    let last = &summary["last"];
    assert_eq!(
        (&last["outcome"], &last["testsFailed"]),
        (&json!("failed"), &json!(1))
    );
    assert_eq!(last["items"][0][1], 500);
    assert!(
        last["note"].as_str().unwrap().starts_with("Tạo đơn: "),
        "{last}"
    );

    watched.server.reply("/don", Reply::new(200));
    watched.tick(next_slot() + 2 * MINUTE).await;
    let summary = watched.summary(&monitor).await;
    assert_eq!(
        (&summary["health"], &summary["failures"]),
        (&json!("healthy"), &json!(0))
    );

    let params = json!({ "id": monitor, "from": 0, "to": now() + 10 * MINUTE, "bins": 4 });
    let metrics = watched.bench.call("monitor.metrics", params).await;
    assert_eq!(
        (&metrics["total"]["runs"], &metrics["total"]["failed"]),
        (&json!(3), &json!(2))
    );
    assert_eq!(metrics["requests"][0]["name"], "Tạo đơn");
    assert_eq!(metrics["requests"][0]["failed"], 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn missed_slots_are_recorded_and_caught_up_once() {
    let watched = Watched::new().await;
    let monitor = watched.monitor(watched.doc()).await;
    watched.tick(next_slot() + 11 * MINUTE).await;
    assert_eq!(watched.outcomes(&monitor).await, ["missed", "passed"]);
    let missed = &watched.points(&monitor).await[0];
    assert!(
        missed["note"]
            .as_str()
            .unwrap()
            .starts_with("missed 12 runs"),
        "{missed}"
    );
    assert_eq!(watched.server.requests().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_that_skips_missed_slots_waits_for_the_next() {
    let watched = Watched::new().await;
    let mut doc = watched.doc();
    doc["schedule"]["missed"] = json!("skip");
    let monitor = watched.monitor(doc).await;
    watched.tick(next_slot() + 11 * MINUTE).await;
    assert_eq!(watched.outcomes(&monitor).await, ["missed"]);
    assert_eq!(watched.server.requests().len(), 0);
    assert_eq!(watched.summary(&monitor).await["health"], "unknown");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_that_came_with_the_files_is_off_until_turned_on() {
    let watched = Watched::new().await;
    let dir = watched.bench.root().join("monitors");
    fs::create_dir_all(&dir).unwrap();
    let text = format!(
        "id: tu-git\ntargets: [{}]\nschedule: {{ cron: '* * * * *', timezone: UTC }}\n",
        watched.collection
    );
    let mut events = watched.bench.app.events();
    fs::write(dir.join("tu-git.yaml"), text).unwrap();
    heard(&mut events, |event| {
        matches!(event, AppEvent::MonitorsChanged)
    })
    .await;
    assert_eq!(watched.summary("tu-git").await["enabled"], false);
    watched.tick(next_slot()).await;
    assert!(watched.points("tu-git").await.is_empty());

    watched
        .bench
        .call("monitor.enable", json!({ "id": "tu-git", "on": true }))
        .await;
    watched.tick(next_slot()).await;
    assert_eq!(watched.outcomes("tu-git").await, ["passed"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_added_after_pinning_does_not_run_on_its_own() {
    let watched = Watched::new().await;
    let saved = watched
        .bench
        .call("monitor.save", json!({ "doc": watched.doc(), "pin": true }))
        .await;
    let monitor = saved["id"].as_str().unwrap();
    let url = watched.server.url("/moi");
    watched
        .bench
        .add(Some(&watched.collection), request("Xóa đơn", url))
        .await;
    watched.tick(next_slot()).await;
    assert_eq!(watched.server.trail(), "/don");
    let changes = watched
        .bench
        .call("monitor.changes", json!({ "id": monitor }))
        .await;
    assert_eq!(changes["added"][0]["name"], "Xóa đơn");
    assert_eq!(changes["removed"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn runs_of_a_monitor_do_not_push_out_the_runs_made_by_hand() {
    let watched = Watched::new().await;
    watched
        .bench
        .call("settings.change", json!({ "change": { "runs": { "keep": 1 }, "monitors": { "keepRuns": 3, "keepBad": 1 } } }))
        .await;
    let params = json!({ "targets": [watched.collection], "config": {} });
    let mine = crate::support::runs::run(&watched.bench, params).await;
    let monitor = watched.monitor(watched.doc()).await;
    for _ in 0..6 {
        let point = watched
            .bench
            .app
            .run_monitor(&watched.bench.workspace, &monitor, String::new(), None)
            .await
            .unwrap();
        assert_eq!(point.outcome, PointOutcome::Passed);
    }
    let runs = watched.bench.call("run.list", json!({})).await;
    assert_eq!(runs.as_array().unwrap().len(), 1);
    assert_eq!(runs[0]["id"], mine["entry"]["id"]);
    let points = watched.points(&monitor).await;
    assert_eq!(points.len(), 6);
    let open = |run: &Value| {
        let params = json!({ "run": run });
        watched
            .bench
            .app
            .call(Some(&watched.bench.workspace), "run.open", params)
    };
    assert!(
        open(&points[0]["run"]).await.is_err(),
        "old details have been cleaned up"
    );
    let newest = open(&points[5]["run"]).await.unwrap();
    assert_eq!(newest["entry"]["monitor"], monitor);
    assert_eq!(newest["entry"]["trigger"], "cli");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_monitor_comes_back_with_its_results() {
    let watched = Watched::new().await;
    let monitor = watched.monitor(watched.doc()).await;
    watched.tick(next_slot()).await;
    let id = json!({ "id": monitor });
    watched.bench.call("monitor.remove", id.clone()).await;
    assert!(!watched.bench.files().contains("Còn sống"));
    let removed = watched.summary(&monitor).await;
    assert!(removed["removedAt"].is_i64());
    assert_eq!(removed["name"], "Còn sống");
    watched.tick(next_slot() + MINUTE).await;
    assert_eq!(watched.server.requests().len(), 1);

    watched.bench.call("monitor.restore", id.clone()).await;
    watched.bench.call("monitor.restore", id).await;
    let back = watched.summary(&monitor).await;
    assert_eq!(
        (&back["enabled"], &back["removedAt"]),
        (&json!(true), &json!(null))
    );
    assert_eq!(watched.outcomes(&monitor).await, ["passed"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_cannot_be_read_is_reported_once_per_missed_time() {
    let watched = Watched::new().await;
    let monitor = watched.monitor(watched.doc()).await;
    let away = watched.bench.dir().join("di-cho-khac");
    fs::rename(watched.bench.root(), &away).unwrap();
    watched.tick(next_slot()).await;
    watched.tick(next_slot() + MINUTE).await;
    fs::rename(&away, watched.bench.root()).unwrap();
    let points = watched.points(&monitor).await;
    assert_eq!(points.len(), 1, "{points:?}");
    assert_eq!(points[0]["outcome"], "blocked");
    assert!(
        points[0]["note"]
            .as_str()
            .unwrap()
            .contains("cannot find a workspace")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn running_in_the_background_is_only_reported_once_the_system_calls() {
    let home = tempfile::tempdir().unwrap();
    let bench = Bench::with(|_, options| {
        options.program = Some("/Applications/s1post & thử.app/s1post".into());
    })
    .await;
    bench.app.use_background(home.path().to_owned());
    let off = bench.call("background.status", json!({})).await;
    assert_eq!(
        (&off["supported"], &off["on"]),
        (&json!(true), &json!(false))
    );

    let silent = bench.call("background.on", json!({})).await;
    assert_eq!(
        (&silent["on"], &silent["running"]),
        (&json!(true), &json!(false))
    );
    assert!(silent["note"].is_string(), "{silent}");

    let app = bench.app.clone();
    let calling = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        app.tick(now()).await.unwrap();
    });
    let running = bench.call("background.on", json!({})).await;
    calling.await.unwrap();
    assert_eq!(running["running"], true, "{running}");

    let file = running["file"].as_str().unwrap();
    let written = fs::read_to_string(file).unwrap();
    assert!(written.contains("s1post"), "{written}");
    if cfg!(target_os = "macos") {
        assert!(written.contains("s1post &amp; thử.app"), "{written}");
        let lint = std::process::Command::new("plutil")
            .args(["-lint", file])
            .status()
            .unwrap();
        assert!(lint.success());
    }
    let after = bench.call("background.off", json!({})).await;
    assert_eq!(
        (&after["on"], Path::new(file).exists()),
        (&json!(false), false)
    );
}

/// Every byte in the data directory, to check no secret value sits in plain text.
fn everything_in(dir: &Path, wanted: &str) -> bool {
    fs::read_dir(dir).unwrap().flatten().any(|entry| {
        let path = entry.path();
        match path.is_dir() {
            true => everything_in(&path, wanted),
            false => fs::read(&path).is_ok_and(|bytes| {
                bytes
                    .windows(wanted.len())
                    .any(|part| part == wanted.as_bytes())
            }),
        }
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_vault_blocks_the_monitor_until_it_may_keep_a_copy() {
    let watched = Watched::new().await;
    let bench = &watched.bench;
    let first = "gia-tri-cu-0918273";
    let second = "gia-tri-moi-5647382";
    let item = bench
        .call("vault.add", json!({ "name": "ma-kho", "value": first }))
        .await;
    let password = "mật khẩu két đủ dài";
    bench
        .call("vault.setPassword", json!({ "password": password }))
        .await;
    bench.call("vault.lock", json!({})).await;
    let asking = json!({
        "kind": "request", "name": "Hỏi kho", "method": "GET",
        "url": watched.server.url("/kho"),
        "headers": [{ "name": "X-Ma", "value": "{{vault:ma-kho}}" }],
    });
    let request = bench.add(Some(&watched.collection), asking).await;
    let mut doc = watched.doc();
    doc["targets"] = json!([request]);
    let monitor = watched.monitor(doc).await;
    let mut events = bench.app.events();

    let unlock = json!({ "words": password, "recovery": false });
    let lock = json!({});
    watched.tick(next_slot()).await;
    let blocked = watched.points(&monitor).await;
    assert_eq!(blocked[0]["outcome"], "blocked", "{blocked:?}");
    assert!(
        blocked[0]["note"].as_str().unwrap().contains("ma-kho"),
        "{blocked:?}"
    );
    assert_eq!(watched.server.requests().len(), 0);
    let check = bench.call("monitor.check", json!({ "id": monitor })).await;
    assert_eq!(check[0]["kind"], "vaultLocked", "{check}");

    bench.call("vault.unlock", unlock.clone()).await;
    let allow = json!({ "id": monitor, "names": ["ma-kho"] });
    bench.call("monitor.allowVault", allow).await;
    let read = bench.call("monitor.read", json!({ "id": monitor })).await;
    assert_eq!(read["vaultCopies"], json!(["ma-kho"]));
    bench.call("vault.lock", lock.clone()).await;
    watched.tick(next_slot() + MINUTE).await;
    assert_eq!(watched.server.requests()[0].header("X-Ma"), Some(first));

    bench.call("vault.unlock", unlock).await;
    let id = &item["id"];
    bench
        .call("vault.setValue", json!({ "id": id, "value": second }))
        .await;
    bench.call("vault.lock", lock).await;
    watched.tick(next_slot() + 2 * MINUTE).await;
    assert_eq!(watched.server.requests()[1].header("X-Ma"), Some(second));

    bench
        .call("monitor.forgetVault", json!({ "id": monitor }))
        .await;
    watched.tick(next_slot() + 3 * MINUTE).await;
    assert_eq!(
        watched.outcomes(&monitor).await,
        ["blocked", "passed", "passed", "blocked"]
    );
    assert_eq!(watched.server.requests().len(), 2);

    let pause = Duration::from_millis(50);
    while let Ok(Some(envelope)) = tokio::time::timeout(pause, events.next()).await {
        assert!(!matches!(envelope.event, AppEvent::Asked { .. }));
    }
    let shown = json!(watched.points(&monitor).await).to_string();
    for value in [first, second] {
        assert!(!shown.contains(value));
        assert!(!bench.files().contains(value));
        assert!(!everything_in(&bench.data_dir(), value));
    }
}
