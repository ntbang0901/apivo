//! A shell running in a PTY.

use std::{
    collections::VecDeque,
    env,
    ffi::OsString,
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, LockResult, Mutex, MutexGuard, PoisonError, WaitTimeoutResult},
    thread,
    time::{Duration, Instant},
};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::watch;

use super::Shell;
use crate::{ApiError, space::lock};

/// This many recent bytes are kept, so a reloaded page still sees the old screen.
const KEPT: usize = 1024 * 1024;
/// With this many bytes undrawn by the window the command must wait, or endless output would freeze
/// the UI.
const AHEAD: u64 = 256 * 1024;
const PART: usize = 128 * 1024;
/// Nobody reading for this long means no window, so the command need not wait.
const PATIENCE: Duration = Duration::from_secs(2);
/// Background commands may hold the screen after the shell ended, so ask whether the shell is still
/// there.
const LOOK: Duration = Duration::from_millis(500);
/// Time for the last output to arrive after the shell ended.
const LAST_WORDS: Duration = Duration::from_millis(250);

type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

pub(super) struct Session {
    pub id: String,
    pub workspace: String,
    pub name: String,
    /// The shell's process ID.
    shell: Option<u32>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Writer,
    screen: Arc<Screen>,
}

/// What the shell printed after what the window has received.
pub(super) struct Printed {
    pub bytes: Vec<u8>,
    /// Pass back on the next read.
    pub next: u64,
    /// A piece was lost because the window read too slowly.
    pub lost: bool,
    pub exit: Option<u32>,
}

impl Session {
    pub fn start(
        shell: &Shell,
        root: &Path,
        workspace: String,
        size: PtySize,
        news: watch::Sender<()>,
        tools: Option<PathBuf>,
    ) -> Result<Self, ApiError> {
        let mut command = command(shell, root)?;
        if let Some(path) = tools.and_then(|tools| path_with(&command, tools)) {
            command.env("PATH", path);
        }
        let name = match shell {
            Shell::Program(path) => path.clone(),
            _ => command.get_shell().into(),
        };
        let pty = native_pty_system().openpty(size).map_err(refused)?;
        let child = pty.slave.spawn_command(command).map_err(refused)?;
        // Keeping this end would mean never knowing the shell closed the screen.
        drop(pty.slave);
        let mut reader = pty.master.try_clone_reader().map_err(refused)?;
        let writer: Writer = Arc::new(Mutex::new(pty.master.take_writer().map_err(refused)?));
        let screen = Arc::new(Screen {
            output: Mutex::default(),
            room: Condvar::new(),
            ending: Condvar::new(),
            news,
        });
        let shell = child.process_id();
        thread::spawn({
            let screen = screen.clone();
            move || screen.listen(&mut *reader)
        });
        thread::spawn({
            let (screen, writer) = (screen.clone(), writer.clone());
            move || {
                screen.wait_for(child);
                // The library presses Enter for the user when the writer is dropped. Dropping it
                // while the shell lives runs a half-typed command.
                drop(writer);
            }
        });
        Ok(Self {
            id: s1post_store::new_id(),
            workspace,
            name: name
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            shell,
            master: Mutex::new(pty.master),
            writer,
            screen,
        })
    }

    /// What came after `seen`, or `None` when nothing is new. A newly opened window without `seen`
    /// is always answered.
    pub fn read(&self, seen: Option<u64>) -> Option<Printed> {
        let mut output = lock(&self.screen.output);
        output.asked = Some(Instant::now());
        output.read = output.read.max(seen.unwrap_or(0)).min(output.total);
        self.screen.room.notify_one();
        output.after(seen)
    }

    /// May wait when the running command does not read what was typed.
    pub fn write(&self, bytes: &[u8]) -> Result<(), ApiError> {
        lock(&self.writer)
            .write_all(bytes)
            .map_err(|_| ApiError::refused("this terminal has exited and takes no more input"))
    }

    pub fn resize(&self, size: PtySize) -> Result<(), ApiError> {
        lock(&self.master).resize(size).map_err(refused)
    }

    /// A command is running, that is, the shell is not waiting for one.
    pub fn is_busy(&self) -> bool {
        #[cfg(unix)]
        {
            let front = lock(&self.master).process_group_leader();
            let front = front.and_then(|pid| u32::try_from(pid).ok());
            lock(&self.screen.output).exit.is_none() && front.is_some() && front != self.shell
        }
        #[cfg(not(unix))]
        false
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        lock(&self.screen.output).closing = true;
        self.screen.room.notify_all();
        self.screen.ending.notify_all();
    }
}

fn command(shell: &Shell, root: &Path) -> Result<CommandBuilder, ApiError> {
    let mut command = match shell {
        Shell::Off => {
            return Err(ApiError::refused(
                "the terminal is not available here because whoever opened the app turned it off",
            ));
        }
        Shell::Login => CommandBuilder::new_default_prog(),
        Shell::Program(path) if path.is_file() => CommandBuilder::new(path),
        Shell::Program(path) => {
            let message = format!("there is no shell at {}", path.display());
            return Err(ApiError::refused(message));
        }
    };
    command.cwd(root);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "s1post");
    command.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
    let languages = ["LC_ALL", "LC_CTYPE", "LANG"];
    if languages.iter().all(|name| command.get_env(name).is_none()) {
        // An app opened from Finder has none of these variables, and the shell would not handle
        // non-ASCII text.
        let language = if cfg!(target_os = "macos") {
            "en_US.UTF-8"
        } else {
            "C.UTF-8"
        };
        command.env("LANG", language);
    }
    Ok(command)
}

/// The app's command goes last so a user-installed one wins.
fn path_with(command: &CommandBuilder, tools: PathBuf) -> Option<OsString> {
    let mut folders: Vec<PathBuf> = env::split_paths(command.get_env("PATH")?).collect();
    folders.push(tools);
    env::join_paths(folders).ok()
}

fn refused(error: impl std::fmt::Display) -> ApiError {
    ApiError::refused(format!("could not open the terminal: {error:#}"))
}

struct Screen {
    output: Mutex<Output>,
    /// Signals that the window read more.
    room: Condvar,
    /// Signals that the shell may have ended.
    ending: Condvar,
    /// Tells windows waiting for new text.
    news: watch::Sender<()>,
}

#[derive(Default)]
struct Output {
    kept: VecDeque<u8>,
    /// Bytes printed since opening.
    total: u64,
    /// The window has received up to here.
    read: u64,
    asked: Option<Instant>,
    /// Nobody holds the screen any more, so no more text.
    silent: bool,
    closing: bool,
    exit: Option<u32>,
}

impl Screen {
    fn listen(&self, reader: &mut dyn Read) {
        let mut buffer = [0; 16 * 1024];
        loop {
            match reader.read(&mut buffer) {
                Ok(count @ 1..) if self.push(&buffer[..count]) => {}
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                _ => break,
            }
        }
        lock(&self.output).silent = true;
        self.ending.notify_all();
    }

    /// `false` when the terminal ended and takes no more input.
    fn push(&self, bytes: &[u8]) -> bool {
        let mut output = lock(&self.output);
        while output.is_far_ahead() {
            output = after(self.room.wait_timeout(output, PATIENCE));
        }
        if output.exit.is_some() {
            return false;
        }
        output.push(bytes);
        drop(output);
        self.news.send_replace(());
        true
    }

    fn wait_for(&self, mut child: Box<dyn Child + Send + Sync>) {
        let mut output = lock(&self.output);
        let code = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.exit_code(),
                Ok(None) if output.closing => {
                    drop(output);
                    // Ask the shell to exit so it cleans up its commands, then force it.
                    let stopped = child.kill().and_then(|()| child.wait());
                    output = lock(&self.output);
                    break stopped.map_or(1, |status| status.exit_code());
                }
                Ok(None) => output = after(self.ending.wait_timeout(output, LOOK)),
                Err(_) => break 1,
            }
        };
        let deadline = Instant::now() + LAST_WORDS;
        while !output.silent && Instant::now() < deadline {
            output = after(self.ending.wait_timeout(output, LAST_WORDS));
        }
        output.exit = Some(code);
        drop(output);
        self.news.send_replace(());
    }
}

impl Output {
    fn is_far_ahead(&self) -> bool {
        let is_read = self.asked.is_some_and(|at| at.elapsed() < PATIENCE);
        !self.closing && is_read && self.total - self.read > AHEAD
    }

    fn push(&mut self, bytes: &[u8]) {
        self.total += bytes.len() as u64;
        self.kept.extend(bytes);
        let extra = self.kept.len().saturating_sub(KEPT);
        if extra > 0 {
            // Cut at a line start, leaving no half color code or half character.
            let line = self.kept.range(extra..).take(4096);
            let rest = line.clone().position(|byte| *byte == b'\n');
            self.kept.drain(..extra + rest.map_or(0, |at| at + 1));
        }
    }

    /// The exit code counts as one final byte, so each window is told exactly once.
    fn after(&self, seen: Option<u64>) -> Option<Printed> {
        let end = self.total + u64::from(self.exit.is_some());
        if seen.is_some_and(|seen| seen >= end) {
            return None;
        }
        let first = self.total - self.kept.len() as u64;
        let from = seen.unwrap_or(0).clamp(first, self.total);
        let skipped = (from - first) as usize;
        let bytes: Vec<u8> = self.kept.range(skipped..).take(PART).copied().collect();
        let next = from + bytes.len() as u64;
        let exit = self.exit.filter(|_| next == self.total);
        Some(Printed {
            bytes,
            next: next + u64::from(exit.is_some()),
            lost: seen.is_some_and(|seen| seen < first),
            exit,
        })
    }
}

fn after<'a, T>(waited: LockResult<(MutexGuard<'a, T>, WaitTimeoutResult)>) -> MutexGuard<'a, T> {
    waited.unwrap_or_else(PoisonError::into_inner).0
}
