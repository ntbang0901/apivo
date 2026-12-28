//! Runs the real `s1post-server` executable in a temporary folder.

use std::{
    io::Write as _,
    net::{SocketAddr, TcpListener},
    path::Path,
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant},
};

use s1post_server::testing::{Client, Person, fingerprint_of};
use serde_json::{Value, json};

pub fn command(data: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_s1post-server"));
    command.args(args).env("S1POST_SERVER_DATA", data);
    command
}

/// Runs one command, feeding `typed` to stdin.
pub fn run(data: &Path, args: &[&str], typed: &str) -> Output {
    let mut child = command(data, args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(typed.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn free_address() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

/// Runs `setup` and returns the address it will listen on.
pub fn set_up(data: &Path, password: &str) -> SocketAddr {
    let address = free_address();
    let listen = address.to_string();
    let args = [
        "setup",
        "--login",
        "an",
        "--password-stdin",
        "--listen",
        &listen,
    ];
    let done = run(data, &args, &format!("{password}\n"));
    assert!(done.status.success(), "{}", text(&done.stderr));
    address
}

/// A server running in its own process, killed when it goes out of scope.
pub struct Serving(pub Child);

impl Drop for Serving {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub async fn serve(data: &Path, address: SocketAddr, log: Stdio) -> Serving {
    let child = command(data, &["serve"]).stdout(log).spawn().unwrap();
    let serving = Serving(child);
    let client = Client::new(address, &fingerprint_of(data));
    let started = Instant::now();
    loop {
        if client.send("GET", "/healthz", &[], vec![]).await.is_ok() {
            return serving;
        }
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "the server did not come up"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

pub async fn sign_in(data: &Path, address: SocketAddr, password: &str) -> Person {
    let nobody = Person {
        client: Client::new(address, &fingerprint_of(data)),
        ..Person::default()
    };
    let body = json!({ "login": "an", "password": password, "stay": true });
    let (status, body) = nobody.call("POST", "/login", body).await;
    assert_eq!(status, 200, "{body}");
    nobody.with(body["token"].as_str().unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_is_set_up_once_then_served_and_stopped_politely() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");

    // Without setup no port is opened.
    let early = run(&data, &["serve"], "");
    assert!(!early.status.success());
    assert!(
        text(&early.stderr).contains("setup"),
        "{}",
        text(&early.stderr)
    );
    assert!(!data.join("server.db").exists());

    let password = format!("a long enough passphrase {}", std::process::id());
    let short = run(
        &data,
        &["setup", "--login", "an", "--password-stdin"],
        "short",
    );
    assert!(!short.status.success());
    assert!(
        text(&short.stderr).contains("12"),
        "{}",
        text(&short.stderr)
    );

    let address = free_address();
    let listen = address.to_string();
    let args = [
        "setup",
        "--login",
        "An",
        "--password-stdin",
        "--listen",
        &listen,
    ];
    let done = run(&data, &args, &format!("{password}\n"));
    let out = text(&done.stdout);
    assert!(done.status.success(), "{}", text(&done.stderr));
    let pin = fingerprint_of(&data);
    assert!(
        out.contains(&format!("s1post://server?at=https://{address}&cert={pin}")),
        "{out}"
    );
    assert!(!out.contains(&password));
    #[cfg(unix)]
    for (path, mode) in [
        ("", 0o700),
        ("key", 0o600),
        ("tls/key.pem", 0o600),
        ("server.yaml", 0o600),
    ] {
        use std::os::unix::fs::PermissionsExt;
        let found = std::fs::metadata(data.join(path))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(found & 0o777, mode, "{path}");
    }
    let again = run(&data, &args, &password);
    assert!(!again.status.success());
    assert!(
        text(&again.stderr).contains("already holds"),
        "{}",
        text(&again.stderr)
    );

    let doors = text(&run(&data, &["doors"], "").stdout);
    assert!(doors.contains(&listen), "{doors}");
    for endpoint in s1post_server::endpoints() {
        assert!(doors.contains(endpoint.path), "{}", endpoint.path);
    }
    assert!(
        doors.contains("no key needed: there is no key before signing in"),
        "{doors}"
    );
    let listed: Value =
        serde_json::from_slice(&run(&data, &["doors", "--json"], "").stdout).unwrap();
    assert_eq!(
        listed["doors"].as_array().unwrap().len(),
        s1post_server::endpoints().len()
    );

    let log = dir.path().join("log");
    let serving = serve(&data, address, std::fs::File::create(&log).unwrap().into()).await;
    let an = sign_in(&data, address, &password).await;
    assert_eq!(an.get("/me").await.0, 200);
    // One folder, one server.
    let second = run(&data, &["serve"], "");
    assert!(!second.status.success());

    // Resetting a password works while the server is running.
    let link = run(&data, &["reset-password", "an"], "");
    let printed = text(&link.stdout);
    assert!(link.status.success(), "{}", text(&link.stderr));
    let code = printed
        .split("/reset?code=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap();
    let new = format!("{password} new");
    let (status, body) = an
        .with("")
        .call(
            "POST",
            "/password/reset",
            json!({ "token": code, "password": new }),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(an.get("/me").await.0, 401);
    let newer = format!("{password} newer");
    let set = run(&data, &["reset-password", "an", "--password-stdin"], &newer);
    assert!(set.status.success(), "{}", text(&set.stderr));
    let an = sign_in(&data, address, &newer).await;
    let unknown = run(&data, &["reset-password", "nobody"], "");
    assert!(!unknown.status.success());

    #[cfg(unix)]
    {
        let mut serving = serving;
        let pid = serving.0.id().to_string();
        let tag = an.get("/changes").await.1["tag"]
            .as_str()
            .unwrap()
            .to_owned();
        let waiting =
            tokio::spawn(async move { an.get(&format!("/changes?tag={tag}&wait=25")).await.0 });
        // There is no looking into the other process, so give the request long enough to arrive.
        tokio::time::sleep(Duration::from_secs(1)).await;
        let started = Instant::now();
        assert!(
            Command::new("kill")
                .args(["-TERM", &pid])
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(waiting.await.unwrap(), 200);
        let status = serving.0.wait().unwrap();
        assert!(status.success(), "{status}");
        assert!(started.elapsed() < Duration::from_secs(5));
        let lines = std::fs::read_to_string(&log).unwrap();
        for line in lines.lines() {
            serde_json::from_str::<Value>(line).unwrap_or_else(|_| panic!("not JSON: {line}"));
        }
        assert!(lines.contains("\"route\":\"/api/v1/changes\""), "{lines}");
    }
}
