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
#[serde(tag = "state", rename_all = "camelCase")]
pub(crate) enum GitFacts {
    /// File không nằm trong repo nào.
    Outside,
    /// Máy chưa cài Git, Git trả lời quá lâu, hoặc không chịu đọc repo này.
    Unknown,
    /// Nằm trong repo nhưng chưa từng được commit.
    New,
    Tracked {
        created: Commit,
        changed: Commit,
        #[ts(type = "number")]
        commits: usize,
    },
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

pub(super) fn read(path: &Path) -> GitFacts {
    // Gọi `git` trên máy Mac chưa cài công cụ dòng lệnh sẽ bật hộp thoại đòi cài.
    if !path.ancestors().any(|dir| dir.join(".git").exists()) {
        return GitFacts::Outside;
    }
    let commits: Vec<Commit> = match history(path) {
        Some((true, text)) => text.lines().filter_map(commit).collect(),
        Some((false, _)) if has_no_commit(path) => vec![],
        _ => return GitFacts::Unknown,
    };
    match (commits.first(), commits.last()) {
        (Some(changed), Some(created)) => GitFacts::Tracked {
            created: created.clone(),
            changed: changed.clone(),
            commits: commits.len(),
        },
        _ => GitFacts::New,
    }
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

fn history(path: &Path) -> Option<(bool, String)> {
    let mut command = git(path)?;
    command
        .args(["log", "--follow", "--no-ext-diff", "--no-textconv"])
        .arg("--format=%h%x1f%at%x1f%an%x1f%s")
        .arg("--")
        .arg(path);
    run(command)
}

/// Repo vừa tạo thì `git log` báo lỗi, giống hệt khi repo hỏng hoặc thuộc về người khác.
fn has_no_commit(path: &Path) -> bool {
    let any = git(path).and_then(|mut command| {
        command.args(["for-each-ref", "--count=1"]);
        run(command)
    });
    any.is_some_and(|(done, text)| done && text.is_empty())
}

fn git(path: &Path) -> Option<Command> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(path.parent()?)
        // Cấu hình nằm trong repo không được chạy chương trình nào khác.
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "log.showSignature=false",
        ])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        // Thư mục tên `[cũ]` là chính nó, không phải một mẫu tìm file.
        .env("GIT_LITERAL_PATHSPECS", "1");
    Some(command)
}

/// Lệnh có thành công không và nó in ra gì. `None` khi không chạy được hoặc phải đợi quá lâu.
fn run(mut command: Command) -> Option<(bool, String)> {
    let mut child = command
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
    Some((
        ended.success(),
        String::from_utf8_lossy(&text.ok()?).into_owned(),
    ))
}
