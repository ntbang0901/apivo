//! Lệnh `s1post`. Là thư viện để app kèm luôn được lệnh này mà không phải mang theo một chương trình
//! thứ hai.

mod answers;
mod args;
mod ask;
mod body;
mod broken;
mod clock;
mod completion;
mod dataset;
mod export;
mod fail;
mod interrupt;
mod keystore;
mod ledger;
mod load;
mod local;
mod machine;
mod manage;
mod masks;
mod mock;
#[cfg(feature = "monitor")]
mod monitor;
mod network;
mod newman;
mod open;
mod output;
mod pretty;
mod problem;
mod reference;
mod report;
mod run;
#[cfg(test)]
mod sample;
mod saved;
mod scan;
mod secret;
mod send;
mod serving;
mod setup;
mod text;
mod translate;
mod usage;
mod vault;
mod workspace;

use std::{
    env,
    io::{self, Write},
    process::ExitCode,
};

use anyhow::{Context, Result};
use clap::{Parser, error::ErrorKind};
use time::UtcOffset;
use tokio::runtime::Runtime;

use crate::args::{Cli, Command, MockCommand};

/// Lệnh sai, hoặc có file không đọc hay ghi được.
const UNUSABLE: u8 = 2;

/// Chạy lệnh mà người dùng vừa gõ. Phải gọi trước khi chương trình có luồng thứ hai.
pub fn main() -> ExitCode {
    // Phải hỏi trước khi có luồng thứ hai, nếu không thì đọc múi giờ không an toàn.
    let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
    let (typed, notes) = newman::accept(open::shorthand(env::args_os().collect()));
    // Cả lệnh gõ sai cũng phải trả lời đúng dạng mà chương trình gọi đang đợi.
    let json = typed
        .iter()
        .take_while(|arg| *arg != "--")
        .any(|arg| arg == "--json");
    let mut cli = match Cli::try_parse_from(typed) {
        Ok(cli) => cli,
        Err(error) => return usage_error(&error, json),
    };
    if let Command::Run(args) = &mut cli.command {
        args.notes = notes;
    }
    match execute(cli, offset) {
        Ok(code) => code.into(),
        Err(error) => {
            report(&error, &problem::explain(&error), json);
            UNUSABLE.into()
        }
    }
}

fn report(error: &anyhow::Error, message: &str, json: bool) {
    if json {
        let body = fail::json(error, &text::clean(message));
        let _ = output::print(format!("{body:#}\n").as_bytes());
    }
    complain(message);
}

fn usage_error(error: &clap::Error, json: bool) -> ExitCode {
    let is_help = matches!(
        error.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    );
    if is_help {
        // Người dùng có thể đã đóng ống, ví dụ khi nối với head.
        let _ = error.print();
        return ExitCode::from(error.exit_code() as u8);
    }
    let reason = usage::explain(error);
    let message = format!("{reason}\nThêm --help để xem cách dùng.");
    report(&fail::Fail::usage(&message).into(), &message, json);
    UNUSABLE.into()
}

/// Điều người dùng nên biết nhưng không phải kết quả.
fn note(text: &str) {
    let _ = writeln!(io::stderr(), "{}", text::clean(text));
}

/// `eprintln!` làm chương trình chết với mã 101 khi terminal đã đóng hay ổ đĩa chứa log đã đầy.
fn complain(text: &str) {
    let _ = writeln!(io::stderr(), "Lỗi: {}", text::clean(text));
}

fn execute(cli: Cli, offset: UtcOffset) -> Result<u8> {
    let runtime = Runtime::new().context("không khởi động được")?;
    let result = runtime.block_on(async {
        match cli.command {
            Command::Manage(command) => manage::run(command, offset).await,
            Command::Run(args) => run::run(*args, offset).await,
            Command::Completion { shell } => {
                output::print(completion::script(shell).as_bytes()).map(|()| 0)
            }
            Command::FromNewman { command, json } => translate::run(&command, json),
            Command::Send(args) => send::send(*args).await,
            Command::Open(args) => open::open(&args.targets),
            Command::Scan(args) => scan::scan(&args),
            Command::Dataset { command, json } => Ok(dataset::command(command, json).await),
            Command::Mock { command } => match command {
                MockCommand::Run(args) => mock::run(*args).await,
                MockCommand::Generate(args) => mock::generate(*args).await,
                MockCommand::List(args) => mock::list(args).await,
                MockCommand::Get(args) => mock::get(args).await,
                MockCommand::Stop(args) => mock::stop(args).await,
                MockCommand::Delete(args) => mock::delete(args).await,
                MockCommand::Log(args) => mock::log(args, offset).await,
            },
            Command::Secret { command } => secret::run(command).await,
            #[cfg(feature = "monitor")]
            Command::Monitor(args) => monitor::run(*args, offset).await,
        }
    });
    // Script đang chạy dở không được giữ chương trình lại.
    runtime.shutdown_background();
    result
}
