//! The integrated terminal, running a real shell.
#![cfg(unix)]

use std::{collections::HashMap, process::Command, time::Duration};

use base64::{Engine as _, prelude::BASE64_STANDARD};
use s1post_service::{ErrorCode, Shell};
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

use crate::support::Bench;

/// A window watching terminals, remembering how far it has received.
#[derive(Default)]
struct Window {
    seen: HashMap<String, u64>,
    screens: HashMap<String, Vec<u8>>,
    exits: HashMap<String, u64>,
    gone: Vec<String>,
    lost: bool,
}

impl Window {
    async fn read(&mut self, bench: &Bench) {
        let news = bench
            .call("terminal.read", json!({ "seen": self.seen }))
            .await;
        for part in news["parts"].as_array().unwrap() {
            let id = part["id"].as_str().unwrap().to_owned();
            let screen = self.screens.entry(id.clone()).or_default();
            BASE64_STANDARD
                .decode_vec(part["data"].as_str().unwrap(), screen)
                .unwrap();
            self.lost |= part["lost"].as_bool().unwrap();
            if let Some(code) = part["exit"].as_u64() {
                let before = self.exits.insert(id.clone(), code);
                assert_eq!(before, None, "the exit was reported twice");
            }
            self.seen.insert(id, part["next"].as_u64().unwrap());
        }
        for id in news["gone"].as_array().unwrap() {
            let id = id.as_str().unwrap().to_owned();
            self.seen.remove(&id);
            self.gone.push(id);
        }
    }

    fn text(&self, id: &str) -> String {
        let bytes = self.screens.get(id).map_or(&[][..], Vec::as_slice);
        String::from_utf8_lossy(bytes).into_owned()
    }

    /// Reads until `wanted` shows on the screen of `id`.
    async fn find<T>(&mut self, bench: &Bench, id: &str, wanted: impl Fn(&str) -> Option<T>) -> T {
        let reading = async {
            loop {
                if let Some(found) = wanted(&self.text(id)) {
                    return found;
                }
                self.read(bench).await;
            }
        };
        match timeout(Duration::from_secs(20), reading).await {
            Ok(found) => found,
            Err(_) => panic!(
                "waited forever and the screen only shows {:?}",
                self.text(id)
            ),
        }
    }

    async fn until(&mut self, bench: &Bench, id: &str, text: &str) {
        self.find(bench, id, |screen| screen.contains(text).then_some(()))
            .await;
    }
}

async fn start(bench: &Bench) -> String {
    let started = bench
        .call("terminal.start", json!({ "cols": 80, "rows": 24 }))
        .await;
    assert_eq!(started["name"], "sh");
    started["id"].as_str().unwrap().to_owned()
}

async fn enter(bench: &Bench, id: &str, line: &str) {
    let params = json!({ "id": id, "data": format!("{line}\r") });
    bench.call("terminal.write", params).await;
}

fn is_running(pid: &str) -> bool {
    Command::new("/bin/kill")
        .args(["-0", pid])
        .output()
        .unwrap()
        .status
        .success()
}

async fn ends(pid: &str) {
    let ending = async {
        while is_running(pid) {
            sleep(Duration::from_millis(20)).await;
        }
    };
    let ended = timeout(Duration::from_secs(5), ending).await;
    assert!(ended.is_ok(), "process {pid} is still running");
}

/// The shell's process ID.
async fn pid_of(bench: &Bench, window: &mut Window, id: &str) -> String {
    pid(bench, window, id, "shell", "$$").await
}

/// The value of shell variable `variable`, which is a process ID.
async fn pid(bench: &Bench, window: &mut Window, id: &str, label: &str, variable: &str) -> String {
    enter(bench, id, &format!("echo \"{label}<{variable}>\"")).await;
    let label = format!("{label}<");
    let printed = |screen: &str| {
        let (pid, _) = screen.rsplit_once(&label)?.1.split_once('>')?;
        pid.parse::<u32>().is_ok().then(|| pid.to_owned())
    };
    window.find(bench, id, printed).await
}

#[tokio::test]
async fn a_shell_runs_in_the_workspace_folder() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "echo thư mục $(basename $(pwd)), $((40 + 2))").await;
    window.until(&bench, &id, "thư mục kho, 42").await;
    enter(&bench, &id, "echo $TERM $COLORTERM $TERM_PROGRAM").await;
    window
        .until(&bench, &id, "xterm-256color truecolor s1post")
        .await;
}

#[cfg(unix)]
#[tokio::test]
async fn the_command_of_this_app_works_without_being_installed() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let bench = Bench::with(|dir, options| {
        let program = dir.join("s1post-app");
        fs::write(&program, "#!/bin/sh\necho \"lệnh của app: $1\"\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        // An old app copy was deleted and left this link behind.
        fs::create_dir_all(dir.join("may-nay/bin")).unwrap();
        std::os::unix::fs::symlink("/khong/con/s1post-app", dir.join("may-nay/bin/s1post"))
            .unwrap();
        options.shell = Shell::Program("/bin/sh".into());
        options.program = Some(program);
    })
    .await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "s1post chạy-thử").await;
    window.until(&bench, &id, "lệnh của app: chạy-thử").await;
}

#[tokio::test]
async fn a_window_only_gets_what_it_has_not_seen_and_a_new_one_gets_it_all() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "echo a$((1 + 1))a").await;
    window.until(&bench, &id, "a2a").await;

    let mut reloaded = Window::default();
    reloaded.until(&bench, &id, "a2a").await;

    window.screens.clear();
    enter(&bench, &id, "echo b$((1 + 2))b").await;
    window.until(&bench, &id, "b3b").await;
    assert!(!window.text(&id).contains("a2a"));
    assert!(!window.lost && !reloaded.lost);
    let listed = bench.call("terminal.list", json!({})).await;
    assert_eq!(listed, json!([{ "id": id, "name": "sh", "busy": false }]));
}

#[tokio::test]
async fn terminals_open_side_by_side_can_be_told_apart() {
    let bench = Bench::new().await;
    let size = json!({ "cols": 80, "rows": 24 });
    let mut names = Vec::new();
    let mut ids = Vec::new();
    for _ in 0..3 {
        let started = bench.call("terminal.start", size.clone()).await;
        names.push(started["name"].as_str().unwrap().to_owned());
        ids.push(started["id"].clone());
    }
    assert_eq!(names, ["sh", "sh 2", "sh 3"]);

    // Closing one does not rename the others.
    bench.call("terminal.close", json!({ "id": ids[1] })).await;
    let listed = bench.call("terminal.list", json!({})).await;
    assert_eq!([&listed[0]["name"], &listed[1]["name"]], ["sh", "sh 3"]);
    let started = bench.call("terminal.start", size).await;
    assert_eq!(started["name"], "sh 2");
}

#[tokio::test]
async fn resizing_the_window_reaches_the_shell() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "stty size").await;
    window.until(&bench, &id, "24 80").await;
    let size = json!({ "id": id, "cols": 100, "rows": 30 });
    bench.call("terminal.resize", size).await;
    enter(&bench, &id, "stty size").await;
    window.until(&bench, &id, "30 100").await;
}

#[tokio::test]
async fn the_exit_code_is_told_once() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "exit 3").await;
    while window.exits.is_empty() {
        window.read(&bench).await;
    }
    assert_eq!(window.exits[&id], 3);
    let more = timeout(Duration::from_millis(300), window.read(&bench)).await;
    assert!(more.is_err(), "nothing new, yet it still answers");

    bench.call("terminal.close", json!({ "id": id })).await;
    window.read(&bench).await;
    assert_eq!(window.gone, [id]);
    assert_eq!(bench.call("terminal.list", json!({})).await, json!([]));
}

#[tokio::test]
async fn a_job_left_in_the_background_does_not_hide_that_the_shell_has_ended() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "nohup sleep 30 & exit 0").await;
    let ending = async {
        while window.exits.is_empty() {
            window.read(&bench).await;
        }
    };
    timeout(Duration::from_secs(5), ending).await.unwrap();
    assert_eq!(window.exits[&id], 0);
}

#[tokio::test]
async fn closing_a_terminal_stops_what_runs_in_it() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "sleep 1000 & job=$!").await;
    let job = pid(&bench, &mut window, &id, "lệnh nền", "$job").await;
    let shell = pid_of(&bench, &mut window, &id).await;
    assert!(is_running(&job) && is_running(&shell));
    let closed = bench.call("terminal.close", json!({ "id": id })).await;
    assert_eq!(closed, json!(true));
    ends(&shell).await;
    ends(&job).await;
}

#[tokio::test]
async fn closing_a_terminal_does_not_run_what_was_typed_but_never_entered() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    // The shell lives a little longer after closing, long enough to run a half-typed line.
    enter(&bench, &id, "trap '' HUP").await;
    let shell = pid_of(&bench, &mut window, &id).await;
    let typed = json!({ "id": id, "data": "touch da-chay-$((1 + 1))" });
    bench.call("terminal.write", typed).await;
    window.until(&bench, &id, "touch da-chay-").await;
    bench.call("terminal.close", json!({ "id": id })).await;
    ends(&shell).await;
    // The writer is dropped on another thread, right after the shell ends.
    sleep(Duration::from_millis(200)).await;
    assert!(!bench.root().join("da-chay-2").exists());
}

#[tokio::test]
async fn a_shell_that_ignores_being_closed_is_still_stopped() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "trap '' HUP").await;
    let shell = pid_of(&bench, &mut window, &id).await;
    bench.call("terminal.close", json!({ "id": id })).await;
    ends(&shell).await;
}

#[tokio::test]
async fn a_running_command_is_only_stopped_when_the_user_agrees() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    enter(&bench, &id, "sh -c 'echo chạy; sleep 1000'").await;
    window.until(&bench, &id, "\nchạy").await;
    let shell = json!({ "id": id });
    assert_eq!(bench.call("terminal.close", shell).await, json!(false));
    let listed = bench.call("terminal.list", json!({})).await;
    assert_eq!(listed, json!([{ "id": id, "name": "sh", "busy": true }]));
    let agreed = json!({ "id": id, "force": true });
    assert_eq!(bench.call("terminal.close", agreed).await, json!(true));
    assert_eq!(bench.call("terminal.list", json!({})).await, json!([]));
}

#[tokio::test]
async fn closing_the_app_stops_every_shell() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    let shell = pid_of(&bench, &mut window, &id).await;
    drop(bench);
    ends(&shell).await;
}

#[tokio::test]
async fn closing_the_workspace_stops_only_its_own_shells() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let ours = start(&bench).await;
    let shell = pid_of(&bench, &mut window, &ours).await;

    let other = bench.root().with_file_name("khac");
    let params = json!({ "path": other, "name": "Khác" });
    let other = bench.call("workspace.create", params).await;
    let other = other["id"].as_str().unwrap();
    let call = |method: &'static str, params: Value| {
        let app = bench.app.clone();
        async move { app.call(Some(other), method, params).await.unwrap() }
    };
    assert_eq!(call("terminal.list", json!({})).await, json!([]));
    let size = json!({ "cols": 80, "rows": 24 });
    let theirs = call("terminal.start", size).await["id"].clone();

    bench.call("workspace.close", json!({})).await;
    ends(&shell).await;
    assert_eq!(call("terminal.list", json!({})).await[0]["id"], theirs);
}

/// A command printing 20 MB must arrive whole, although faster than the UI draws.
#[tokio::test]
async fn a_flood_of_output_waits_for_the_window_that_reads_it() {
    const LINES: usize = 300_000;
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    let line = "mười hai con giáp cùng chạy qua đồng";
    let flood = format!("yes '{line}' | head -{LINES}; echo $((9 * 9))");
    enter(&bench, &id, &flood).await;
    let reading = async {
        let is_done = |screen: &[u8]| {
            screen[screen.len().saturating_sub(4096)..]
                .windows(4)
                .any(|part| part == b"\n81\r")
        };
        while !is_done(window.screens.get(&id).map_or(&[], Vec::as_slice)) {
            window.read(&bench).await;
        }
    };
    timeout(Duration::from_secs(60), reading).await.unwrap();
    assert!(!window.lost);
    let whole = format!("\n{line}\r");
    assert_eq!(window.text(&id).matches(&whole).count(), LINES);
}

#[tokio::test]
async fn a_command_does_not_wait_when_no_window_reads_it() {
    let bench = Bench::new().await;
    let mut window = Window::default();
    let id = start(&bench).await;
    window.read(&bench).await;
    enter(&bench, &id, "yes | head -c 6000000; touch xong").await;
    let done = bench.root().join("xong");
    let waiting = async {
        while !done.exists() {
            sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(Duration::from_secs(30), waiting).await.unwrap();

    // A window returning after missing too much is told to redraw from the start.
    enter(&bench, &id, "echo m$((5 + 5))m").await;
    window.until(&bench, &id, "m10m").await;
    assert!(window.lost);
}

#[tokio::test]
async fn no_shell_opens_unless_the_app_allows_it() {
    let bench = Bench::with_shell(Shell::Off).await;
    let size = json!({ "cols": 80, "rows": 24 });
    let error = bench.fails("terminal.start", size).await;
    assert_eq!(error.code, ErrorCode::Refused);
}

#[tokio::test]
async fn a_shell_that_is_not_there_says_so() {
    let bench = Bench::with_shell(Shell::Program("/khong/co/shell".into())).await;
    let size = json!({ "cols": 80, "rows": 24 });
    let error = bench.fails("terminal.start", size).await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(
        error.message.contains("/khong/co/shell"),
        "{}",
        error.message
    );
}
