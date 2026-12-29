//! The register of mocks running on this machine, so the app and the CLI see each other.

use std::{
    fs, io,
    io::Write,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::Duration,
};

use rand::RngExt;
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

use crate::server::{EARLIER_CALLS, PING, STOP, TOKEN_HEADER};

const ANSWER_WITHIN: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Running {
    /// The mock ID.
    pub mock: String,
    pub name: String,
    /// The workspace folder.
    pub workspace: PathBuf,
    pub port: u16,
    pub token: String,
    pub pid: u32,
    /// Written by `apivo mock run`, so the process only runs this mock.
    #[serde(default)]
    pub command: bool,
    /// When the process started, so another program given the same `pid` is not ended by mistake.
    #[serde(default)]
    pub started: Option<String>,
}

/// The start time of a running process, as `ps` prints it. `None` when unknown.
pub fn started_at(pid: u32) -> Option<String> {
    if !cfg!(unix) {
        return None;
    }
    let output = std::process::Command::new("ps")
        .args(["-o", "state=,lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (state, started) = text.trim().split_once(char::is_whitespace)?;
    // A dead process its parent has not collected is not running anything.
    let is_running = output.status.success() && !state.starts_with('Z');
    is_running.then(|| started.trim().to_owned())
}

pub fn new_token() -> String {
    format!("{:032x}", rand::rng().random::<u128>())
}

/// A line in the register, removed when dropped.
pub struct Listed(PathBuf);

impl Drop for Listed {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn folder(data: &Path) -> PathBuf {
    data.join("running")
}

/// The file holds a token, so only the machine's owner may read it.
pub fn list_in(data: &Path, running: &Running) -> io::Result<Listed> {
    let folder = folder(data);
    fs::create_dir_all(&folder)?;
    let path = folder.join(format!("{}.json", running.port));
    let _ = fs::remove_file(&path);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path)?;
    file.write_all(&serde_json::to_vec(running)?)?;
    Ok(Listed(path))
}

enum Asked {
    /// The mock ID that answered.
    Mock(String),
    /// Nobody is listening, or another program took the port.
    Gone,
    /// No answer yet, for instance when the machine is overloaded.
    Silent,
}

/// Sends one of the two reserved calls, then the same call as before the app was renamed, which is
/// what a mock left running across the update understands.
async fn ask(running: &Running, path: &str) -> Asked {
    match send(running, path, TOKEN_HEADER).await {
        Asked::Gone => {
            let (header, ping, stop) = EARLIER_CALLS;
            let path = if path == STOP { stop } else { ping };
            send(running, path, header).await
        }
        answered => answered,
    }
}

async fn send(running: &Running, path: &str, header: &str) -> Asked {
    let work = async {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, running.port))
            .await
            .ok()?;
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: localhost\r\n{header}: {}\r\nConnection: close\r\n\r\n",
            running.token
        );
        stream.write_all(request.as_bytes()).await.ok()?;
        let mut answer = vec![];
        stream.take(4096).read_to_end(&mut answer).await.ok()?;
        let text = String::from_utf8_lossy(&answer);
        let body = text.split_once("\r\n\r\n")?.1;
        let value: serde_json::Value = serde_json::from_str(body.trim()).ok()?;
        value["mock"].as_str().map(str::to_owned)
    };
    match timeout(ANSWER_WITHIN, work).await {
        Ok(Some(mock)) => Asked::Mock(mock),
        Ok(None) => Asked::Gone,
        Err(_) => Asked::Silent,
    }
}

/// The mocks that still answer. Lines of dead programs are cleared.
/// A mock that is merely slow is missing this time but stays in the register.
pub async fn all(data: &Path) -> Vec<Running> {
    let Ok(entries) = fs::read_dir(folder(data)) else {
        return vec![];
    };
    let mut live = vec![];
    for entry in entries.flatten() {
        let read = fs::read(entry.path()).ok();
        let Some(running) = read.and_then(|text| serde_json::from_slice::<Running>(&text).ok())
        else {
            continue;
        };
        match ask(&running, PING).await {
            Asked::Mock(mock) if mock == running.mock => live.push(running),
            Asked::Silent => {}
            _ => {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    live.sort_by_key(|one| one.port);
    live
}

/// Every line in the register, without asking anyone. After [`all`] there are no lines of dead programs,
/// but busy mocks that have not answered yet are still there.
pub fn listed(data: &Path) -> Vec<Running> {
    let Ok(entries) = fs::read_dir(folder(data)) else {
        return vec![];
    };
    let read = |path: PathBuf| serde_json::from_slice(&fs::read(path).ok()?).ok();
    let paths = entries.flatten().map(|entry| entry.path());
    paths.filter_map(read).collect()
}

/// Asks the program running that mock to stop it. `false` when nobody answers.
pub async fn ask_to_stop(running: &Running) -> bool {
    matches!(ask(running, STOP).await, Asked::Mock(_))
}
