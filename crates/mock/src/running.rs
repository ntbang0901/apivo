//! Sổ những mock đang chạy trên máy, để app và CLI thấy nhau.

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

use crate::server::{PING, STOP, TOKEN_HEADER};

const ANSWER_WITHIN: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Running {
    /// ID của mock.
    pub mock: String,
    pub name: String,
    /// Thư mục workspace.
    pub workspace: PathBuf,
    pub port: u16,
    pub token: String,
    pub pid: u32,
    /// Do lệnh `s1post mock run` ghi, nên tiến trình chỉ lo việc chạy mock này.
    #[serde(default)]
    pub command: bool,
    /// Giờ tiến trình bắt đầu, để không kết thúc nhầm chương trình khác được cấp lại số `pid`.
    #[serde(default)]
    pub started: Option<String>,
}

/// Giờ bắt đầu của một tiến trình đang chạy, như `ps` in ra. `None` khi không biết được.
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
    // Tiến trình đã chết mà cha chưa nhận thì không còn chạy gì.
    let is_running = output.status.success() && !state.starts_with('Z');
    is_running.then(|| started.trim().to_owned())
}

pub fn new_token() -> String {
    format!("{:032x}", rand::rng().random::<u128>())
}

/// Dòng trong sổ, mất khi bị hủy.
pub struct Listed(PathBuf);

impl Drop for Listed {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn folder(data: &Path) -> PathBuf {
    data.join("running")
}

/// File chứa token nên chỉ chủ máy đọc được.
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
    /// ID mock trả lời.
    Mock(String),
    /// Không ai nghe, hoặc chương trình khác đã lấy cổng.
    Gone,
    /// Chưa kịp trả lời, ví dụ máy đang quá tải.
    Silent,
}

/// Gửi một trong hai lời gọi dành riêng.
async fn ask(running: &Running, path: &str) -> Asked {
    let work = async {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, running.port))
            .await
            .ok()?;
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: localhost\r\n{TOKEN_HEADER}: {}\r\nConnection: close\r\n\r\n",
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

/// Những mock còn trả lời. Dòng của chương trình đã chết thì bị dọn.
/// Mock chỉ chậm trả lời thì vắng mặt lần này nhưng vẫn còn trong sổ.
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

/// Mọi dòng đang có trong sổ, không hỏi ai. Gọi sau [`all`] thì không còn dòng của chương trình đã
/// chết, mà vẫn còn dòng của mock đang bận chưa kịp trả lời.
pub fn listed(data: &Path) -> Vec<Running> {
    let Ok(entries) = fs::read_dir(folder(data)) else {
        return vec![];
    };
    let read = |path: PathBuf| serde_json::from_slice(&fs::read(path).ok()?).ok();
    let paths = entries.flatten().map(|entry| entry.path());
    paths.filter_map(read).collect()
}

/// Xin chương trình đang chạy mock đó dừng nó. `false` khi không ai trả lời.
pub async fn ask_to_stop(running: &Running) -> bool {
    matches!(ask(running, STOP).await, Asked::Mock(_))
}
