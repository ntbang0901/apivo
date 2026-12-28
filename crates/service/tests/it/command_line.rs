//! Installs the `s1post` command for the user's terminal, on a fake machine in a temporary
//! directory.
#![cfg(unix)]

use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};

use s1post_service::{ErrorCode, Shell};
use serde_json::{Value, json};

use crate::support::Bench;

const PROGRAM: &str = "s1post.app/Contents/MacOS/s1post-app";
const OWN: &str = "nha/.local/bin/s1post";
const BREW: &str = "brew/bin/s1post";

struct Machine(Bench);

impl Machine {
    /// This machine's terminal searches the `searched` directories.
    async fn new(searched: &[&str]) -> Self {
        let bench = Bench::with(|dir, options| {
            script(&dir.join(PROGRAM), "echo của app này");
            fs::create_dir_all(dir.join("brew/bin")).unwrap();
            let searched = searched
                .iter()
                .map(|one| dir.join(one).display().to_string());
            let searched = searched.collect::<Vec<_>>().join(":");
            // Many users' config files print a greeting before the command.
            let rc = format!("echo Chào bạn\nPATH='{searched}:/usr/bin:/bin'\n");
            let run_last = "for last; do :; done\neval \"$last\"";
            script(&dir.join("zsh"), &format!("{rc}{run_last}"));
            options.shell = Shell::Program(dir.join("zsh"));
            options.program = Some(dir.join(PROGRAM));
            options.bin_dirs = vec![
                dir.join("nha/.local/bin"),
                dir.join("nha/bin"),
                dir.join("brew/bin"),
            ];
        });
        Self(bench.await)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.dir().join(name)
    }

    async fn info(&self) -> Value {
        self.0.call("commandLine.info", json!({})).await
    }

    async fn install(&self) -> Value {
        self.0.call("commandLine.install", json!({})).await
    }

    async fn remove(&self) -> Value {
        self.0.call("commandLine.remove", json!({})).await
    }

    async fn refuses(&self, method: &str) -> String {
        self.0.fails(method, json!({})).await.message
    }
}

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn said_by(program: &Path) -> String {
    let output = Command::new(program).output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// macOS temporary directories are behind a symlink, so compare real paths.
fn is_at(info: &Value, expected: &Path) -> bool {
    let shown = Path::new(info["path"].as_str().unwrap());
    let real = |path: &Path| path.parent().and_then(|dir| dir.canonicalize().ok());
    shown.file_name() == expected.file_name() && real(shown) == real(expected)
}

#[tokio::test]
async fn it_goes_where_the_terminal_already_looks() {
    let machine = Machine::new(&["brew/bin"]).await;
    let before = machine.info().await;
    assert_eq!(before["state"], "absent");
    assert!(is_at(&before, &machine.path(BREW)), "{before}");
    assert!(
        !machine.path(BREW).exists(),
        "only asked, so nothing may be written yet"
    );

    let after = machine.install().await;
    assert_eq!(after["state"], "ready");
    assert_eq!(after["reachable"], true);
    assert_eq!(after["fix"], Value::Null);
    assert_eq!(said_by(&machine.path(BREW)), "của app này");
    assert_eq!(machine.info().await, after);
}

#[tokio::test]
async fn the_users_own_folder_is_preferred() {
    let machine = Machine::new(&["brew/bin", "nha/bin"]).await;
    fs::create_dir_all(machine.path("nha/bin")).unwrap();
    let info = machine.install().await;
    assert!(is_at(&info, &machine.path("nha/bin/s1post")), "{info}");
}

#[tokio::test]
async fn a_folder_the_terminal_ignores_comes_with_a_command_that_fixes_it() {
    let machine = Machine::new(&[]).await;
    let info = machine.install().await;
    assert_eq!(info["state"], "ready");
    assert_eq!(info["reachable"], false);
    assert_eq!(said_by(&machine.path(OWN)), "của app này");

    let rc = machine.path("nha/.zshrc");
    fs::write(&rc, "alias ll='ls -l'").unwrap();
    let mut fix = Command::new("/bin/sh");
    fix.args(["-c", info["fix"].as_str().unwrap()]);
    fix.env("HOME", machine.path("nha")).status().unwrap();
    let folder = machine.path("nha/.local/bin");
    let line = format!("export PATH=\"{}:$PATH\"", folder.display());
    let expected = format!("alias ll='ls -l'\n{line}\n");
    assert_eq!(fs::read_to_string(rc).unwrap(), expected);
}

#[tokio::test]
async fn a_folder_that_only_the_admin_can_write_is_skipped() {
    let machine = Machine::new(&["brew/bin"]).await;
    let locked = machine.path("brew/bin");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let info = machine.install().await;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(is_at(&info, &machine.path(OWN)), "{info}");
}

#[tokio::test]
async fn a_command_of_someone_else_is_left_alone() {
    let machine = Machine::new(&["brew/bin"]).await;
    script(&machine.path(BREW), "echo của người khác");
    let info = machine.info().await;
    assert_eq!(info["state"], "foreign");
    assert!(is_at(&info, &machine.path(BREW)), "{info}");
    for method in ["commandLine.install", "commandLine.remove"] {
        let message = machine.refuses(method).await;
        assert!(message.contains("brew/bin/s1post"), "{message}");
    }
    assert_eq!(said_by(&machine.path(BREW)), "của người khác");
    assert!(!machine.path(OWN).exists());
}

#[tokio::test]
async fn a_shortcut_to_an_app_that_moved_is_pointed_here() {
    let machine = Machine::new(&["brew/bin"]).await;
    let gone = machine.path("Tải về/s1post.app/Contents/MacOS/s1post-app");
    symlink(&gone, machine.path(BREW)).unwrap();
    let info = machine.info().await;
    assert_eq!(info["state"], "stale");
    assert_eq!(info["target"], gone.to_str().unwrap());

    assert_eq!(machine.install().await["state"], "ready");
    assert_eq!(said_by(&machine.path(BREW)), "của app này");
}

#[tokio::test]
async fn only_our_shortcut_is_removed() {
    let machine = Machine::new(&["brew/bin"]).await;
    script(&machine.path("brew/bin/khac"), "echo khác");
    machine.install().await;
    let info = machine.remove().await;
    assert_eq!(info["state"], "absent");
    let left = fs::read_dir(machine.path("brew/bin")).unwrap();
    let left: Vec<_> = left.map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(left, ["khac"]);
    assert!(machine.path(PROGRAM).exists());
}

#[tokio::test]
async fn the_program_itself_is_never_removed() {
    let bench = Bench::with(|dir, options| {
        script(&dir.join("brew/bin/s1post"), "echo chính nó");
        options.program = Some(dir.join("brew/bin/s1post"));
        options.bin_dirs = vec![dir.join("brew/bin")];
    })
    .await;
    let error = bench.fails("commandLine.remove", json!({})).await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(bench.dir().join("brew/bin/s1post").exists());
}

#[tokio::test]
async fn nothing_is_offered_when_the_app_carries_no_command() {
    let bench = Bench::new().await;
    for method in ["commandLine.info", "commandLine.install"] {
        assert_eq!(bench.call(method, json!({})).await, Value::Null);
    }
}
