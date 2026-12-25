//! Hỏi Git xem một file được tạo và sửa lúc nào.

use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use serde::Serialize;
use ts_rs::TS;

/// Repo rất lớn có thể phải tìm lâu; người dùng chỉ đang liếc qua nên không đợi.
const PATIENCE: Duration = Duration::from_secs(4);
const BETWEEN: char = '\u{1f}';

#[derive(Serialize, TS)]
pub(crate) struct GitFacts {
    created: Commit,
    changed: Commit,
    #[ts(type = "number")]
    commits: usize,
}

#[derive(Clone, Serialize, TS)]
pub(crate) struct Commit {
    id: String,
    /// Mili giây từ 1970.
    #[ts(type = "number")]
    at: i64,
    author: String,
    title: String,
}

/// `None` khi không có Git, không nằm trong repo, hoặc file chưa từng được commit.
pub(super) fn read(path: &Path) -> Option<GitFacts> {
    // Gọi `git` trên máy Mac chưa cài công cụ dòng lệnh sẽ bật hộp thoại đòi cài.
    path.ancestors().find(|dir| dir.join(".git").exists())?;
    let text = run(path)?;
    let commits: Vec<Commit> = text.lines().filter_map(commit).collect();
    Some(GitFacts {
        created: commits.last()?.clone(),
        changed: commits.first()?.clone(),
        commits: commits.len(),
    })
}

fn commit(line: &str) -> Option<Commit> {
    let mut parts = line.splitn(4, BETWEEN);
    Some(Commit {
        id: parts.next()?.to_owned(),
        at: parts.next()?.parse::<i64>().ok()? * 1000,
        author: parts.next()?.to_owned(),
        title: parts.next()?.to_owned(),
    })
}

fn run(path: &Path) -> Option<String> {
    let dir = path.parent()?;
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        // Cấu hình nằm trong repo không được chạy chương trình nào khác.
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "log.showSignature=false",
        ])
        .args(["log", "--follow", "--no-ext-diff", "--no-textconv"])
        .arg("--format=%h%x1f%at%x1f%an%x1f%s")
        .arg("--")
        .arg(path)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut output = child.stdout.take()?;
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut text = vec![];
        let _ = output.read_to_end(&mut text);
        let _ = send.send(text);
    });
    let text = receive.recv_timeout(PATIENCE);
    if text.is_err() {
        let _ = child.kill();
    }
    let ended = child.wait().ok()?;
    let text = text.ok().filter(|_| ended.success())?;
    Some(String::from_utf8_lossy(&text).into_owned())
}
