use std::{net::SocketAddr, path::PathBuf};

use clap::{ArgAction, Args, Parser, Subcommand};

use super::{
    install::{Reach, reach_named},
    member::MemberCommand,
    service::USUAL_NAME,
};
use crate::{config::TlsMode, door::error::Trouble};

pub const HELP: &str = "\
{about}

Usage: {usage}

{all-args}{after-help}";

#[derive(Parser)]
#[command(
    name = "apivo-server",
    override_usage = "apivo-server <COMMAND> [OPTIONS]",
    version,
    about = "apivo's self-hosted server: keeps the team's shared copy",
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

    /// Data folder. Defaults to APIVO_SERVER_DATA, then the machine's usual place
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
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server setup [OPTIONS]", after_help = "In a terminal, setup asks for what the options leave out.")]
    Setup(Box<SetupArgs>),
    /// Set up and run as a service that starts by itself (Linux with systemd, or macOS)
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server install [OPTIONS]", after_help = "In a terminal, install asks for what the options leave out. Running it again keeps the data and renews the program and the service.")]
    Install(Box<InstallArgs>),
    /// Run the server until Ctrl-C
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server serve [OPTIONS]")]
    Serve,
    /// Make a backup of the data folder, also while the server runs
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server backup [OPTIONS]")]
    Backup {
        /// File to write, or - for standard output. Defaults to the backup folder
        #[arg(long, value_name = "FILE")]
        to: Option<PathBuf>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Open a backup the way a restore would, without changing anything
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server check-backup <FILE> [OPTIONS]")]
    CheckBackup {
        /// The backup file
        #[arg(value_name = "FILE", help_heading = "Arguments")]
        file: PathBuf,
        /// Also try the recovery code read from stdin
        #[arg(long)]
        recovery_code_stdin: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Put a backup into an empty data folder
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server restore <FILE> [OPTIONS]", after_help = "Every session ends. API keys keep working, so check the list that is printed.")]
    Restore {
        /// The backup file
        #[arg(value_name = "FILE", help_heading = "Arguments")]
        file: PathBuf,
        /// Read the recovery code from stdin. Without one, everything is restored but the server gets new keys
        #[arg(long)]
        recovery_code_stdin: bool,
        /// Revoke every API key too
        #[arg(long)]
        revoke_keys: bool,
        /// Do not run scheduled work, for a trial restore beside the live server
        #[arg(long)]
        paused: bool,
    },
    /// Write a workspace as a folder of YAML files the app can open
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server export <WORKSPACE> --to <DIR> [OPTIONS]")]
    Export {
        /// Its name or ID
        #[arg(value_name = "WORKSPACE", help_heading = "Arguments")]
        workspace: String,
        /// An empty or new folder
        #[arg(long, value_name = "DIR")]
        to: PathBuf,
        /// Read a backup file instead of the data folder
        #[arg(long, value_name = "FILE")]
        from: Option<PathBuf>,
    },
    /// Show how the server is doing
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server status [OPTIONS]")]
    Status {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Look for trouble and say how to fix it; exits 1 when something needs attention
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server doctor [OPTIONS]")]
    Doctor {
        /// Print as JSON
        #[arg(long)]
        json: bool,
        /// Also check the clock against the Date header of this address, for example https://example.com
        #[arg(long, value_name = "URL")]
        time_from: Option<String>,
    },
    /// Show what the server logged
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server logs [OPTIONS]")]
    Logs {
        /// Keep printing new lines until Ctrl-C
        #[arg(long)]
        follow: bool,
        /// Only lines newer than this, for example 30m, 1h or 7d
        #[arg(long, value_name = "TIME")]
        since: Option<String>,
        /// Only the call with this request ID, as shown in an error message
        #[arg(long, value_name = "ID")]
        request: Option<String>,
    },
    /// Read the audit log straight from the data folder
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server audit [OPTIONS]")]
    Audit {
        /// Only entries newer than this, for example 7d
        #[arg(long, value_name = "TIME")]
        since: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Make a new recovery code for the backups made from now on
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server recovery-code")]
    RecoveryCode,
    /// List every route and what key each one needs
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server doors [OPTIONS]")]
    Doors {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Accounts for the rest of the team
    #[command(help_template = HELP, subcommand_help_heading = "Commands", subcommand_value_name = "COMMAND", override_usage = "apivo-server member <COMMAND> [OPTIONS]", arg_required_else_help = true, disable_help_subcommand = true)]
    Member {
        #[command(subcommand)]
        command: MemberCommand,
    },
    /// Check that the server on this machine answers; exits 0 or 1
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server health")]
    Health,
    /// Print the address, certificate fingerprint and invite link again
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server invite")]
    Invite,
    /// Reset the password of an account
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server reset-password <NAME> [OPTIONS]")]
    ResetPassword {
        /// Login name
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        login: String,
        /// Set the password read from stdin instead of printing a one-time code
        #[arg(long)]
        password_stdin: bool,
        /// Also turn two-factor sign-in off, for someone who lost their authenticator and recovery codes
        #[arg(long = "also-2fa")]
        also_two_factor: bool,
    },
}

#[derive(Args)]
pub struct InstallArgs {
    /// Who will use the server: me (this machine only), lan (the same network) or internet
    #[arg(long = "for", value_name = "WHO", value_parser = reach_named)]
    pub reach: Option<Reach>,
    /// Name of the service, for a second server on one machine
    #[arg(long, value_name = "NAME", default_value = USUAL_NAME)]
    pub service: String,
    #[command(flatten)]
    pub setup: SetupArgs,
}

#[derive(Args)]
pub struct SetupArgs {
    /// Login name of the server owner
    #[arg(long, value_name = "NAME")]
    pub login: Option<String>,
    /// Read the password from stdin instead of asking for it
    #[arg(long)]
    pub password_stdin: bool,
    /// Display name of the server owner
    #[arg(long, value_name = "NAME")]
    pub name: Option<String>,
    /// Name of the first team
    #[arg(long, value_name = "NAME")]
    pub team: Option<String>,
    /// Address the server listens on. Defaults to APIVO_SERVER_LISTEN, then 127.0.0.1:8443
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
    if let Some(dir) = apivo_core::env_var("SERVER_DATA") {
        return Ok(dir.into());
    }
    let usual = |app: &str| {
        if cfg!(target_os = "linux") {
            return Some(PathBuf::from("/var/lib").join(app));
        }
        let (home, under) = if cfg!(target_os = "macos") {
            ("HOME", "Library/Application Support")
        } else {
            ("APPDATA", "")
        };
        let home = PathBuf::from(std::env::var_os(home)?);
        Some(home.join(under).join(format!("{app}-server")))
    };
    let usual = |app: &str| {
        usual(app).ok_or_else(|| {
            Trouble::invalid("no default location for the data; pass it with --data")
        })
    };
    let current = usual(apivo_core::APP_NAME)?;
    Ok(set_up_at(current, usual(apivo_core::OLD_NAME)?))
}

/// A server set up under the earlier name keeps its folder: moving a database that others depend on
/// is the owner's decision.
fn set_up_at(current: PathBuf, earlier: PathBuf) -> PathBuf {
    let is_set_up = |dir: &PathBuf| dir.join(crate::config::FILE).exists();
    if !is_set_up(&current) && is_set_up(&earlier) {
        earlier
    } else {
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_set_up_under_the_earlier_name_is_still_found() {
        let base = tempfile::tempdir().unwrap();
        let (current, earlier) = (base.path().join("apivo"), base.path().join("s1post"));
        let found = || set_up_at(current.clone(), earlier.clone());
        assert_eq!(found(), current);
        std::fs::create_dir_all(&earlier).unwrap();
        std::fs::write(earlier.join(crate::config::FILE), "").unwrap();
        assert_eq!(found(), earlier);
        std::fs::create_dir_all(&current).unwrap();
        std::fs::write(current.join(crate::config::FILE), "").unwrap();
        assert_eq!(found(), current);
    }
}
