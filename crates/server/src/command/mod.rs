//! The `apivo-server` command line.

mod args;
mod ask;
mod backup;
mod doors;
mod export;
mod folder;
mod health;
mod install;
mod interview;
mod invite;
mod logs;
mod member;
mod reset_password;
mod serve;
mod service;
mod settings;
mod setup;
mod status;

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
            // `eprintln!` kills the program once the terminal has closed.
            let _ = writeln!(io::stderr(), "Error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn execute(cli: args::Cli) -> Result<String, Trouble> {
    let data = cli.data.map_or_else(args::default_data, Ok)?;
    if matches!(
        cli.command,
        args::Command::Serve
            | args::Command::Backup { .. }
            | args::Command::Restore { .. }
            | args::Command::RecoveryCode
            | args::Command::Member { .. }
            | args::Command::ResetPassword { .. }
    ) {
        folder::not_as_root(&data)?;
    }
    match cli.command {
        args::Command::Setup(asked) => setup::from_command(data, *asked).await,
        args::Command::Install(asked) => install::from_command(data, *asked).await,
        args::Command::Backup { to, json } => backup::backup(&data, to, json).await,
        args::Command::CheckBackup {
            file,
            recovery_code_stdin,
            json,
        } => backup::check_backup(file, recovery_code_stdin, json).await,
        args::Command::Restore {
            file,
            recovery_code_stdin,
            revoke_keys,
            paused,
        } => backup::restore(data, file, recovery_code_stdin, revoke_keys, paused).await,
        args::Command::Serve => serve::serve(&data).await.map(|()| String::new()),
        args::Command::Export {
            workspace,
            to,
            from,
        } => export::export(data, workspace, to, from).await,
        args::Command::Status { json } => status::status(&data, json).await,
        args::Command::Doctor { json, time_from } => status::doctor(&data, json, time_from).await,
        args::Command::Logs {
            follow,
            since,
            request,
        } => logs::logs(&data, follow, since, request).await,
        args::Command::Audit { since, json } => logs::audit(&data, since, json),
        args::Command::RecoveryCode => backup::recovery_code(&data).await,
        args::Command::Doors { json } => doors::doors(&data, json),
        args::Command::Member { command } => member::member(&data, command),
        args::Command::Invite => invite::invite(&data),
        args::Command::Health => health::health(&data).await,
        args::Command::ResetPassword {
            login,
            password_stdin,
            also_two_factor,
        } => {
            let password = password_stdin.then(read_password).transpose()?;
            reset_password::reset_password(&data, &login, password, also_two_factor).await
        }
    }
}

/// The name of the server's service when it runs under Docker Compose, set by `compose.yaml`.
fn compose_service() -> Option<String> {
    apivo_core::env_var("SERVER_COMPOSE")
        .and_then(|name| name.into_string().ok())
        .filter(|name| !name.is_empty())
}

/// A command for the user to copy, run next to a running server.
pub(crate) fn typed(data: &Path, rest: &str) -> String {
    match compose_service() {
        Some(service) => format!("docker compose exec {service} apivo-server {rest}"),
        None => typed_here(data, rest),
    }
}

/// A command for the user to copy that works while no server is running.
fn typed_once(data: &Path, rest: &str) -> String {
    match compose_service() {
        Some(service) => format!("docker compose run --rm {service} {rest}"),
        None => typed_here(data, rest),
    }
}

/// What starts the server that was just set up or restored.
fn run_command(data: &Path) -> String {
    match compose_service() {
        // `run` would not publish the port.
        Some(_) => "docker compose up -d".to_owned(),
        None => typed_once(data, "serve"),
    }
}

/// With `--data` when the folder is not the default.
fn typed_here(data: &Path, rest: &str) -> String {
    if args::default_data().is_ok_and(|usual| usual == data) {
        return format!("apivo-server {rest}");
    }
    let data = absolute(data).unwrap_or_else(|_| data.to_owned());
    format!("apivo-server {rest} --data \"{}\"", data.display())
}

/// A name as one word of such a command.
fn quoted(name: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "._@+-".contains(c);
    match name.chars().all(is_plain) {
        true => name.to_owned(),
        false => format!("'{}'", name.replace('\'', r"'\''")),
    }
}

fn say(text: &str) {
    let _ = writeln!(io::stdout(), "{text}");
}

/// Password read from stdin, without the trailing newline.
fn read_password() -> Result<String, Trouble> {
    let mut text = String::new();
    io::stdin().take(8 * 1024).read_to_string(&mut text)?;
    let line = text.strip_suffix('\n').unwrap_or(&text);
    Ok(line.strip_suffix('\r').unwrap_or(line).to_owned())
}
