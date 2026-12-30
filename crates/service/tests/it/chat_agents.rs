//! Which agents are found on a `PATH`, and installing the Codex bridge from a locked package.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::support::Bench;

const PACKAGE: &str = "@agentclientprotocol/codex-acp";

fn program(dir: &Path, name: &str, script: &str) {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// An app that looks for agents in one folder holding these programs.
async fn bench(programs: &[(&str, &str)]) -> (Bench, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    for (name, script) in programs {
        program(dir.path(), name, script);
    }
    let bench = Bench::with(|_, _| {}).await;
    let path = [dir.path().to_path_buf(), "/usr/bin".into(), "/bin".into()];
    bench.app.use_agent_path(path.to_vec());
    (bench, dir)
}

/// Each agent with its state and, when told, the version it needs.
async fn found(bench: &Bench) -> Vec<(String, String, Value)> {
    let agents = bench.call("chat.agents", json!({ "refresh": true })).await;
    let each = agents.as_array().unwrap().iter();
    each.map(|one| {
        let text = |key: &str| one[key].as_str().unwrap().to_owned();
        (text("id"), text("state"), one["needs"].clone())
    })
    .collect()
}

fn states(found: &[(String, String, Value)]) -> Vec<&str> {
    found.iter().map(|one| one.1.as_str()).collect()
}

const GEMINI: &str =
    r#"if [ "$1" = --help ]; then echo "  --acp  speak ACP"; else echo 0.45.2; fi"#;
const CURRENT: [(&str, &str); 3] = [
    ("codex", "echo codex-cli 0.180.0"),
    ("gemini", GEMINI),
    ("opencode", "echo 1.18.9"),
];

#[tokio::test(flavor = "multi_thread")]
async fn each_agent_is_told_by_the_one_thing_it_lacks() {
    let (bench_, _dir) = bench(&[]).await;
    assert_eq!(states(&found(&bench_).await), ["missing"; 3]);

    let (old, _dir) = bench(&[
        ("node", "echo v26.0.0"),
        ("codex", "echo codex-cli 0.100.0"),
        ("gemini", "echo 0.1.0"),
        ("opencode", "echo 0.9.0"),
    ])
    .await;
    let old = found(&old).await;
    assert_eq!(states(&old), ["outdated"; 3]);
    assert_eq!(old[0].2, "0.166.0");

    let (without_node, _dir) = bench(&CURRENT).await;
    let without_node = found(&without_node).await;
    assert_eq!(states(&without_node), ["needsNode", "needsNode", "ready"]);
    assert_eq!(without_node[0].2, "20");

    let mut all = CURRENT.to_vec();
    all.push(("node", "echo v26.0.0"));
    let (complete, _dir) = bench(&all).await;
    assert_eq!(
        states(&found(&complete).await),
        ["needsBridge", "ready", "ready"]
    );
}

fn run(command: &mut Command) -> String {
    let done = command.output().unwrap();
    let errors = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{errors}");
    String::from_utf8(done.stdout).unwrap().trim().to_owned()
}

/// A stand-in bridge package and the lock naming it, with the checksum npm gives it.
fn packed(dir: &Path, npm: &Path) -> (String, String, String) {
    let source = dir.join("bridge");
    fs::create_dir_all(source.join("dist")).unwrap();
    fs::write(source.join("dist/index.js"), "// stands in\n").unwrap();
    let manifest = json!({ "name": PACKAGE, "version": "2.18.0" });
    fs::write(source.join("package.json"), manifest.to_string()).unwrap();
    let packed = run(Command::new(npm)
        .args(["pack", "--json", "--cache"])
        .arg(dir.join("packing"))
        .current_dir(&source));
    let packed: Value = serde_json::from_str(&packed).unwrap();
    let file = format!(
        "file:{}",
        source
            .join(packed[0]["filename"].as_str().unwrap())
            .display()
    );
    let integrity = packed[0]["integrity"].as_str().unwrap().to_owned();
    let dependencies = json!({ PACKAGE: file });
    let package = json!({ "name": "apivo-codex-bridge", "dependencies": dependencies });
    let lock = json!({
        "name": "apivo-codex-bridge",
        "lockfileVersion": 3,
        "requires": true,
        "packages": {
            "": { "name": "apivo-codex-bridge", "dependencies": dependencies },
            (format!("node_modules/{PACKAGE}")):
                { "version": "2.18.0", "resolved": file, "integrity": integrity },
        },
    });
    (package.to_string(), lock.to_string(), integrity)
}

/// An `npm` that keeps its cache and settings in `dir`, away from those of whoever runs the tests.
fn own_npm(dir: &Path, tools: &Path, npm: &Path) {
    let real = npm.parent().unwrap().display();
    let dir = dir.display();
    let script = format!(
        "export npm_config_cache={dir}/cache npm_config_userconfig={dir}/npmrc \\\n\
         npm_config_globalconfig={dir}/npmrc-all npm_config_offline=true\n\
         PATH=\"{real}:$PATH\" exec {} \"$@\"",
        npm.display()
    );
    program(tools, "npm", &script);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bridge_is_installed_from_the_lock_and_a_wrong_checksum_is_refused() {
    let npm = PathBuf::from(run(Command::new("sh").args(["-c", "command -v npm"])));
    let scratch = tempfile::tempdir().unwrap();
    let (package, lock, integrity) = packed(scratch.path(), &npm);
    let mut tools = CURRENT.to_vec();
    tools.push(("node", "echo v26.0.0"));

    let wrong = lock.replace(&integrity, &format!("sha512-{}==", "A".repeat(86)));
    for (lock, is_right) in [(wrong, false), (lock, true)] {
        let (bench, dir) = bench(&tools).await;
        own_npm(scratch.path(), dir.path(), &npm);
        bench.app.use_bridge_manifest(package.clone(), lock);
        let install = json!({ "agent": "codex" });
        if is_right {
            // Pressed in two windows at once.
            tokio::join!(
                bench.call("chat.install", install.clone()),
                bench.call("chat.install", install)
            );
            assert_eq!(states(&found(&bench).await)[0], "ready");
        } else {
            let refused = bench.fails("chat.install", install).await;
            assert!(
                refused.message.contains("could not be installed"),
                "{}",
                refused.message
            );
            assert_eq!(states(&found(&bench).await)[0], "needsBridge");
            assert!(!bench.data_dir().join("agents/codex").exists());
        }
    }
}
