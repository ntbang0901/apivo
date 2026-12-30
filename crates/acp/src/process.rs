//! The agent as a child process in a group of its own, so it and what it starts can be ended
//! together.

use std::{
    collections::{BTreeMap, VecDeque},
    ffi::OsString,
    io,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
};

/// Lines of the error output kept, and the longest of them.
const KEPT: usize = 200;
const LINE: u64 = 4096;
/// How long an agent has to leave after its input closes, then after being asked to stop.
const LEAVE: Duration = Duration::from_secs(2);
const STOP: Duration = Duration::from_secs(3);

pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// The whole environment: nothing else is passed on.
    pub env: BTreeMap<OsString, OsString>,
    pub cwd: PathBuf,
}

pub struct Process {
    child: Mutex<Child>,
    group: Option<i32>,
    errors: Arc<Mutex<VecDeque<String>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Process {
    /// Needs a Tokio runtime. Gives back the pipes the protocol runs over.
    pub fn start(launch: &Launch) -> io::Result<(Self, ChildStdout, ChildStdin)> {
        let mut command = Command::new(&launch.program);
        command
            .args(&launch.args)
            .env_clear()
            .envs(&launch.env)
            .current_dir(&launch.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command.spawn()?;
        let missing = || io::Error::other("no pipe to the agent");
        let output = child.stdout.take().ok_or_else(missing)?;
        let input = child.stdin.take().ok_or_else(missing)?;
        let errors = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(keep(stderr, errors.clone()));
        }
        let group = child.id().and_then(|id| i32::try_from(id).ok());
        let process = Self {
            child: Mutex::new(child),
            group,
            errors,
        };
        Ok((process, output, input))
    }

    /// The last lines it wrote to its error output. May hold anything, secrets included.
    pub fn errors(&self) -> Vec<String> {
        lock(&self.errors).iter().cloned().collect()
    }

    /// The exit code once it has ended.
    pub fn exit_code(&self) -> Option<i32> {
        let status = lock(&self.child).try_wait().ok().flatten()?;
        status.code()
    }

    fn has_left(&self) -> bool {
        !matches!(lock(&self.child).try_wait(), Ok(None))
    }

    /// Whether it ended, waiting up to `patience`. What it started counts too.
    fn gone_within(&self, patience: Duration) -> bool {
        let waited = Instant::now();
        loop {
            if self.has_left() && !self.group_is_alive() {
                return true;
            }
            if waited.elapsed() >= patience {
                return false;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Ends it and everything in its group. The input must already be closed. Blocks for up to five
    /// seconds, and needs no runtime, so it also works while the app exits.
    pub fn stop(&self) {
        if self.gone_within(LEAVE) {
            return;
        }
        self.signal(false);
        if !self.gone_within(STOP) {
            self.kill();
        }
    }

    /// Ends it at once.
    pub fn kill(&self) {
        self.signal(true);
        let _ = lock(&self.child).start_kill();
        self.gone_within(Duration::from_secs(1));
    }

    #[cfg(unix)]
    fn pid(&self) -> Option<rustix::process::Pid> {
        self.group.and_then(rustix::process::Pid::from_raw)
    }

    #[cfg(unix)]
    fn group_is_alive(&self) -> bool {
        self.pid()
            .is_some_and(|group| rustix::process::test_kill_process_group(group).is_ok())
    }

    #[cfg(unix)]
    fn signal(&self, hard: bool) {
        use rustix::process::{Signal, kill_process_group};

        if let Some(group) = self.pid() {
            let signal = if hard { Signal::KILL } else { Signal::TERM };
            // Already gone when this fails.
            let _ = kill_process_group(group, signal);
        }
    }

    #[cfg(not(unix))]
    fn group_is_alive(&self) -> bool {
        false
    }

    #[cfg(not(unix))]
    fn signal(&self, _hard: bool) {
        let _ = (lock(&self.child).start_kill(), self.group);
    }
}

/// Nothing it started is left behind, also when its owner forgot or gave up halfway.
impl Drop for Process {
    fn drop(&mut self) {
        if !self.has_left() || self.group_is_alive() {
            self.signal(true);
        }
    }
}

async fn keep(stderr: tokio::process::ChildStderr, errors: Arc<Mutex<VecDeque<String>>>) {
    let mut reader = BufReader::new(stderr);
    loop {
        let mut line = Vec::new();
        let mut limited = (&mut reader).take(LINE);
        match limited.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let text = String::from_utf8_lossy(&line).trim_end().to_owned();
        let mut errors = lock(&errors);
        if errors.len() == KEPT {
            errors.pop_front();
        }
        errors.push_back(text);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn shell(script: &str) -> Launch {
        Launch {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: BTreeMap::from([("PATH".into(), "/bin:/usr/bin".into())]),
            cwd: std::env::temp_dir(),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn stopping_ends_an_agent_that_ignores_its_input_and_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let mark = dir.path().join("child");
        let script = format!("sleep 30 & echo $! > '{}'; sleep 30", mark.display());
        let (process, _, input) = Process::start(&shell(&script)).unwrap();
        while !std::fs::read_to_string(&mark).is_ok_and(|text| text.ends_with('\n')) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        drop(input);
        process.stop();
        assert!(process.has_left());
        assert!(!process.group_is_alive(), "nothing it started survives");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_the_last_lines_of_the_error_output_are_kept() {
        let script = "i=0; while [ $i -lt 300 ]; do echo line $i >&2; i=$((i+1)); done";
        let (process, ..) = Process::start(&shell(script)).unwrap();
        while process
            .errors()
            .last()
            .is_none_or(|line| line != "line 299")
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(process.errors().len(), 200);
        assert_eq!(process.errors()[0], "line 100");
    }
}
