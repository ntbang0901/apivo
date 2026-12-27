//! Dòng lệnh `s1post-server`.

mod args;
mod doors;
mod folder;
mod reset_password;
mod serve;
mod settings;
mod setup;

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    path::{Path, absolute},
    process::ExitCode,
};

use clap::{Parser, error::ErrorKind};

use crate::door::error::Trouble;

pub use folder::is_set_up;
pub use setup::{Made, Options, setup};

pub fn run(typed: Vec<OsString>) -> ExitCode {
    let cli = match args::Cli::try_parse_from(typed) {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            let shown = matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            );
            return ExitCode::from(if shown { 0 } else { 2 });
        }
    };
    let done = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(Trouble::from)
        .and_then(|runtime| runtime.block_on(execute(cli)));
    match done {
        Ok(text) => {
            if !text.is_empty() {
                say(&text);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            // `eprintln!` làm chương trình chết khi terminal đã đóng.
            let _ = writeln!(io::stderr(), "Lỗi: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn execute(cli: args::Cli) -> Result<String, Trouble> {
    let data = cli.data.map_or_else(args::default_data, Ok)?;
    match cli.command {
        args::Command::Setup(asked) => setup::from_command(data, *asked).await,
        args::Command::Serve => serve::serve(&data).await.map(|()| String::new()),
        args::Command::Doors { json } => doors::doors(&data, json),
        args::Command::ResetPassword {
            login,
            password_stdin,
        } => {
            let password = password_stdin.then(read_password).transpose()?;
            reset_password::reset_password(&data, &login, password).await
        }
    }
}

/// Lệnh để người dùng chép chạy tiếp, kèm `--data` khi thư mục không phải chỗ mặc định.
fn typed(data: &Path, rest: &str) -> String {
    if args::default_data().is_ok_and(|usual| usual == data) {
        return format!("s1post-server {rest}");
    }
    let data = absolute(data).unwrap_or_else(|_| data.to_owned());
    format!("s1post-server {rest} --data \"{}\"", data.display())
}

fn say(text: &str) {
    let _ = writeln!(io::stdout(), "{text}");
}

/// Mật khẩu đọc từ stdin, bỏ dấu xuống dòng cuối.
fn read_password() -> Result<String, Trouble> {
    let mut text = String::new();
    io::stdin().take(8 * 1024).read_to_string(&mut text)?;
    let line = text.strip_suffix('\n').unwrap_or(&text);
    Ok(line.strip_suffix('\r').unwrap_or(line).to_owned())
}
