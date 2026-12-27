//! Lệnh `s1post`. Là thư viện để app kèm luôn được lệnh này mà không phải mang theo một chương trình
//! thứ hai.

mod answers;
mod args;
mod ask;
mod body;
mod broken;
mod clock;
mod dataset;
mod export;
mod interrupt;
mod ledger;
mod load;
mod machine;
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
    let mut cli = match Cli::try_parse_from(typed) {
        Ok(cli) => cli,
        Err(error) => return usage_error(&error),
    };
    if let Command::Run(args) = &mut cli.command {
        args.notes = notes;
    }
    match execute(cli, offset) {
        Ok(code) => code.into(),
        Err(error) => {
            complain(&problem::explain(&error));
            UNUSABLE.into()
        }
    }
}

fn usage_error(error: &clap::Error) -> ExitCode {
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
    complain(&format!("{reason}\nThêm --help để xem cách dùng."));
    UNUSABLE.into()
}

/// `eprintln!` làm chương trình chết với mã 101 khi terminal đã đóng hay ổ đĩa chứa log đã đầy.
fn complain(text: &str) {
    let _ = writeln!(io::stderr(), "Lỗi: {}", text::clean(text));
}

fn execute(cli: Cli, offset: UtcOffset) -> Result<u8> {
    let runtime = Runtime::new().context("không khởi động được")?;
    let result = runtime.block_on(async {
        match cli.command {
            Command::Run(args) => run::run(*args, offset).await,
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
