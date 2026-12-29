//! Running a store's program: no shell, no stdin, and killed when dropped.

use std::{
    env,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use apivo_runner::Redactor;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

use crate::{Call, Keeper, Sessions, Store, Trouble, TroubleKind};

/// The user may be busy touching a fingerprint reader.
const PATIENCE: Duration = Duration::from_secs(90);
const MOST_OUT: usize = 1024 * 1024;
const MOST_ERR: usize = 16 * 1024;
const SHOWN: usize = 300;

/// Variables a child process must not inherit: the vault password, and the Connect configuration,
/// which would beat the connection's service account.
const WITHHELD: [&str; 4] = [
    "APIVO_VAULT_PASSWORD",
    "S1POST_VAULT_PASSWORD",
    "OP_CONNECT_HOST",
    "OP_CONNECT_TOKEN",
];

/// Full path of the program, when found in `path`.
pub fn locate(name: &str, path: &[PathBuf]) -> Option<PathBuf> {
    let runs = |file: &Path| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.metadata()
                .is_ok_and(|data| data.is_file() && data.permissions().mode() & 0o111 != 0)
        }
        #[cfg(not(unix))]
        file.is_file()
    };
    if name.contains(std::path::MAIN_SEPARATOR) || name.contains('/') {
        let file = PathBuf::from(name);
        return runs(&file).then_some(file);
    }
    path.iter()
        .flat_map(|dir| {
            let plain = dir.join(name);
            let windows = cfg!(windows).then(|| dir.join(format!("{name}.exe")));
            [Some(plain), windows].into_iter().flatten()
        })
        .find(|file| runs(file))
}

pub(crate) struct Output {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    /// Every credential of the connection is masked, and the text is shortened.
    pub stderr: String,
}

pub(crate) struct Run<'a> {
    pub program: &'a str,
    pub args: &'a [String],
    pub env: &'a [(&'a str, &'a str)],
    /// Variables to remove from the environment.
    pub without: &'a [&'a str],
    /// Text written to the console.
    pub what: String,
}

impl Keeper {
    /// Where the program is. If not found yet, search the path once more, since the user may have
    /// just installed it.
    pub(crate) async fn find(&self, name: &str) -> Result<(PathBuf, Vec<PathBuf>), Trouble> {
        let search = self.search_path.clone();
        let wanted = name.to_owned();
        let found = tokio::task::spawn_blocking(move || {
            [false, true].into_iter().find_map(|again| {
                let path = search(again);
                Some((locate(&wanted, &path)?, path))
            })
        })
        .await
        .ok()
        .flatten();
        found.ok_or_else(|| {
            Trouble::new(
                TroubleKind::NoTool,
                format!("the command \"{name}\" was not found on this machine"),
            )
        })
    }

    pub(crate) async fn run(
        &self,
        store: &Store,
        run: Run<'_>,
        sessions: &dyn Sessions,
    ) -> Result<Output, Trouble> {
        let (program, path) = self.find(run.program).await?;
        let mut command = Command::new(&program);
        command
            .args(run.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for name in WITHHELD.iter().chain(run.without) {
            command.env_remove(name);
        }
        if let Ok(path) = env::join_paths(path) {
            command.env("PATH", path);
        }
        command.envs(run.env.iter().copied());

        let started = Instant::now();
        let outcome = tokio::time::timeout(PATIENCE, collect(command)).await;
        let mut redactor = Redactor::new();
        for secret in store.credentials.0.values() {
            redactor.hide_encoded(secret);
        }
        let outcome = match outcome {
            // A truncated value is a wrong value, and sending it only gets a refusal from the
            // server.
            Ok(Ok((_, stdout, _))) if stdout.len() >= MOST_OUT => Err(Trouble::other(format!(
                "the command \"{}\" printed more than 1 MB and was stopped",
                run.program
            ))),
            Ok(Ok((code, stdout, stderr))) => {
                let text = String::from_utf8_lossy(&stderr);
                let hidden = redactor.text(text.trim());
                Ok(Output {
                    code,
                    stdout,
                    stderr: hidden.chars().take(SHOWN).collect(),
                })
            }
            Ok(Err(error)) => Err(Trouble::other(format!(
                "could not run {}: {error}",
                program.display()
            ))),
            Err(_) => Err(Trouble::other(format!(
                "the command \"{}\" ran for more than {} seconds and was stopped",
                run.program,
                PATIENCE.as_secs()
            ))),
        };
        let (status, error) = match &outcome {
            Ok(output) => (
                output.code.and_then(|code| u16::try_from(code).ok()),
                (output.code != Some(0)).then(|| output.stderr.clone()),
            ),
            Err(trouble) => (None, Some(trouble.message.clone())),
        };
        sessions.called(&Call {
            store: store.name.clone(),
            what: run.what,
            status,
            elapsed: started.elapsed(),
            error,
        });
        outcome
    }
}

/// Exit code, stdout up to 1 MB, and the start of stderr. A command that never stops printing is
/// stopped once it reaches 1 MB.
async fn collect(mut command: Command) -> std::io::Result<(Option<i32>, Vec<u8>, Vec<u8>)> {
    let mut child = command.spawn()?;
    let (Some(mut out), Some(mut err)) = (child.stdout.take(), child.stderr.take()) else {
        return Err(std::io::Error::other("could not open the command's output"));
    };
    let mut stdout = vec![];
    let mut stderr = vec![];
    let is_full = {
        let all_out = async {
            let mut limited = (&mut out).take(MOST_OUT as u64);
            limited.read_to_end(&mut stdout).await?;
            Ok::<_, std::io::Error>(stdout.len() >= MOST_OUT)
        };
        let all_err = keep_first(&mut err, &mut stderr);
        tokio::pin!(all_out, all_err);
        let mut err_done = false;
        // Read both at once, or the command stalls on whichever pipe is full.
        loop {
            tokio::select! {
                full = &mut all_out => {
                    let full = full?;
                    if !full && !err_done {
                        all_err.await?;
                    }
                    break full;
                }
                done = &mut all_err, if !err_done => {
                    done?;
                    err_done = true;
                }
            }
        }
    };
    let code = if is_full {
        child.kill().await?;
        None
    } else {
        child.wait().await?.code()
    };
    Ok((code, stdout, stderr))
}

async fn keep_first(
    from: &mut (impl AsyncRead + Unpin),
    into: &mut Vec<u8>,
) -> std::io::Result<()> {
    let mut piece = [0; 4096];
    loop {
        let read = from.read(&mut piece).await?;
        if read == 0 {
            return Ok(());
        }
        let room = MOST_ERR.saturating_sub(into.len()).min(read);
        into.extend_from_slice(&piece[..room]);
    }
}
