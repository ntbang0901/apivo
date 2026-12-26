//! Một shell đang chạy trong một PTY.

use std::{
    collections::VecDeque,
    env,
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

/// Chừng này byte gần nhất được giữ lại, để tải lại trang vẫn thấy màn hình cũ.
const KEPT: usize = 1024 * 1024;
/// Cửa sổ còn chừng này byte chưa vẽ thì lệnh phải đợi, nếu không lệnh in mãi sẽ làm treo giao diện.
const AHEAD: u64 = 256 * 1024;
const PART: usize = 128 * 1024;
/// Không ai đọc trong chừng này thì coi như không còn cửa sổ nào, và lệnh không phải đợi nữa.
const PATIENCE: Duration = Duration::from_secs(2);
/// Lệnh chạy nền có thể giữ màn hình sau khi shell đã xong, nên phải tự hỏi shell còn không.
const LOOK: Duration = Duration::from_millis(500);
/// Thời gian cho những chữ cuối cùng kịp tới sau khi shell đã xong.
const LAST_WORDS: Duration = Duration::from_millis(250);

type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

pub(super) struct Session {
    pub id: String,
    pub workspace: String,
    pub name: String,
    /// Mã tiến trình của shell.
    shell: Option<u32>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Writer,
    screen: Arc<Screen>,
}

/// Những gì shell in ra sau chỗ mà cửa sổ đã nhận.
pub(super) struct Printed {
    pub bytes: Vec<u8>,
    /// Đưa lại ở lần đọc sau.
    pub next: u64,
    /// Đã mất một đoạn vì cửa sổ đọc quá chậm.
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
    ) -> Result<Self, ApiError> {
        let command = command(shell, root)?;
        let name = match shell {
            Shell::Program(path) => path.clone(),
            _ => command.get_shell().into(),
        };
        let pty = native_pty_system().openpty(size).map_err(refused)?;
        let child = pty.slave.spawn_command(command).map_err(refused)?;
        // Giữ đầu này lại thì sẽ không bao giờ biết shell đã đóng màn hình.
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
                // Thư viện bấm Enter thay người dùng khi thả đầu ghi. Thả lúc shell còn sống thì lệnh
                // đang gõ dở sẽ chạy.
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

    /// Những gì tới sau `seen`, hoặc `None` khi chưa có gì mới. Cửa sổ mới mở chưa có `seen` thì
    /// luôn được trả lời.
    pub fn read(&self, seen: Option<u64>) -> Option<Printed> {
        let mut output = lock(&self.screen.output);
        output.asked = Some(Instant::now());
        output.read = output.read.max(seen.unwrap_or(0)).min(output.total);
        self.screen.room.notify_one();
        output.after(seen)
    }

    /// Có thể phải đợi, khi lệnh đang chạy không chịu đọc những gì đã gõ.
    pub fn write(&self, bytes: &[u8]) -> Result<(), ApiError> {
        lock(&self.writer)
            .write_all(bytes)
            .map_err(|_| ApiError::refused("terminal này đã xong, không gõ thêm được nữa"))
    }

    pub fn resize(&self, size: PtySize) -> Result<(), ApiError> {
        lock(&self.master).resize(size).map_err(refused)
    }

    /// Có một lệnh đang chạy, tức là shell không ngồi đợi lệnh mới.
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
                "terminal không dùng được ở đây, vì nơi mở app này đã tắt nó",
            ));
        }
        Shell::Login => CommandBuilder::new_default_prog(),
        Shell::Program(path) if path.is_file() => CommandBuilder::new(path),
        Shell::Program(path) => {
            let message = format!("không có shell nào ở {}", path.display());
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
        // App mở từ Finder không có biến nào trong số này, và shell sẽ không hiểu chữ có dấu.
        let language = if cfg!(target_os = "macos") {
            "en_US.UTF-8"
        } else {
            "C.UTF-8"
        };
        command.env("LANG", language);
    }
    if let Some(path) = path_with_own_tools(&command) {
        command.env("PATH", path);
    }
    Ok(command)
}

/// Lệnh `s1post` đi kèm app dùng được ngay trong terminal. Nó đứng cuối để bản mà người dùng tự cài
/// được ưu tiên.
fn path_with_own_tools(command: &CommandBuilder) -> Option<std::ffi::OsString> {
    let program = env::current_exe().ok()?;
    let folder = program.parent()?;
    let tool = format!("s1post{}", env::consts::EXE_SUFFIX);
    folder.join(tool).is_file().then_some(())?;
    let mut folders: Vec<PathBuf> = env::split_paths(command.get_env("PATH")?).collect();
    folders.push(folder.to_owned());
    env::join_paths(folders).ok()
}

fn refused(error: impl std::fmt::Display) -> ApiError {
    ApiError::refused(format!("không mở được terminal: {error:#}"))
}

struct Screen {
    output: Mutex<Output>,
    /// Báo khi cửa sổ đã đọc thêm.
    room: Condvar,
    /// Báo khi shell có thể đã xong.
    ending: Condvar,
    /// Báo cho những cửa sổ đang đợi chữ mới.
    news: watch::Sender<()>,
}

#[derive(Default)]
struct Output {
    kept: VecDeque<u8>,
    /// Số byte đã in ra từ lúc mở.
    total: u64,
    /// Cửa sổ đã nhận tới đây.
    read: u64,
    asked: Option<Instant>,
    /// Không còn ai giữ màn hình, nên sẽ không có thêm chữ nào.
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

    /// `false` khi terminal đã xong và không nhận thêm chữ nào.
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
                    // Xin shell tự tắt để nó dọn các lệnh của mình, không nghe thì mới ép.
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
            // Cắt ở đầu dòng để không để lại nửa mã màu hay nửa chữ có dấu.
            let line = self.kept.range(extra..).take(4096);
            let rest = line.clone().position(|byte| *byte == b'\n');
            self.kept.drain(..extra + rest.map_or(0, |at| at + 1));
        }
    }

    /// Mã thoát được đếm như một byte đứng cuối, để mỗi cửa sổ được báo đúng một lần.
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
