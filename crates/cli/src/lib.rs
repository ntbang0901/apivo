//! The `apivo` command. A library so the app can ship the command without carrying a second program.

mod account;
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
#[cfg(feature = "monitor")]
mod mcp;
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
mod unreviewed;
mod usage;
mod vault;
mod workspace;

use std::{
    env,
    ffi::OsStr,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use anyhow::{Context, Result};
use apivo_core::{COMMAND, OLD_NAME};
use clap::{Parser, error::ErrorKind};
use time::UtcOffset;
use tokio::runtime::Runtime;

use crate::args::{Cli, Command, MockCommand};

/// Invalid command, or a file could not be read or written.
const UNUSABLE: u8 = 2;

/// Whether a program started under this name is the command line. The desktop program answers to it
/// too, and to the command installed under the earlier name.
pub fn is_command_name(name: Option<&OsStr>) -> bool {
    let name = name.and_then(|name| Path::new(name).file_name());
    name.is_some_and(|name| name == COMMAND || name == OLD_NAME)
}

/// Runs the command the user typed. Must be called before the program has a second thread.
pub fn main() -> ExitCode {
    // Must be asked before there is a second thread, otherwise reading the time zone is not safe.
    let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
    let (typed, notes) = newman::accept(open::shorthand(env::args_os().collect()));
    // Even a mistyped command must reply in the format the calling program expects.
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
        // The user may have closed the pipe, for example when piping into head.
        let _ = error.print();
        return ExitCode::from(error.exit_code() as u8);
    }
    let reason = usage::explain(error);
    let message = format!("{reason}\nRun with --help to see usage.");
    report(&fail::Fail::usage(&message).into(), &message, json);
    UNUSABLE.into()
}

/// Something the user should know that is not the result.
fn note(text: &str) {
    let _ = writeln!(io::stderr(), "{}", text::clean(text));
}

/// `eprintln!` exits with code 101 when the terminal is closed or the disk holding the log is full.
fn complain(text: &str) {
    let _ = writeln!(io::stderr(), "Error: {}", text::clean(text));
}

fn execute(cli: Cli, offset: UtcOffset) -> Result<u8> {
    let runtime = Runtime::new().context("cannot start")?;
    let result = runtime.block_on(async {
        match cli.command {
            Command::Manage(command) => manage::run(command, offset).await,
            #[cfg(feature = "monitor")]
            Command::Mcp(args) => mcp::run(args).await,
            Command::Run(args) => run::run(*args, offset).await,
            Command::Completion { shell } => {
                output::print(completion::script(shell).as_bytes()).map(|()| 0)
            }
            Command::FromNewman { command, json } => translate::run(&command, json),
            Command::Send(args) => send::send(*args).await,
            Command::Open(args) => open::open(&args.targets),
            Command::Scan(args) => scan::scan(&args),
            Command::Login(args) => account::login(args).await,
            Command::Logout(args) => account::logout(args).await,
            Command::Whoami(args) => account::whoami(args).await,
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
    // A script still running must not keep the program alive.
    runtime.shutdown_background();
    result
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn only_the_name_it_is_called_by_makes_it_a_command() {
        let called = |name: &str| is_command_name(Some(OsStr::new(name)));
        assert!(called("apivo"));
        assert!(called("/Users/a/.local/bin/apivo"));
        assert!(called("/usr/local/bin/s1post"));
        assert!(!called("/Applications/apivo.app/Contents/MacOS/apivo-app"));
        assert!(!is_command_name(None));
    }
}
