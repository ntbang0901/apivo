//! Runs one git command, with a time limit and a way to stop it.

use std::{
    io::{ErrorKind, Read, Write},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use crate::{Error, Git, hide_passwords};

const LOOK_AGAIN: Duration = Duration::from_millis(3);
/// Commands that only read locally. A very large repository may take longer, but waiting forever is worse.
pub(crate) const LOCAL: Duration = Duration::from_secs(20);

/// Once the command finished, extra output is just a bonus. A shared SSH connection holds this pipe for long.
const LINGER: Duration = Duration::from_millis(500);

/// How long a command is waited for, and who can stop it.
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
    /// For commands writing many files: longer than reads, since stopping halfway is worse than waiting.
    pub fn writing() -> Self {
        Self {
            timeout: Duration::from_secs(120),
            stop: None,
        }
    }
}

/// A git command that never stops to ask: there is no window for the user to answer in.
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
        // When only reading, do not lock the repository while the user runs another git command.
        .env("GIT_OPTIONAL_LOCKS", "0")
        // Error messages are read to find out what happened.
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    command
}

impl Git {
    /// The limit for commands that only work locally.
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
            // A folder named `[old]` is itself, not a file pattern.
            .env("GIT_LITERAL_PATHSPECS", "1");
        if let Some(config) = &self.config {
            command
                .env("GIT_CONFIG_GLOBAL", config)
                .env("GIT_CONFIG_NOSYSTEM", "1");
        }
        command
    }

    /// Runs and returns what it printed.
    pub fn run(&self, args: &[&str], limit: Limit<'_>) -> Result<Vec<u8>, Error> {
        let mut command = self.command();
        command.args(args);
        run(command, None, limit).map(|done| done.out)
    }

    /// Runs and returns what git and the server said on the side, not the command's result.
    pub fn run_heard(&self, args: &[&str], limit: Limit<'_>) -> Result<String, Error> {
        let mut command = self.command();
        command.args(args);
        run(command, None, limit).map(|done| hide_passwords(&done.said))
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
        run(command, Some(input), limit).map(|done| done.out)
    }
}

struct Done {
    out: Vec<u8>,
    said: String,
}

fn run(mut command: Command, input: Option<Vec<u8>>, limit: Limit<'_>) -> Result<Done, Error> {
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => Error::Missing,
            _ => Error::Start(error.to_string()),
        })?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        // Write from another thread: git may print while still reading.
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
    // Child processes of git, such as ssh, may still hold the pipes after git has exited.
    let rest = limit.timeout.saturating_sub(started.elapsed()).max(LOCAL);
    let (out, is_whole) = collect(&out, rest);
    if !is_whole {
        return Err(Error::TimedOut(rest.as_secs()));
    }
    let (said, _) = collect(&said, if status.success() { LINGER } else { LOCAL });
    let mut said = String::from_utf8_lossy(&said).into_owned();
    if status.success() {
        return Ok(Done { out, said });
    }
    // Some errors, such as merge conflicts, are on standard output.
    said.push_str(&String::from_utf8_lossy(&out));
    Err(Error::failed(status.code().unwrap_or(-1), &said))
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let Some(mut pipe) = pipe else { return };
        let mut part = vec![0; 64 * 1024];
        loop {
            match pipe.read(&mut part) {
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Ok(0) | Err(_) => return,
                Ok(size) if send.send(part[..size].to_vec()).is_err() => return,
                Ok(_) => {}
            }
        }
    });
    receive
}

/// What could be read within `patience`, and whether the pipe was read to the end.
fn collect(parts: &mpsc::Receiver<Vec<u8>>, patience: Duration) -> (Vec<u8>, bool) {
    let end = Instant::now() + patience;
    let mut all = vec![];
    loop {
        match parts.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(part) => all.extend(part),
            Err(error) => return (all, error == mpsc::RecvTimeoutError::Disconnected),
        }
    }
}
