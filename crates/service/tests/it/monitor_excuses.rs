//! A scheduled run failing because the machine was offline or asleep is not a server failure.

use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use s1post_local::now;
use s1post_service::Conditions;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

const MINUTE: i64 = 60_000;
/// Nobody listens on port 1, so the request never reaches a server.
const NOBODY: &str = "http://127.0.0.1:1/don";

fn next_slot() -> i64 {
    (now() / MINUTE + 1) * MINUTE + 1000
}

/// Schedules follow real minutes, so a test starting near a minute's end would see one more missed
/// run.
async fn away_from_minute_end() {
    const ROOM: i64 = 15_000;
    let left = MINUTE - now() % MINUTE;
    if left < ROOM {
        tokio::time::sleep(Duration::from_millis(left as u64 + 50)).await;
    }
}

async fn scheduled(bench: &Bench, url: &str) -> Value {
    away_from_minute_end().await;
    let doc = json!({ "kind": "collection", "name": "Đơn hàng" });
    let shop = bench.add(None, doc).await;
    bench.add(Some(&shop), request("Đơn", url.to_owned())).await;
    let schedule = json!({ "cron": "* * * * *", "timezone": "UTC" });
    let doc = json!({ "name": "Đêm", "targets": [shop], "schedule": schedule });
    bench.call("monitor.save", json!({ "doc": doc })).await["id"].clone()
}

/// Oldest first.
async fn outcomes(bench: &Bench, id: &Value) -> Vec<String> {
    let found = bench.call("monitor.points", json!({ "id": id })).await;
    let points = found.as_array().unwrap().iter().rev();
    points
        .map(|point| point["outcome"].as_str().unwrap().to_owned())
        .collect()
}

async fn health(bench: &Bench) -> (Value, Value) {
    let list = bench.call("monitor.list", json!({})).await;
    (list[0]["health"].clone(), list[0]["failures"].clone())
}

fn machine(bench: &Bench, conditions: Conditions) -> Arc<Conditions> {
    let conditions = Arc::new(conditions);
    bench.app.use_conditions(conditions.clone());
    conditions
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_fails_because_there_is_no_network_is_not_counted_against_the_server() {
    let bench = Bench::new().await;
    let fake = machine(&bench, Conditions::default());
    fake.offline.store(true, Ordering::SeqCst);
    let id = scheduled(&bench, NOBODY).await;

    bench.app.tick(next_slot()).await.unwrap();

    assert_eq!(outcomes(&bench, &id).await, ["offline"]);
    assert_eq!(health(&bench).await, (json!("unknown"), json!(0)));
    // Statistics do not blame the request either.
    let span = json!({ "id": id, "from": 0, "to": next_slot() + MINUTE, "bins": 1 });
    let metrics = bench.call("monitor.metrics", span).await;
    assert_eq!(metrics["total"]["failed"], 0);
    assert_eq!(metrics["requests"], json!([]));

    // Online again yet still unable to send is a real failure.
    fake.offline.store(false, Ordering::SeqCst);
    bench.app.tick(next_slot() + MINUTE).await.unwrap();
    assert_eq!(outcomes(&bench, &id).await, ["offline", "error"]);
    assert_eq!(health(&bench).await, (json!("unhealthy"), json!(1)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_the_machine_slept_through_is_noted_and_run_once_more() {
    let bench = Bench::new().await;
    let fake = machine(&bench, Conditions::default());
    fake.naps.store(5, Ordering::SeqCst);
    let id = scheduled(&bench, NOBODY).await;

    bench.app.tick(next_slot()).await.unwrap();

    // Sleeping again still reruns only once.
    assert_eq!(outcomes(&bench, &id).await, ["slept", "slept"]);
    assert_eq!(health(&bench).await, (json!("unknown"), json!(0)));

    fake.naps.store(1, Ordering::SeqCst);
    bench.app.tick(next_slot() + MINUTE).await.unwrap();
    assert_eq!(
        outcomes(&bench, &id).await,
        ["slept", "slept", "slept", "error"]
    );
    assert_eq!(health(&bench).await, (json!("unhealthy"), json!(1)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_waits_for_the_network_to_come_up() {
    let server = Server::start();
    let bench = Bench::new().await;
    let fake = machine(
        &bench,
        Conditions {
            network_wait: Duration::from_secs(20),
            ..Conditions::default()
        },
    );
    fake.offline.store(true, Ordering::SeqCst);
    let id = scheduled(&bench, &server.url("/don")).await;

    let waking = Instant::now();
    let coming = fake.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        coming.offline.store(false, Ordering::SeqCst);
    });
    bench.app.tick(next_slot()).await.unwrap();

    assert!(waking.elapsed() >= Duration::from_millis(500));
    assert_eq!(outcomes(&bench, &id).await, ["passed"]);
}

/// Runs one tick in a separate "process" and kills it after `alive`.
async fn killed_tick(app: s1post_service::App, at: i64, alive: Duration) {
    tokio::task::spawn_blocking(move || {
        let process = tokio::runtime::Runtime::new().unwrap();
        let cut = process.block_on(async { tokio::time::timeout(alive, app.tick(at)).await });
        assert!(
            cut.is_err(),
            "the tick must still be waiting when it is turned off"
        );
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slot_is_not_lost_when_the_process_dies_while_waiting_for_the_network() {
    let server = Server::start();
    let bench = Bench::new().await;
    let fake = machine(
        &bench,
        Conditions {
            network_wait: Duration::from_secs(30),
            ..Conditions::default()
        },
    );
    fake.offline.store(true, Ordering::SeqCst);
    let id = scheduled(&bench, &server.url("/don")).await;
    let slot = next_slot();

    killed_tick(bench.app.clone(), slot, Duration::from_secs(1)).await;
    let bench = bench.restart().await;
    machine(&bench, Conditions::default());
    bench.app.tick(slot + 1000).await.unwrap();

    assert_eq!(outcomes(&bench, &id).await, ["passed"]);
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_paused_while_it_waits_for_the_network_does_not_run() {
    let server = Server::start();
    let bench = Bench::new().await;
    let fake = machine(
        &bench,
        Conditions {
            network_wait: Duration::from_secs(20),
            ..Conditions::default()
        },
    );
    fake.offline.store(true, Ordering::SeqCst);
    let id = scheduled(&bench, &server.url("/don")).await;
    let app = bench.app.clone();
    let slot = next_slot();
    let tick = tokio::spawn(async move { app.tick(slot).await });
    tokio::time::sleep(Duration::from_millis(500)).await;

    bench
        .call("monitor.enable", json!({ "id": id, "on": false }))
        .await;
    fake.offline.store(false, Ordering::SeqCst);
    tick.await.unwrap().unwrap();

    assert_eq!(outcomes(&bench, &id).await, Vec::<String>::new());
    assert_eq!(server.requests().len(), 0);
}

/// A run queued for its turn is not yet "the previous run had not finished".
#[tokio::test(flavor = "multi_thread")]
async fn a_run_waiting_for_its_turn_does_not_blame_a_later_miss_on_an_unfinished_run() {
    let server = Server::start();
    server.reply("/cham", Reply::new(200).delay(Duration::from_secs(1)));
    let bench = Bench::new().await;
    let mut ids = vec![];
    for _ in 0..9 {
        ids.push(scheduled(&bench, &server.url("/cham")).await);
    }
    let slot = next_slot();
    bench.app.tick(slot).await.unwrap();

    bench.app.tick(slot + 10 * MINUTE).await.unwrap();

    for id in &ids {
        assert_eq!(outcomes(&bench, id).await, ["passed", "missed", "passed"]);
        let points = bench.call("monitor.points", json!({ "id": id })).await;
        let note = points[1]["note"].as_str().unwrap();
        assert!(note.contains("off or asleep"), "{note}");
    }
}

/// A background process surviving sleep must still follow wall time: the monotonic clock stands
/// still during sleep, and trusting it loses the sleep without anyone knowing.
#[tokio::test(flavor = "multi_thread")]
async fn slots_slept_through_while_a_run_is_still_going_are_noted() {
    let server = Server::start();
    server.reply("/cham", Reply::new(200).delay(Duration::from_secs(3)));
    let bench = Bench::new().await;
    let fake = machine(&bench, Conditions::default());
    scheduled(&bench, &server.url("/cham")).await;
    let quick = scheduled(&bench, &server.url("/nhanh")).await;
    let asleep = fake.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(1)).await;
        asleep.asleep.store(10 * MINUTE, Ordering::SeqCst);
    });

    bench.app.tick(next_slot()).await.unwrap();

    assert_eq!(
        outcomes(&bench, &quick).await,
        ["passed", "missed", "passed"]
    );
    let points = bench.call("monitor.points", json!({ "id": quick })).await;
    let note = points[1]["note"].as_str().unwrap();
    assert!(note.starts_with("missed 10 runs"), "{note}");
}

/// The background process is kept alive by a long run. With background runs off it must start no
/// new one: crontab and systemd cannot stop a called process.
#[tokio::test(flavor = "multi_thread")]
async fn a_tick_still_running_starts_nothing_once_the_background_is_turned_off() {
    let server = Server::start();
    server.reply("/cham", Reply::new(200).delay(Duration::from_secs(4)));
    let bench = Bench::with(|_, options| options.program = Some("/opt/s1post".into())).await;
    let fake = machine(&bench, Conditions::default());
    let home = tempfile::tempdir().unwrap();
    bench.app.use_background(home.path().to_owned());
    scheduled(&bench, &server.url("/cham")).await;
    let quick = scheduled(&bench, &server.url("/nhanh")).await;
    bench.call("background.on", json!({})).await;
    let app = bench.app.clone();
    let tick = tokio::spawn(async move { app.tick(next_slot()).await });
    tokio::time::sleep(Duration::from_secs(1)).await;

    bench.call("background.off", json!({})).await;
    fake.asleep.store(10 * MINUTE, Ordering::SeqCst);
    tick.await.unwrap().unwrap();

    assert_eq!(outcomes(&bench, &quick).await, ["passed"]);
}

/// A slot claimed and then failed needs a run saying so, or it vanishes without trace.
#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_that_cannot_start_is_recorded_as_blocked() {
    let server = Server::start();
    let bench = Bench::new().await;
    let id = scheduled(&bench, &server.url("/don")).await;
    std::fs::write(bench.data_dir().join("key"), "hỏng").unwrap();

    bench.app.tick(next_slot()).await.unwrap();

    assert_eq!(outcomes(&bench, &id).await, ["blocked"]);
    let points = bench.call("monitor.points", json!({ "id": id })).await;
    let note = points[0]["note"].as_str().unwrap();
    assert!(note.contains("encryption key"), "{note}");
    assert_eq!(server.requests().len(), 0);
}
