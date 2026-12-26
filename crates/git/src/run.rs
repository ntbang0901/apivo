//! Chạy một lệnh git, có thời hạn và dừng được.

use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use crate::{Error, Git};

const LOOK_AGAIN: Duration = Duration::from_millis(3);
/// Lệnh chỉ đọc trên máy. Repo rất lớn có thể mất lâu hơn, nhưng để người dùng đợi mãi còn tệ hơn.
pub(crate) const LOCAL: Duration = Duration::from_secs(20);

/// Một lệnh được đợi bao lâu, và ai dừng được nó.
#[derive(Clone, Copy, Debug)]
pub struct Limit<'a> {
    pub timeout: Duration,
    pub stop: Option<&'a AtomicBool>,
}

impl Default for Limit<'_> {
    fn default() -> Self {
        Self {
            timeout: LOCAL,
            stop: None,
        }
    }
}

impl Limit<'_> {
    /// Cho lệnh ghi nhiều file: lâu hơn lệnh đọc, và dừng giữa chừng thì tệ hơn đợi.
    pub fn writing() -> Self {
        Self {
            timeout: Duration::from_secs(120),
            stop: None,
        }
    }
}

/// Lệnh git không dừng lại hỏi gì: không có cửa sổ nào cho người dùng trả lời.
pub fn command() -> Command {
    let mut command = Command::new("git");
    command
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "log.showSignature=false",
            "-c",
            "protocol.ext.allow=never",
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS", "false")
        .env("SSH_ASKPASS_REQUIRE", "force")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_EDITOR", "true")
        .env("GIT_PAGER", "cat")
        // Chỉ đọc thì đừng khóa kho của người dùng đang chạy lệnh git khác.
        .env("GIT_OPTIONAL_LOCKS", "0")
        // Câu báo lỗi được đọc để biết chuyện gì xảy ra.
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    command
}

impl Git {
    /// Giới hạn cho những lệnh chỉ làm trên máy.
    pub(crate) fn local(&self) -> Limit<'static> {
        Limit {
            timeout: self.patience,
            stop: None,
        }
    }

    pub(crate) fn command(&self) -> Command {
        let mut command = command();
        command
            .arg("-C")
            .arg(&self.dir)
            // Thư mục tên `[cũ]` là chính nó, không phải một mẫu tìm file.
            .env("GIT_LITERAL_PATHSPECS", "1");
        if let Some(config) = &self.config {
            command
                .env("GIT_CONFIG_GLOBAL", config)
                .env("GIT_CONFIG_NOSYSTEM", "1");
        }
        command
    }

    /// Chạy và trả về những gì in ra.
    pub fn run(&self, args: &[&str], limit: Limit<'_>) -> Result<Vec<u8>, Error> {
        let mut command = self.command();
        command.args(args);
        run(command, None, limit)
    }

    pub(crate) fn text(&self, args: &[&str]) -> Result<String, Error> {
        let out = self.run(args, self.local())?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    pub(crate) fn run_fed(
        &self,
        args: &[&str],
        input: Vec<u8>,
        limit: Limit<'_>,
    ) -> Result<Vec<u8>, Error> {
        let mut command = self.command();
        command.args(args);
        run(command, Some(input), limit)
    }
}

fn run(mut command: Command, input: Option<Vec<u8>>, limit: Limit<'_>) -> Result<Vec<u8>, Error> {
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Error::Missing,
            _ => Error::Start(error.to_string()),
        })?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        // Ghi ở luồng riêng: git có thể in ra trong lúc còn đang đọc.
        thread::spawn(move || pipe.write_all(&input));
    }
    let out = drain(child.stdout.take());
    let said = drain(child.stderr.take());
    let started = Instant::now();
    let status = loop {
        let stopped = limit.stop.is_some_and(|stop| stop.load(Ordering::Relaxed));
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if !stopped && started.elapsed() < limit.timeout => thread::sleep(LOOK_AGAIN),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(if stopped {
                    Error::Cancelled
                } else {
                    Error::TimedOut(limit.timeout.as_secs())
                });
            }
        }
    };
    // Tiến trình con của git, như ssh, có thể còn giữ ống sau khi git đã thoát.
    let rest = limit.timeout.saturating_sub(started.elapsed()).max(LOCAL);
    let out = out
        .recv_timeout(rest)
        .map_err(|_| Error::TimedOut(rest.as_secs()))?;
    if status.success() {
        return Ok(out);
    }
    let mut said =
        String::from_utf8_lossy(&said.recv_timeout(LOCAL).unwrap_or_default()).into_owned();
    // Vài lỗi, như xung đột khi ghép, lại nằm ở đầu ra chính.
    said.push_str(&String::from_utf8_lossy(&out));
    Err(Error::failed(status.code().unwrap_or(-1), &said))
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut all = vec![];
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut all);
        }
        let _ = send.send(all);
    });
    receive
}
