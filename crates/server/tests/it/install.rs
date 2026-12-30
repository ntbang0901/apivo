//! `install`, as far as it can go without a real service, and on demand with one.

#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::process::Command;
use std::time::Instant;

use crate::binary::{command, text};

#[test]
fn install_without_a_terminal_or_answers_ends_at_once_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    for args in [
        &["install"][..],
        &["install", "--for", "me"],
        &["install", "--for", "me", "--password-stdin"],
        &["install", "--for", "everyone"],
        &["install", "--service", "../x"],
    ] {
        let started = Instant::now();
        let done = command(&data, args)
            .env("HOME", dir.path())
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        assert!(!done.status.success(), "{args:?}");
        assert!(started.elapsed().as_secs() < 10, "{args:?}");
        assert!(!text(&done.stderr).is_empty(), "{args:?}");
    }
    assert!(!data.exists());
    assert!(!dir.path().join("Library").exists());
}

#[test]
fn inside_a_container_there_is_nothing_to_install() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let done = command(&data, &["install", "--for", "me"])
        .env("APIVO_SERVER_COMPOSE", "server")
        .output()
        .unwrap();
    assert!(!done.status.success());
    let said = text(&done.stderr);
    for words in [
        "docker compose run --rm server setup",
        "docker compose up -d",
    ] {
        assert!(said.contains(words), "{words}\n{said}");
    }
    assert!(!data.exists());
}

/// Runs a program and returns what it printed, whether or not it succeeded.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn said(program: &str, args: &[&str]) -> String {
    let done = Command::new(program).args(args).output().unwrap();
    text(&done.stdout)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn until(what: &str, is_so: impl Fn() -> bool) {
    let started = Instant::now();
    while !is_so() {
        assert!(started.elapsed().as_secs() < 40, "not {what} after 40 s");
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// Installs as a person would, with the answers given as flags.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn install(data: &std::path::Path, home: Option<&std::path::Path>, name: &str) -> String {
    use std::io::Write as _;

    let listen = crate::binary::free_address().to_string();
    let args = [
        "install",
        "--for",
        "me",
        "--service",
        name,
        "--login",
        "an",
        "--password-stdin",
    ];
    let mut run = command(data, &args);
    if !data.join("server.yaml").exists() {
        run.args(["--listen", &listen]);
    }
    if let Some(home) = home {
        run.env("HOME", home);
    }
    let mut child = run
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let password = format!("a long enough passphrase {}\n", std::process::id());
    // A server already set up is not asked for one, and has stopped reading.
    let _ = child.stdin.take().unwrap().write_all(password.as_bytes());
    let done = child.wait_with_output().unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
    text(&done.stdout)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn healthy(data: &std::path::Path) -> bool {
    crate::binary::run(data, &["health"], "").status.success()
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "registers a launchd agent for this user while it runs; run it on purpose"]
fn on_a_mac_the_installed_server_answers_and_comes_back_when_killed() {
    /// Takes the agent away again, also when the test fails.
    struct Installed(String);
    impl Drop for Installed {
        fn drop(&mut self) {
            let _ = Command::new("launchctl")
                .args(["bootout", &self.0])
                .status();
        }
    }

    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    let name = format!("apivo-test-{}", std::process::id());
    let user = said("id", &["-u"]);
    let agent = Installed(format!("gui/{}/app.apivo.{name}", user.trim()));

    let report = install(&data, Some(home.path()), &name);
    assert!(report.contains("Invite link: "), "{report}");
    assert!(report.contains("Recovery code: "), "{report}");
    assert!(healthy(&data));
    let pid = || {
        said("launchctl", &["print", &agent.0])
            .lines()
            .find_map(|line| line.trim().strip_prefix("pid = ").map(str::to_owned))
    };
    let first = pid().expect("the agent runs");
    assert!(
        Command::new("kill")
            .args(["-KILL", &first])
            .status()
            .unwrap()
            .success()
    );
    until("answering again", || {
        pid().is_some_and(|now| now != first) && healthy(&data)
    });

    let again = install(&data, Some(home.path()), &name);
    assert!(again.contains("left as they were"), "{again}");
    assert!(healthy(&data));
    drop(agent);
    until("stopped", || !healthy(&data));
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs root on a machine running systemd, and adds a service to it while it runs"]
fn on_linux_the_installed_server_answers_and_comes_back_when_killed() {
    use std::{os::unix::fs::MetadataExt as _, path::PathBuf};

    /// Takes the service, its data and the copied program away again, also when the test fails.
    struct Installed {
        name: String,
        data: PathBuf,
        had_program: bool,
    }
    impl Drop for Installed {
        fn drop(&mut self) {
            let _ = Command::new("systemctl")
                .args(["disable", "--now", &self.name])
                .status();
            let _ = std::fs::remove_file(format!("/etc/systemd/system/{}.service", self.name));
            let _ = Command::new("systemctl").arg("daemon-reload").status();
            let _ = std::fs::remove_dir_all(&self.data);
            if !self.had_program {
                let _ = std::fs::remove_file("/usr/local/bin/apivo-server");
            }
        }
    }

    let name = format!("apivo-test-{}", std::process::id());
    let installed = Installed {
        data: PathBuf::from("/var/lib").join(&name),
        had_program: std::path::Path::new("/usr/local/bin/apivo-server").exists(),
        name,
    };
    let (name, data) = (&installed.name, &installed.data);

    let report = install(data, None, name);
    assert!(report.contains("Invite link: "), "{report}");
    assert!(report.contains("Recovery code: "), "{report}");
    assert!(healthy(data));
    let id = said("id", &["-u", "apivo"]);
    for file in ["", "server.db", "key"] {
        let owner = std::fs::metadata(data.join(file)).unwrap().uid();
        assert_eq!(owner.to_string(), id.trim(), "{file}");
    }
    let pid = || said("systemctl", &["show", "--value", "-p", "MainPID", name]);
    let first = pid().trim().to_owned();
    assert!(
        Command::new("kill")
            .args(["-KILL", &first])
            .status()
            .unwrap()
            .success()
    );
    until("answering again", || {
        !["0", first.as_str()].contains(&pid().trim()) && healthy(data)
    });
    // The service writes where its unit lets it: a backup of its own.
    let backed_up = said(
        "sudo",
        &[
            "-u",
            "apivo",
            "/usr/local/bin/apivo-server",
            "backup",
            "--data",
            data.to_str().unwrap(),
        ],
    );
    assert!(backed_up.contains("Backup written: "), "{backed_up}");

    let again = install(data, None, name);
    assert!(again.contains("left as they were"), "{again}");
    assert!(healthy(data));
}
