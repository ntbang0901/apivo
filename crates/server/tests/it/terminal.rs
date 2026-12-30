//! `setup` at a terminal, the health check, and what `compose.yaml` sets in the environment.

use std::{
    io::{Read, Write},
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use apivo_server::config::{Config, TlsMode};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

use crate::binary::{command, free_address, run, serve, set_up, text};

const PASSWORD: &str = "a sentence long enough to type";

/// A program on a pseudo-terminal, as `docker compose run` gives it.
struct Terminal {
    /// Everything shown so far.
    seen: Arc<Mutex<String>>,
    keys: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    /// How much of what was shown has been waited for.
    past: usize,
    /// Closing it would hang up on the program.
    _pty: Box<dyn portable_pty::MasterPty + Send>,
}

impl Terminal {
    fn start(data: &Path, args: &[&str], env: &[(&str, &str)]) -> Self {
        let size = PtySize {
            cols: 250,
            ..PtySize::default()
        };
        let pty = native_pty_system().openpty(size).unwrap();
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_apivo-server"));
        command.args(args);
        command.env("APIVO_SERVER_DATA", data);
        for (name, value) in env {
            command.env(name, value);
        }
        let child = pty.slave.spawn_command(command).unwrap();
        drop(pty.slave);
        let seen = Arc::new(Mutex::new(String::new()));
        let mut screen = pty.master.try_clone_reader().unwrap();
        let shown = seen.clone();
        std::thread::spawn(move || {
            let mut piece = [0; 4096];
            while let Ok(read @ 1..) = screen.read(&mut piece) {
                let text = String::from_utf8_lossy(&piece[..read]).into_owned();
                shown.lock().unwrap().push_str(&text);
            }
        });
        Self {
            seen,
            keys: pty.master.take_writer().unwrap(),
            child,
            past: 0,
            _pty: pty.master,
        }
    }

    /// Waits until `words` show up after what was already waited for.
    fn waits_for(&mut self, words: &str) {
        let started = Instant::now();
        loop {
            let seen = self.seen.lock().unwrap().clone();
            if let Some(at) = seen[self.past..].find(words) {
                self.past += at + words.len();
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "no {words:?} in {seen:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn types(&mut self, line: &str) {
        self.keys.write_all(format!("{line}\r").as_bytes()).unwrap();
        self.keys.flush().unwrap();
    }

    fn answers(&mut self, question: &str, line: &str) {
        self.waits_for(question);
        self.types(line);
    }

    /// Whether it succeeded, and everything it showed.
    fn ends(mut self) -> (bool, String) {
        let ok = self.child.wait().unwrap().success();
        std::thread::sleep(Duration::from_millis(100));
        (ok, self.seen.lock().unwrap().clone())
    }
}

#[cfg(unix)]
#[test]
fn setup_at_a_terminal_asks_and_never_shows_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let mut terminal = Terminal::start(&data, &["setup"], &[]);
    terminal.answers("Address: ", "http://nope.test");
    terminal.waits_for("must start with https");
    terminal.answers("Address: ", "203.0.113.5");
    terminal.waits_for("https://203.0.113.5:8443");
    terminal.answers("Username: ", "Bằng");
    terminal.answers("not shown): ", "short");
    terminal.waits_for("at least 12 characters");
    terminal.answers("not shown): ", PASSWORD);
    terminal.answers("again: ", "another sentence, mistyped");
    terminal.waits_for("differ");
    terminal.answers("not shown): ", PASSWORD);
    terminal.answers("again: ", PASSWORD);
    let (ok, shown) = terminal.ends();
    assert!(ok, "{shown}");
    assert!(!shown.contains(PASSWORD), "{shown}");
    assert!(shown.contains("apivo://server?at=https://203.0.113.5:8443&cert="));
    let config = Config::load(&data).unwrap();
    assert_eq!(config.listen.to_string(), "0.0.0.0:8443");
    let db = rusqlite::Connection::open(data.join("server.db")).unwrap();
    let login: String = db
        .query_row("SELECT login FROM account", [], |r| r.get(0))
        .unwrap();
    assert_eq!(login, "bằng");
}

#[cfg(unix)]
#[test]
fn under_compose_setup_listens_inside_the_container_and_names_compose_commands() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let env = [
        ("APIVO_SERVER_LISTEN", "0.0.0.0:8443"),
        ("APIVO_SERVER_COMPOSE", "server"),
    ];
    let mut terminal = Terminal::start(&data, &["setup"], &env);
    terminal.answers("Address: ", "localhost");
    terminal.answers("Username: ", "an");
    terminal.answers("not shown): ", PASSWORD);
    terminal.answers("again: ", PASSWORD);
    let (ok, shown) = terminal.ends();
    assert!(ok, "{shown}");
    assert!(shown.contains("docker compose exec server apivo-server member add"));
    assert!(
        shown.contains("Run the server with: docker compose up -d"),
        "{shown}"
    );
    let config = Config::load(&data).unwrap();
    assert_eq!(config.listen.to_string(), "0.0.0.0:8443");
}

/// Docker starts a stopped container again almost at once, and only after one that ran for ten
/// seconds does it stop doubling the pause from 100 ms.
#[cfg(unix)]
#[test]
fn under_compose_a_start_before_setup_says_what_to_run_and_stays_a_while() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let started = Instant::now();
    let early = command(&data, &["serve"]).output().unwrap();
    assert!(!early.status.success());
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "only Docker waits"
    );

    let started = Instant::now();
    let early = command(&data, &["serve"])
        .env("APIVO_SERVER_COMPOSE", "server")
        .output()
        .unwrap();
    let said = text(&early.stderr);
    assert!(!early.status.success());
    assert!(started.elapsed() > Duration::from_secs(10), "{said}");
    assert!(
        said.contains("docker compose run --rm server setup"),
        "{said}"
    );
    assert!(said.contains("docker compose up -d"), "{said}");
    assert!(!data.exists());
}

/// The server is the container's first process, so a signal it does not take is ignored and
/// `docker compose down` would sit out its whole grace period.
#[cfg(unix)]
#[test]
fn a_server_waiting_for_setup_says_so_at_once_and_stops_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let started = Instant::now();
    let child = command(&data, &["serve"])
        .env("APIVO_SERVER_COMPOSE", "server")
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut serving = crate::binary::Serving(child);
    let mut line = String::new();
    let errors = serving.0.stderr.take().unwrap();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(errors), &mut line).unwrap();
    assert!(line.contains("No port was opened"), "{line}");
    let pid = serving.0.id().to_string();
    let killed = std::process::Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .unwrap();
    assert!(killed.success());
    let status = serving.0.wait().unwrap();
    assert!(status.success(), "{status}");
    assert!(started.elapsed() < Duration::from_secs(5));
}

/// Stops before the password is typed: anything further would add a real service to this machine.
#[cfg(target_os = "macos")]
#[test]
fn install_at_a_terminal_asks_who_the_server_is_for() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let home = [("HOME", dir.path().to_str().unwrap())];
    let mut terminal = Terminal::start(&data, &["install"], &home);
    terminal.answers("Type 1, 2 or 3: ", "4");
    terminal.waits_for("Type a number from 1 to 3");
    terminal.answers("Type 1, 2 or 3: ", "3");
    terminal.waits_for("How will connections be encrypted?");
    terminal.answers("Type 1, 2 or 3: ", "2");
    terminal.waits_for("reverse_proxy 127.0.0.1:8443");
    terminal.answers("Address: ", "apivo.example.com");
    terminal.answers("Username: ", "an");
    terminal.waits_for("not shown): ");
    terminal.keys.write_all(b"\x03").unwrap();
    terminal.keys.flush().unwrap();
    let (ok, shown) = terminal.ends();
    assert!(!ok, "{shown}");
    assert!(!data.exists(), "{shown}");
    assert!(!dir.path().join("Library").exists(), "{shown}");
}

#[cfg(unix)]
#[test]
fn ctrl_c_during_setup_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let mut terminal = Terminal::start(&data, &["setup"], &[]);
    terminal.answers("Address: ", "203.0.113.5");
    terminal.answers("Username: ", "an");
    terminal.waits_for("not shown): ");
    terminal.keys.write_all(b"\x03").unwrap();
    terminal.keys.flush().unwrap();
    let (ok, shown) = terminal.ends();
    assert!(!ok, "{shown}");
    assert!(!data.join("server.db").exists(), "{shown}");
}

#[test]
fn without_a_terminal_setup_says_which_flags_it_needs() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    for (args, needs) in [
        (&["setup"][..], "--password-stdin"),
        (&["setup", "--password-stdin"], "--login"),
    ] {
        let done = run(&data, args, PASSWORD);
        assert!(!done.status.success());
        assert!(text(&done.stderr).contains(needs), "{}", text(&done.stderr));
    }
    assert!(!data.exists());
}

fn healthy(data: &Path) -> bool {
    run(data, &["health"], "").status.success()
}

#[tokio::test(flavor = "multi_thread")]
async fn health_tells_whether_the_server_answers() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    assert!(!healthy(&data));
    let address = set_up(&data, PASSWORD);
    assert!(!healthy(&data));
    let serving = serve(&data, address, std::process::Stdio::null()).await;
    assert!(healthy(&data));
    drop(serving);
    assert!(!healthy(&data));
}

#[tokio::test(flavor = "multi_thread")]
async fn health_works_behind_a_proxy_too() {
    for proxies in [&[][..], &["127.0.0.1"], &["192.0.2.7"]] {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let address = free_address();
        let listen = address.to_string();
        let mut args = vec![
            "setup",
            "--login",
            "an",
            "--password-stdin",
            "--tls",
            "proxy",
            "--listen",
            &listen,
        ];
        for proxy in proxies {
            args.extend(["--trusted-proxy", proxy]);
        }
        let done = run(&data, &args, PASSWORD);
        assert!(done.status.success(), "{}", text(&done.stderr));
        assert_eq!(Config::load(&data).unwrap().tls, TlsMode::Proxy);
        assert!(!healthy(&data), "{proxies:?}");
        let child = command(&data, &["serve"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut serving = crate::binary::Serving(child);
        let mut line = String::new();
        let out = serving.0.stdout.take().unwrap();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(out), &mut line).unwrap();
        assert!(line.contains("listening"), "{line}");
        assert!(healthy(&data), "{proxies:?}");
    }
}
