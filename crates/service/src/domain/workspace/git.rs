//! Hỏi Git của người dùng về thư mục workspace.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(5);
/// Độ dài mã commit rút gọn.
const SHORT: usize = 7;

/// Lệnh chạy nền thì không được dừng lại hỏi mật khẩu ở một cửa sổ người dùng không thấy.
pub(super) fn command() -> Command {
    let mut command = Command::new("git");
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS", "false")
        .env("SSH_ASKPASS_REQUIRE", "force")
        .env("GCM_INTERACTIVE", "never")
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    command
}

/// Thư mục gần nhất, kể cả chính nó, đang được Git quản lý.
pub(super) fn repo(root: &Path) -> Option<PathBuf> {
    let found = root.ancestors().find(|dir| dir.join(".git").exists());
    found.map(Path::to_owned)
}

pub(super) fn branch(root: &Path) -> Option<String> {
    let repo = repo(root)?;
    let mut git = repo.join(".git");
    if git.is_file() {
        // Worktree và submodule chỉ có một file trỏ sang chỗ thật.
        let text = fs::read_to_string(&git).ok()?;
        git = repo.join(text.strip_prefix("gitdir:")?.trim());
    }
    let head = fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    Some(match head.strip_prefix("ref: refs/heads/") {
        Some(branch) => branch.to_owned(),
        None => head.chars().take(SHORT).collect(),
    })
}

/// Số file của workspace chưa commit.
pub(super) fn changes(root: &Path) -> Option<u32> {
    repo(root)?;
    let mut child = command()
        .args(["-c", "core.fsmonitor=false", "-C"])
        .arg(root)
        .args(["status", "--porcelain", "--untracked-files=all", "--"])
        .args([
            "s1post.yaml",
            "collections",
            "environments",
            "datasets",
            "globals.yaml",
        ])
        // Chỉ hỏi thôi, đừng khóa kho của người dùng đang chạy lệnh Git khác.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let lines = std::thread::spawn(move || {
        let mut text = vec![];
        out.read_to_end(&mut text).ok()?;
        Some(text.iter().filter(|byte| **byte == b'\n').count())
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < PATIENCE => {
                std::thread::sleep(Duration::from_millis(5));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let lines = lines.join().ok()??;
    status.success().then(|| u32::try_from(lines).ok())?
}
