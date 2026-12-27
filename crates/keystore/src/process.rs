//! Chạy chương trình của kho: không qua shell, không có stdin, bị bỏ là chết theo.

use std::{
    env,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use s1post_runner::Redactor;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

use crate::{Call, Keeper, Sessions, Store, Trouble, TroubleKind};

/// Người dùng có thể đang phải bấm vân tay.
const PATIENCE: Duration = Duration::from_secs(90);
const MOST_OUT: usize = 1024 * 1024;
const MOST_ERR: usize = 16 * 1024;
const SHOWN: usize = 300;

/// Những biến mà chương trình con không được thừa hưởng: mật khẩu két, và cấu hình Connect vốn thắng
/// service account của kết nối.
const WITHHELD: [&str; 3] = [
    "S1POST_VAULT_PASSWORD",
    "OP_CONNECT_HOST",
    "OP_CONNECT_TOKEN",
];

/// Đường dẫn đủ của chương trình, khi tìm thấy trong `path`.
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
    /// Đã che mọi khóa đăng nhập của kết nối, và rút ngắn.
    pub stderr: String,
}

pub(crate) struct Run<'a> {
    pub program: &'a str,
    pub args: &'a [String],
    pub env: &'a [(&'a str, &'a str)],
    /// Biến phải bỏ khỏi môi trường.
    pub without: &'a [&'a str],
    /// Chữ ghi ra console.
    pub what: String,
}

impl Keeper {
    /// Chương trình ở đâu. Chưa thấy thì hỏi lại đường tìm một lần, vì người dùng có thể vừa cài.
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
                format!("không tìm thấy lệnh \"{name}\" trên máy này"),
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
            // Giá trị bị cắt là giá trị sai, gửi đi thì chỉ thấy server từ chối.
            Ok(Ok((_, stdout, _))) if stdout.len() >= MOST_OUT => Err(Trouble::other(format!(
                "lệnh \"{}\" in ra hơn 1 MB nên đã bị dừng",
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
                "không chạy được {}: {error}",
                program.display()
            ))),
            Err(_) => Err(Trouble::other(format!(
                "lệnh \"{}\" chạy quá {} giây nên đã bị dừng",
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

/// Mã thoát, stdout tới 1 MB, và phần đầu của stderr. Lệnh in mãi thì bị dừng khi đã đủ 1 MB.
async fn collect(mut command: Command) -> std::io::Result<(Option<i32>, Vec<u8>, Vec<u8>)> {
    let mut child = command.spawn()?;
    let (Some(mut out), Some(mut err)) = (child.stdout.take(), child.stderr.take()) else {
        return Err(std::io::Error::other("không mở được đầu ra của lệnh"));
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
        // Đọc cả hai cùng lúc, không thì lệnh đứng lại vì ống còn lại đầy.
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
