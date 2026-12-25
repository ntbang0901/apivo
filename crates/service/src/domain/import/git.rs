use std::{
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use super::{Stop, files::FileSet, web::Repo};

const LIMIT: Duration = Duration::from_secs(120);
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// Chép commit mới nhất của một repo về thư mục tạm, bằng git và khóa đăng nhập sẵn có của người dùng.
/// Câu lỗi là cho người dùng.
pub(super) fn fetch(repo: &Repo, stop: &Stop) -> Result<FileSet, String> {
    if repo.inside.split('/').any(|part| part == "..") {
        return Err("đường dẫn trong repo không hợp lệ".into());
    }
    let failed = |error: std::io::Error| format!("không chép được repo về máy: {error}");
    let dir = tempfile::tempdir().map_err(failed)?;
    let mut command = Command::new("git");
    command
        // Repo của người lạ không được chạy gì trên máy này lúc chép về.
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .args([
            "-c",
            "core.symlinks=false",
            "-c",
            "core.askPass=",
            "-c",
            "protocol.ext.allow=never",
        ])
        .args([
            "clone",
            "--quiet",
            "--depth",
            "1",
            "--no-tags",
            "--single-branch",
        ])
        .args(["--no-recurse-submodules", "--template="]);
    if !repo.branch.is_empty() {
        command.arg(format!("--branch={}", repo.branch));
    }
    let mut child = command
        // Từ đây trở đi không còn là tùy chọn, dù địa chỉ có bắt đầu bằng dấu gạch.
        .arg("--")
        .arg(&repo.url)
        .arg(dir.path())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LFS_SKIP_SMUDGE", "1")
        .env("GCM_INTERACTIVE", "never")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => {
                "máy này chưa có git. Hãy cài git, hoặc tải repo về rồi chọn thư mục".to_owned()
            }
            _ => failed(error),
        })?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            break status;
        }
        if stop.is_stopped() || start.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "quá {} giây mà repo chưa chép xong",
                LIMIT.as_secs()
            ));
        }
        std::thread::sleep(LOOK_AGAIN);
    };
    if !status.success() {
        let mut reason = String::new();
        if let Some(output) = &mut child.stderr {
            let _ = output.take(8192).read_to_string(&mut reason);
        }
        return Err(explain(&reason));
    }
    FileSet::clone_of(repo.name.clone(), dir, &repo.inside, stop).map_err(|error| {
        match error.kind() {
            std::io::ErrorKind::NotFound => format!("repo không có thư mục {}", repo.inside),
            _ => failed(error),
        }
    })
}

/// Lời của git có thể nhắc lại địa chỉ kèm mật khẩu, nên chỉ dùng nó để chọn câu trả lời.
fn explain(reason: &str) -> String {
    let says = |words: &[&str]| words.iter().any(|word| reason.contains(word));
    if says(&["Remote branch"]) {
        "repo không có nhánh này".into()
    } else if says(&[
        "could not read Username",
        "Authentication failed",
        "Permission denied",
        "not found",
        "does not exist",
        "not appear to be a git",
    ]) {
        "không có repo ở địa chỉ này, hoặc git trên máy chưa đăng nhập được vào đó. Thử chạy git clone \
         trong Terminal, rồi chọn thư mục vừa chép về".into()
    } else if says(&["Could not resolve host", "unable to access", "Connection"]) {
        "không kết nối được tới máy chủ của repo".into()
    } else {
        "git không chép được repo này".into()
    }
}
