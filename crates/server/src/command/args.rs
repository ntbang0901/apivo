use std::{net::SocketAddr, path::PathBuf};

use clap::{ArgAction, Args, Parser, Subcommand};

use crate::{config::TlsMode, door::error::Trouble};

const HELP: &str = "\
{about}

Usage: {usage}

{all-args}{after-help}";

#[derive(Parser)]
#[command(
    name = "s1post-server",
    override_usage = "s1post-server <COMMAND> [OPTIONS]",
    version,
    about = "s1post's self-hosted server: keeps the team's shared copy",
    help_template = HELP,
    subcommand_help_heading = "Commands",
    subcommand_value_name = "COMMAND",
    disable_help_subcommand = true,
    disable_help_flag = true,
    disable_version_flag = true,
    arg_required_else_help = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    /// Data folder. Defaults to S1POST_SERVER_DATA, then the machine's usual place
    #[arg(long, global = true, value_name = "DIR", help_heading = "Other")]
    pub data: Option<PathBuf>,
    /// Print help
    #[arg(short = 'h', long, global = true, action = ArgAction::Help, help_heading = "Other")]
    help: Option<bool>,
    /// Print the version
    #[arg(short = 'V', long, action = ArgAction::Version, help_heading = "Other")]
    version: Option<bool>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Set up an empty folder: configuration, certificate and the owner account
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "s1post-server setup --login <NAME> --password-stdin [OPTIONS]")]
    Setup(Box<SetupArgs>),
    /// Run the server until Ctrl-C
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "s1post-server serve [OPTIONS]")]
    Serve,
    /// List every route and what key each one needs
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "s1post-server doors [OPTIONS]")]
    Doors {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Reset the password of an account
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "s1post-server reset-password <NAME> [OPTIONS]")]
    ResetPassword {
        /// Login name
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        login: String,
        /// Set the password read from stdin instead of printing a one-time link
        #[arg(long)]
        password_stdin: bool,
    },
}

#[derive(Args)]
pub struct SetupArgs {
    /// Login name of the server owner
    #[arg(long, value_name = "NAME")]
    pub login: String,
    /// Read the password from stdin, so it stays out of the shell history
    #[arg(long, required = true)]
    pub password_stdin: bool,
    /// Display name of the server owner
    #[arg(long, value_name = "NAME")]
    pub name: Option<String>,
    /// Name of the first team
    #[arg(long, value_name = "NAME")]
    pub team: Option<String>,
    /// Address the server listens on, 127.0.0.1:8443 by default
    #[arg(long, value_name = "IP:PORT")]
    pub listen: Option<SocketAddr>,
    /// Address others use to reach it, for example https://192.168.1.10:8443
    #[arg(long, value_name = "URL")]
    pub address: Option<String>,
    /// self (self-signed certificate), files (your own certificate) or proxy (behind Caddy, nginx)
    #[arg(long, value_name = "MODE", value_parser = tls_mode)]
    pub tls: Option<TlsMode>,
    /// Certificate file, used with --tls files
    #[arg(long, value_name = "FILE")]
    pub certificate: Option<PathBuf>,
    /// Private key file, used with --tls files
    #[arg(long, value_name = "FILE")]
    pub key: Option<PathBuf>,
    /// Address of a trusted proxy, used with --tls proxy; repeat for several proxies
    #[arg(long, value_name = "IP")]
    pub trusted_proxy: Vec<std::net::IpAddr>,
}

fn tls_mode(text: &str) -> Result<TlsMode, String> {
    match text {
        "self" => Ok(TlsMode::SelfSigned),
        "files" => Ok(TlsMode::Files),
        "proxy" => Ok(TlsMode::Proxy),
        _ => Err("choose self, files or proxy".into()),
    }
}

pub fn default_data() -> Result<PathBuf, Trouble> {
    if let Some(dir) = std::env::var_os("S1POST_SERVER_DATA").filter(|dir| !dir.is_empty()) {
        return Ok(dir.into());
    }
    if cfg!(target_os = "linux") {
        return Ok("/var/lib/s1post".into());
    }
    let (home, under) = if cfg!(target_os = "macos") {
        ("HOME", "Library/Application Support/s1post-server")
    } else {
        ("APPDATA", "s1post-server")
    };
    std::env::var_os(home)
        .map(|home| PathBuf::from(home).join(under))
        .ok_or_else(|| Trouble::invalid("no default location for the data; pass it with --data"))
}
