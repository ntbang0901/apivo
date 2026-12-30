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
    ffi::{OsStr, OsString},
    io::{self, Write},
    path::{Path, PathBuf},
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

/// The subcommands the app itself writes into other programs' settings, by its own path.
const WRITTEN_OUT: [&str; 2] = ["mcp", "monitor"];

/// Whether the desktop program was started to be the command line: by that name, or with one of the
/// commands it hands to agents and schedulers, which call it by whatever its file is named.
/// `in_appimage` is the name an AppImage was started under, which the program inside does not get.
pub fn is_command(args: &[OsString], in_appimage: Option<&OsStr>) -> bool {
    let first = args.get(1).and_then(|arg| arg.to_str());
    is_command_name(args.first().map(OsString::as_os_str))
        || is_command_name(in_appimage)
        || first.is_some_and(|first| WRITTEN_OUT.contains(&first))
}

/// The AppImage this program runs from. `APPIMAGE` alone proves nothing: it is inherited, so it may name
/// another app that started this one.
fn appimage_of(
    program: &Path,
    appimage: Option<OsString>,
    appdir: Option<OsString>,
) -> Option<PathBuf> {
    let appimage = PathBuf::from(appimage?);
    (program.starts_with(appdir?) && appimage.is_file()).then_some(appimage)
}

/// The path other programs can start this one by. Inside an AppImage the program itself sits in a
/// folder under `/tmp` that is gone when the app closes.
pub fn own_program() -> Option<PathBuf> {
    let program = env::current_exe().ok()?;
    let var = env::var_os;
    Some(appimage_of(&program, var("APPIMAGE"), var("APPDIR")).unwrap_or(program))
}

/// The name an AppImage was started under, when this program runs from one.
pub fn appimage_name() -> Option<OsString> {
    let program = env::current_exe().ok()?;
    appimage_of(&program, env::var_os("APPIMAGE"), env::var_os("APPDIR"))?;
    env::var_os("ARGV0")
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

    fn args(all: &[&str]) -> Vec<OsString> {
        all.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_commands_the_app_hands_out_work_by_any_file_name() {
        let bundled = "/Applications/apivo.app/Contents/MacOS/apivo-app";
        assert!(is_command(&args(&[bundled, "mcp"]), None));
        assert!(is_command(
            &args(&["/a/apivo_0.2.5.AppImage", "monitor", "tick"]),
            None
        ));
        assert!(!is_command(&args(&[bundled]), None));
        assert!(!is_command(&args(&[bundled, "/home/a/mcp"]), None));
        assert!(!is_command(&args(&[bundled, "apivo://open"]), None));
        // The shortcut on the PATH, once the AppImage runtime has replaced the name.
        let link = OsStr::new("/home/a/.local/bin/apivo");
        assert!(is_command(
            &args(&["/tmp/.mount/apivo-app", "run"]),
            Some(link)
        ));
    }

    #[test]
    fn an_appimage_is_named_by_its_file_not_by_where_it_is_mounted() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("apivo.AppImage");
        std::fs::write(&file, "").unwrap();
        let mount = dir.path().join(".mount_apivo");
        let program = mount.join("usr/bin/apivo-app");
        let found = |appimage: &Path, appdir: &Path| {
            appimage_of(&program, Some(appimage.into()), Some(appdir.into()))
        };
        assert_eq!(found(&file, &mount), Some(file.clone()));
        // Inherited from another AppImage that started this program, or a file since removed.
        assert_eq!(found(&file, &dir.path().join(".mount_editor")), None);
        assert_eq!(found(&dir.path().join("gone.AppImage"), &mount), None);
        assert_eq!(
            appimage_of(&program, None, Some(mount.clone().into())),
            None
        );
    }
}
