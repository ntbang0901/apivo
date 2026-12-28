//! Gets a workspace from a Git address, with the user's own Git and Git account.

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

use s1post_git::hide_passwords;
use s1post_store::Workspace;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::place;
use crate::{ApiError, App, AppEvent, ctx::Ctx, space::lock};

const TICK: Duration = Duration::from_millis(40);
/// The workspace may sit deep in a code repository, such as `services/pay/api`.
const DEPTH: usize = 3;

/// Clones, pulls and pushes in progress. A value of `true` means stop.
#[derive(Default)]
pub(crate) struct Clones(Mutex<HashMap<String, Arc<AtomicBool>>>);

impl Clones {
    /// Registers a stoppable job. When done it must call [`Clones::finish`].
    pub fn begin(&self, job: &str) -> Arc<AtomicBool> {
        let stop = Arc::new(AtomicBool::new(false));
        lock(&self.0).insert(job.to_owned(), stop.clone());
        stop
    }

    pub fn finish(&self, job: &str) {
        lock(&self.0).remove(job);
    }

    pub fn stop(&self, job: &str) {
        if let Some(stop) = lock(&self.0).get(job) {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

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
    /// A name set by the caller, to receive progress and to stop.
    job: String,
}

#[derive(Debug, Serialize, TS)]
pub(crate) struct Cloned {
    path: String,
    /// Paths of workspaces found inside. Empty means the repository has none.
    workspaces: Vec<String>,
}

pub(super) async fn clone(ctx: Ctx, params: CloneWorkspace) -> Result<Cloned, ApiError> {
    let url = params.url.trim().to_owned();
    if url.is_empty() || url.starts_with('-') {
        return Err(ApiError::invalid("the Git address is not valid"));
    }
    let path = place::expand(&params.path)?;
    let stop = ctx.app.clones().begin(&params.job);
    let app = ctx.app.clone();
    let job = params.job.clone();
    let result = tokio::task::spawn_blocking(move || fetch(&app, &job, &url, &path, &stop)).await;
    ctx.app.clones().finish(&params.job);
    result?
}

#[derive(Deserialize, TS)]
pub(crate) struct CloneJob {
    job: String,
}

pub(super) async fn stop(ctx: Ctx, params: CloneJob) -> Result<(), ApiError> {
    ctx.app.clones().stop(&params.job);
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
            "{} already has files in it. Choose a directory that is empty or does not exist",
            path.display()
        )));
    }
    let failed = |error: std::io::Error| {
        ApiError::refused(format!("could not write to {}: {error}", path.display()))
    };
    let parent = path.parent().unwrap_or(path);
    fs::create_dir_all(parent).map_err(failed)?;
    // Clone into a temporary place beside, so stopping midway leaves no half repository where the
    // user chose.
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

/// The temporary place, cleaned up when no longer used.
struct Draft(PathBuf);

impl Drop for Draft {
    fn drop(&mut self) {
        // Git child processes may still write for a moment after Git is stopped.
        for _ in 0..20 {
            match fs::remove_dir_all(&self.0) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => thread::sleep(TICK),
                _ => return,
            }
        }
    }
}

fn run(app: &App, job: &str, url: &str, to: &Path, stop: &AtomicBool) -> Result<(), ApiError> {
    let mut child = s1post_git::command()
        .args(["clone", "--progress", "--", url])
        .arg(to)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            ApiError::refused(format!(
                "could not run git on this machine ({error}). Install Git and try again"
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
            return Err(ApiError::refused("clone canceled"));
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

/// Reports progress and keeps other lines to explain a failure.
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
        "Git could not sign in. Open a terminal and run `git clone` on this repository once to sign in, \
                  then try again"
    } else if has(&["Host key verification failed"]) {
        "this machine has never connected to that server. Open a terminal and connect once with `ssh` to confirm it, \
                  then try again"
    } else if has(&[
        "not found",
        "does not exist",
        "does not appear to be a git repository",
    ]) {
        "there is no repository at this address, or your account cannot see it"
    } else if has(&[
        "Could not resolve host",
        "unable to access",
        "Connection refused",
    ]) {
        "could not reach the server holding the repository"
    } else {
        "Git could not clone this repository"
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
    }
}
