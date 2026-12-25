//! Lấy workspace từ một địa chỉ Git, bằng chính Git và tài khoản Git của người dùng.

use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{ChildStderr, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use s1post_store::Workspace;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{git, place};
use crate::{ApiError, App, AppEvent, ctx::Ctx, space::lock};

const TICK: Duration = Duration::from_millis(40);
/// Workspace có thể nằm sâu trong repo code, ví dụ `services/pay/api`.
const DEPTH: usize = 3;

/// Các lần lấy về đang chạy. Giá trị thành `true` là phải dừng.
#[derive(Default)]
pub(crate) struct Clones(Mutex<HashMap<String, Arc<AtomicBool>>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CloneStage {
    Receiving,
    Unpacking,
}

#[derive(Deserialize, TS)]
pub(crate) struct CloneWorkspace {
    url: String,
    path: String,
    /// Tên do nơi gọi đặt, để nhận tiến độ và để dừng.
    job: String,
}

#[derive(Debug, Serialize, TS)]
pub(crate) struct Cloned {
    path: String,
    /// Đường dẫn các workspace tìm thấy bên trong. Trống là repo chưa có workspace nào.
    workspaces: Vec<String>,
}

pub(super) async fn clone(ctx: Ctx, params: CloneWorkspace) -> Result<Cloned, ApiError> {
    let url = params.url.trim().to_owned();
    if url.is_empty() || url.starts_with('-') {
        return Err(ApiError::invalid("địa chỉ Git chưa đúng"));
    }
    let path = place::expand(&params.path)?;
    let stop = Arc::new(AtomicBool::new(false));
    lock(&ctx.app.clones().0).insert(params.job.clone(), stop.clone());
    let app = ctx.app.clone();
    let job = params.job.clone();
    let result = tokio::task::spawn_blocking(move || fetch(&app, &job, &url, &path, &stop)).await;
    lock(&ctx.app.clones().0).remove(&params.job);
    result?
}

#[derive(Deserialize, TS)]
pub(crate) struct CloneJob {
    job: String,
}

pub(super) async fn stop(ctx: Ctx, params: CloneJob) -> Result<(), ApiError> {
    if let Some(stop) = lock(&ctx.app.clones().0).get(&params.job) {
        stop.store(true, Ordering::Relaxed);
    }
    Ok(())
}

fn fetch(
    app: &App,
    job: &str,
    url: &str,
    path: &Path,
    stop: &AtomicBool,
) -> Result<Cloned, ApiError> {
    if !place::is_empty(path) {
        return Err(ApiError::refused(format!(
            "{} đã có file bên trong. Hãy chọn một thư mục trống hoặc chưa có",
            path.display()
        )));
    }
    let failed = |error: std::io::Error| {
        ApiError::refused(format!("không ghi được vào {}: {error}", path.display()))
    };
    let parent = path.parent().unwrap_or(path);
    fs::create_dir_all(parent).map_err(failed)?;
    // Lấy về một chỗ tạm cạnh đó, để dừng giữa chừng không để lại một repo dở ở chỗ người dùng chọn.
    let draft = Draft(parent.join(format!(".s1post-clone-{}", s1post_store::new_id())));
    run(app, job, url, &draft.0, stop)?;
    if path.exists() {
        fs::remove_dir(path).map_err(failed)?;
    }
    fs::rename(&draft.0, path).map_err(failed)?;
    let mut workspaces = vec![];
    search(path, DEPTH, &mut workspaces);
    Ok(Cloned {
        path: path.display().to_string(),
        workspaces,
    })
}

/// Chỗ tạm, tự dọn khi không dùng tới nữa.
struct Draft(PathBuf);

impl Drop for Draft {
    fn drop(&mut self) {
        // Tiến trình con của Git có thể còn ghi thêm một nhịp sau khi Git bị dừng.
        for _ in 0..20 {
            match fs::remove_dir_all(&self.0) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => thread::sleep(TICK),
                _ => return,
            }
        }
    }
}

fn run(app: &App, job: &str, url: &str, to: &Path, stop: &AtomicBool) -> Result<(), ApiError> {
    let mut child = git::command()
        .args(["clone", "--progress", "--", url])
        .arg(to)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            ApiError::refused(format!(
                "không chạy được lệnh git trên máy này ({error}). Hãy cài Git rồi thử lại"
            ))
        })?;
    let reader = child.stderr.take().map(|output| {
        let (app, job) = (app.clone(), job.to_owned());
        thread::spawn(move || follow(&app, &job, output))
    });
    let status = loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ApiError::refused("đã dừng lấy về"));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(TICK),
            Err(error) => return Err(ApiError::internal(error)),
        }
    };
    if status.success() {
        return Ok(());
    }
    let said = reader.and_then(|reader| reader.join().ok());
    Err(ApiError::refused(explain(&said.unwrap_or_default())))
}

/// Báo tiến độ và giữ lại những dòng khác để biết vì sao hỏng.
fn follow(app: &App, job: &str, mut output: ChildStderr) -> String {
    let mut kept = String::new();
    let mut line = vec![];
    let mut last = None;
    let mut buffer = [0; 4096];
    while let Ok(count) = output.read(&mut buffer)
        && count > 0
    {
        for byte in &buffer[..count] {
            if !matches!(byte, b'\r' | b'\n') {
                line.push(*byte);
                continue;
            }
            let text = String::from_utf8_lossy(&line).into_owned();
            line.clear();
            match progress(&text) {
                Some(step) if last != Some(step) => {
                    last = Some(step);
                    let (stage, percent) = step;
                    let job = job.to_owned();
                    let event = AppEvent::CloneProgress {
                        job,
                        stage,
                        percent,
                    };
                    app.emit(None, event);
                }
                Some(_) => {}
                None if kept.len() < 4096 => {
                    kept.push_str(text.trim());
                    kept.push('\n');
                }
                None => {}
            }
        }
    }
    kept.push_str(&String::from_utf8_lossy(&line));
    kept
}

fn progress(line: &str) -> Option<(CloneStage, u8)> {
    let (name, rest) = line.trim().split_once(':')?;
    let stage = match name {
        "Receiving objects" => CloneStage::Receiving,
        "Resolving deltas" | "Updating files" => CloneStage::Unpacking,
        _ => return None,
    };
    let percent = rest.trim().split_once('%')?.0.parse().ok()?;
    Some((stage, percent))
}

fn explain(said: &str) -> String {
    let said = hide_passwords(said);
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    let hint = if has(&[
        "could not read Username",
        "could not read Password",
        "Authentication failed",
        "Permission denied (publickey",
    ]) {
        "Git không đăng nhập được. Hãy mở terminal, lấy repo này một lần bằng `git clone` để đăng nhập, \
         rồi thử lại"
    } else if has(&["Host key verification failed"]) {
        "máy này chưa từng nối tới server đó. Hãy mở terminal và nối một lần bằng `ssh` để xác nhận, \
         rồi thử lại"
    } else if has(&[
        "not found",
        "does not exist",
        "does not appear to be a git repository",
    ]) {
        "không thấy repo ở địa chỉ này, hoặc tài khoản của bạn không được xem nó"
    } else if has(&[
        "Could not resolve host",
        "unable to access",
        "Connection refused",
    ]) {
        "không nối được tới server chứa repo"
    } else {
        "Git không lấy được repo này"
    };
    let reason = said
        .lines()
        .rev()
        .find(|line| line.starts_with("fatal:") || line.starts_with("ERROR"));
    match reason {
        Some(reason) => format!("{hint} ({reason})"),
        None => hint.to_owned(),
    }
}

/// Git in lại địa chỉ, mà địa chỉ có thể kèm `tên:mật khẩu@`.
fn hide_passwords(text: &str) -> String {
    let mut parts = text.split("://");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str("://");
        let end = part
            .find(|c: char| c.is_whitespace() || matches!(c, '/' | '\'' | '"'))
            .unwrap_or(part.len());
        out.push_str(match part[..end].rfind('@') {
            Some(at) => &part[at + 1..],
            None => part,
        });
    }
    out
}

fn search(dir: &Path, depth: usize, found: &mut Vec<String>) {
    if Workspace::is_workspace(dir) {
        found.push(dir.display().to_string());
    } else if depth > 0 {
        for child in place::children(dir) {
            search(&child, depth - 1, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_read_from_what_git_prints() {
        let line = "Receiving objects:  45% (9/20), 1.20 MiB | 600.00 KiB/s";
        assert_eq!(progress(line), Some((CloneStage::Receiving, 45)));
        let line = "Resolving deltas: 100% (3/3), done.";
        assert_eq!(progress(line), Some((CloneStage::Unpacking, 100)));
        assert_eq!(progress("Cloning into 'x'..."), None);
        assert_eq!(progress("fatal: 45% là gì"), None);
    }

    #[test]
    fn a_password_in_the_address_is_not_repeated() {
        let said = "fatal: unable to access 'https://an:mat%20khau@git.test/kho.git/': no";
        let text = explain(said);
        assert!(!text.contains("khau"), "{text}");
        assert!(text.contains("https://git.test/kho.git/"), "{text}");
        assert_eq!(hide_passwords("git@git.test:kho"), "git@git.test:kho");
        assert_eq!(hide_passwords("https://đ@@é"), "https://é");
    }
}
