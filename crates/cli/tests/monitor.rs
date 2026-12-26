//! `s1post monitor` trên một workspace thật, với dữ liệu app nằm trong thư mục nhà giả.

mod support;

use std::{fs, sync::Arc, thread, time::Duration};

use s1post_local::{DATABASE, Db, FileKey};
use s1post_testkit::Reply;
use serde_json::Value;

use support::{Place, Ran};

fn workspace() -> Place {
    let place = Place::new();
    let put = |name: &str, text: &str| {
        let path = place.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    put("kho/s1post.yaml", "s1post: 1\nid: w1\nname: Cửa hàng\n");
    put(
        "kho/collections/don-hang/collection.yaml",
        "id: c1\nname: Đơn hàng\n",
    );
    for (order, id, name) in [(1, "r1", "Tạo đơn"), (2, "r2", "Xem đơn")] {
        put(
            &format!("kho/collections/don-hang/{id}.yaml"),
            &format!(
                "id: {id}\nname: {name}\norder: {order}\nmethod: GET\nurl: '{}'\nscripts:\n  afterResponse: \"console.log('trả lời', pm.response.code, {{ id: '{id}' }}); pm.test('tạo được', () => pm.response.to.have.status(200));\"\n",
                place.server.url(&format!("/{id}"))
            ),
        );
    }
    place
}

fn command(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(&["monitor"]);
    command
        .args(args)
        .current_dir(place.path("kho"))
        .env("S1POST_BACKGROUND", place.path("nen"));
    command.output().unwrap().into()
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

const SUMMARY: [&str; 15] = [
    "description",
    "enabled",
    "environment",
    "failures",
    "health",
    "id",
    "last",
    "name",
    "nextAt",
    "path",
    "problem",
    "removedAt",
    "running",
    "schedule",
    "targets",
];

const POINT: [&str; 14] = [
    "at",
    "average",
    "bad",
    "elapsed",
    "id",
    "items",
    "note",
    "outcome",
    "requests",
    "run",
    "slot",
    "tests",
    "testsFailed",
    "trigger",
];

fn sorted(all: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = all.iter().map(|one| (*one).to_owned()).collect();
    all.sort();
    all.dedup();
    all
}

#[test]
fn a_monitor_is_created_run_reviewed_and_removed_from_the_terminal() {
    let place = workspace();
    let created = command(
        &place,
        &[
            "create",
            "--collection",
            "Đơn hàng",
            "--schedule",
            "*/5 * * * *",
        ],
    )
    .exits(0);
    assert!(
        created.out.contains("Đã tạo monitor \"Đơn hàng\""),
        "{}",
        created.out
    );
    assert!(created.out.contains("background on"), "{}", created.out);
    assert!(
        created.out.contains("Kết quả: đạt. 2 request"),
        "{}",
        created.out
    );
    assert!(place.path("kho/monitors/don-hang.yaml").is_file());

    let list = command(&place, &["list", "--json"]).exits(0).json();
    assert_eq!(keys(&list[0]), sorted(&SUMMARY));
    assert_eq!(list[0]["health"], "healthy");

    place.server.reply("/r2", Reply::new(500));
    let failed = command(&place, &["run", "đơn hàng"]).exits(1);
    assert!(failed.out.contains("Xem đơn"), "{}", failed.out);
    assert!(failed.out.contains("500"), "{}", failed.out);
    command(&place, &["run", "Đơn hàng", "-x"]).exits(0);

    let runs = command(&place, &["runs", "Đơn hàng", "--json"])
        .exits(0)
        .json();
    assert_eq!(keys(&runs[0]), sorted(&POINT));
    assert_eq!(runs.as_array().unwrap().len(), 3);
    assert_eq!(runs[0]["trigger"], "cli");
    let bad = command(&place, &["runs", "Đơn hàng", "--failed-only", "--json"])
        .exits(0)
        .json();
    assert_eq!(bad.as_array().unwrap().len(), 2);

    let number = runs[0]["id"].to_string();
    let one = command(&place, &["runs", "get", &number, "--failed-only"]).exits(0);
    assert!(
        one.out.contains("Xem đơn") && !one.out.contains("Tạo đơn"),
        "{}",
        one.out
    );
    assert!(one.out.contains("hỏng: tạo được"), "{}", one.out);
    assert!(
        one.out.contains(r#"console: trả lời 500 {"id":"r2"}"#),
        "{}",
        one.out
    );
    let detail = command(&place, &["runs", "get", &number, "--json"])
        .exits(0)
        .json();
    assert_eq!(keys(&detail), ["monitor", "point", "requests"]);
    let request = &detail["requests"][0];
    assert_eq!(
        keys(request),
        sorted(&[
            "console",
            "elapsed",
            "errors",
            "iteration",
            "name",
            "outcome",
            "problem",
            "status",
            "tests",
        ])
    );
    assert_eq!(request["tests"][0]["state"], "passed");

    let metrics = command(&place, &["metrics", "Đơn hàng", "--json"])
        .exits(0)
        .json();
    assert_eq!(keys(&metrics), ["bins", "requests", "total"]);
    assert_eq!(
        keys(&metrics["total"]),
        ["average", "failed", "missed", "p95", "runs"]
    );
    assert_eq!(metrics["total"]["runs"], 3);

    command(
        &place,
        &[
            "update",
            "Đơn hàng",
            "--name",
            "Đơn",
            "-i",
            "Xem đơn",
            "-i",
            "Tạo đơn",
        ],
    )
    .exits(0);
    let detail = command(&place, &["get", "Đơn", "--json"]).exits(0).json();
    assert_eq!(
        detail["doc"]["run"]["order"],
        serde_json::json!(["r2", "r1"])
    );
    assert_eq!(detail["doc"]["known"].as_array().unwrap().len(), 2);
    let shown = command(&place, &["get", "Đơn"]).exits(0);
    assert!(shown.out.contains("*/5 * * * *"), "{}", shown.out);

    command(&place, &["pause", "Đơn"]).exits(0);
    command(&place, &["pause", "Đơn"]).exits(0);
    let paused = command(&place, &["list", "--state", "paused", "--json"]).exits(0);
    assert_eq!(paused.json().as_array().unwrap().len(), 1);
    command(&place, &["resume", "Đơn"]).exits(0);

    let refused = command(&place, &["delete", "Đơn"]).exits(2);
    assert!(refused.err.contains("--yes"), "{}", refused.err);
    command(&place, &["delete", "Đơn", "--yes"]).exits(0);
    command(&place, &["delete", "Đơn", "--yes"]).exits(0);
    assert!(!place.path("kho/monitors/don-hang.yaml").is_file());
    command(&place, &["restore", "Đơn"]).exits(0);
    command(&place, &["restore", "Đơn"]).exits(0);
    let back = command(&place, &["runs", "Đơn", "--json"]).exits(0).json();
    assert_eq!(back.as_array().unwrap().len(), 3);
}

#[test]
fn mistakes_are_named_and_change_nothing() {
    let place = workspace();
    for (args, said) in [
        (vec!["create"], "--collection"),
        (
            vec!["create", "--collection", "Không có"],
            "không có collection",
        ),
        (
            vec!["create", "--collection", "c1", "--schedule", "0 24 * * *"],
            "ô thứ hai",
        ),
        (vec!["run", "lạ"], "không có monitor"),
    ] {
        let ran = command(&place, &args).exits(2);
        assert!(ran.err.contains(said), "{args:?}: {}", ran.err);
    }
    assert!(!place.path("kho/monitors").exists());
    command(&place, &["create", "-i", "Tạo đơn", "--no-run-now"]).exits(0);
    let bare = command(&place, &["update", "Tạo đơn"]).exits(2);
    assert!(bare.err.contains("chưa nói cần sửa gì"), "{}", bare.err);
    assert_eq!(place.server.requests().len(), 0);
}

#[test]
fn the_clock_runs_due_monitors_and_background_runs_are_recorded_not_installed() {
    let place = workspace();
    command(
        &place,
        &[
            "create",
            "--collection",
            "c1",
            "--schedule",
            "* * * * *",
            "--no-run-now",
        ],
    )
    .exits(0);
    let silent = command(&place, &["background", "on"]).exits(1);
    assert!(silent.out.contains("chưa gọi"), "{}", silent.out);
    let commands = place.read("nen/lenh.txt");
    assert!(!commands.is_empty(), "{commands}");

    let next = (s1post_local::now() / 60_000 + 1) * 60_000 + 1000;
    command(&place, &["tick", "--at", &next.to_string()]).exits(0);
    let runs = command(&place, &["runs", "Đơn hàng", "--json"])
        .exits(0)
        .json();
    assert_eq!(runs.as_array().unwrap().len(), 1, "{runs}");
    assert_eq!(runs[0]["trigger"], "schedule");

    let status = command(&place, &["background", "status", "--json"])
        .exits(0)
        .json();
    assert_eq!(
        (&status["on"], &status["running"]),
        (&true.into(), &true.into())
    );
    command(&place, &["background", "off"]).exits(0);
}

#[test]
fn an_asynchronous_run_finishes_after_the_command_has_returned() {
    let place = workspace();
    command(&place, &["create", "--collection", "c1", "--no-run-now"]).exits(0);
    command(&place, &["run", "Đơn hàng", "--async"]).exits(0);
    for _ in 0..100 {
        let runs = command(&place, &["runs", "Đơn hàng", "--json"])
            .exits(0)
            .json();
        if runs[0]["outcome"] == "passed" {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!("lượt chạy tách riêng không xong");
}

#[test]
fn a_monitor_may_keep_a_copy_of_vault_items_to_run_while_the_vault_is_locked() {
    const VALUE: &str = "gia-tri-thu-cua-ket-9";
    let place = workspace();
    let data = place.path("data");
    let words = "mật khẩu két";
    let ran = |args: &[&str], password: Option<&str>| -> Ran {
        let mut command = place.command(args);
        command
            .current_dir(place.path("kho"))
            .env("S1POST_DATA", &data);
        if let Some(password) = password {
            command.env("S1POST_VAULT_PASSWORD", password);
        }
        support::feed(command, format!("{VALUE}\n").as_bytes())
    };
    ran(&["secret", "create", "khóa"], None).exits(0);
    let request = place.path("kho/collections/don-hang/r1.yaml");
    let mut text = fs::read_to_string(&request).unwrap();
    text.push_str("headers:\n- name: X-Khoa\n  value: '{{vault:khóa}}'\n");
    fs::write(&request, text).unwrap();
    let create = [
        "monitor",
        "create",
        "--collection",
        "Đơn hàng",
        "--no-run-now",
    ];
    ran(&create, None).exits(0);
    let db = Db::open_beside(&data.join(DATABASE), Arc::new(FileKey(data.join("key")))).unwrap();
    let key = db.vault_key().unwrap().unwrap();
    db.set_vault_password(&key, words, None).unwrap();

    let run = ["monitor", "run", "Đơn hàng"];
    ran(&run, None).exits(1);
    assert!(place.server.requests().is_empty());
    let shown = ran(&["monitor", "get", "Đơn hàng"], None).exits(0);
    assert!(shown.out.contains("s1post monitor vault"), "{}", shown.out);

    let keep = ["monitor", "vault", "Đơn hàng", "--keep", "khóa"];
    let closed = ran(&keep, None).exits(2);
    assert!(
        closed.err.contains("S1POST_VAULT_PASSWORD"),
        "{}",
        closed.err
    );
    let unasked = ran(&keep, Some(words)).exits(2);
    assert!(unasked.err.contains("--yes"), "{}", unasked.err);
    let kept = ran(&[&keep[..], &["--yes"]].concat(), Some(words)).exits(0);
    assert!(!kept.out.contains(VALUE), "{}", kept.out);

    ran(&run, None).exits(0);
    assert_eq!(place.server.requests()[0].header("x-khoa"), Some(VALUE));

    ran(&["monitor", "vault", "Đơn hàng", "--forget"], None).exits(0);
    ran(&run, None).exits(1);
}
