//! The stand-in for the desktop program of the earlier name, which the Linux package installs.
#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

const STAND_IN: &str = include_str!("../../../app/src-tauri/linux/s1post-app");
const CONFIG: &str = include_str!("../../../app/src-tauri/tauri.conf.json");

/// Runs it with bash as the desktop program, since bash says which name it was started under.
fn run(name: &str, args: &[&str]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("s1post-app");
    fs::write(
        &program,
        STAND_IN.replace("/usr/bin/apivo-app", "/bin/bash"),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let called = dir.path().join(name);
    if called != program {
        std::os::unix::fs::symlink(&program, &called).unwrap();
    }
    let ran = Command::new(called).args(args).output().unwrap();
    String::from_utf8([ran.stdout, ran.stderr].concat()).unwrap()
}

#[test]
fn the_package_puts_it_where_the_earlier_program_was() {
    let config: serde_json::Value = serde_json::from_str(CONFIG).unwrap();
    let files = &config["bundle"]["linux"]["deb"]["files"];
    let source = files["/usr/bin/s1post-app"].as_str().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/src-tauri")
        .join(source);
    let mode = fs::metadata(source).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0o111, "it must stay executable");
}

/// The version being updated starts it again by its own path.
#[test]
fn relaunching_opens_the_app() {
    assert_eq!(run("s1post-app", &["-c", "echo $0"]), "/bin/bash\n");
    let given = ["-c", "echo $1", "x", "hai chữ 🚀"];
    assert_eq!(run("s1post-app", &given), "hai chữ 🚀\n");
}

/// A schedule calls it every minute, so opening the app there would be a window every minute.
#[test]
fn the_old_command_and_the_old_schedule_stay_commands() {
    assert_eq!(run("s1post", &["-c", "echo $0"]), "apivo\n");
    let ran = run("s1post-app", &["monitor", "tick"]);
    assert!(ran.starts_with("apivo: monitor"), "{ran}");
}
