//! Flags of the commands that change a monitor.

use std::time::Duration;

use clap::{ArgGroup, Args};

use super::{OneArgs, limit};
use crate::args::duration;

/// What can be set on a monitor.
#[derive(Args, Debug, Default, PartialEq)]
#[command(next_help_heading = "Monitor")]
pub struct Settings {
    /// Collection the monitor runs
    #[arg(long, value_name = "NAME")]
    pub collection: Option<String>,
    /// Run only this folder or request. Repeated, they run in the order given, and requests added
    /// later are not picked up
    #[arg(short = 'i', long, value_name = "NAME")]
    pub item: Vec<String>,
    /// Monitor name. Defaults to the name of what it runs
    #[arg(long, value_name = "NAME")]
    pub name: Option<String>,
    /// Environment to run with. None when not given
    #[arg(short = 'e', long, value_name = "NAME")]
    pub environment: Option<String>,
    /// Five cron fields; "" runs only on demand
    #[arg(long, value_name = "CRON")]
    pub schedule: Option<String>,
    /// For example Asia/Ho_Chi_Minh. Defaults to the time zone of the machine creating the monitor
    #[arg(long, value_name = "NAME")]
    pub timezone: Option<String>,
    /// CSV or JSON file, one row per iteration. "" stops using one
    #[arg(short = 'd', long = "iteration-data", value_name = "FILE")]
    pub data: Option<String>,
    /// Number of iterations
    #[arg(short = 'n', long = "iteration-count", value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub iterations: Option<u32>,
    /// Number of times to retry a failed request
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(..=10))]
    pub retry: Option<u32>,
    /// Limit for a whole run, from 1s to 1h, for example 30s. Defaults to 10 minutes
    #[arg(long, value_name = "DURATION", value_parser = limit)]
    pub timeout: Option<Duration>,
    /// Pause between two requests
    #[arg(long, value_name = "DURATION", value_parser = duration)]
    pub delay: Option<Duration>,
    /// Do not verify the server certificate; "--insecure false" follows the app setting
    #[arg(long, value_name = "true|false", num_args = 0..=1, default_missing_value = "true", hide_possible_values = true)]
    pub insecure: Option<bool>,
    /// Do not follow redirects; "--block-redirects false" follows the app setting
    #[arg(long, value_name = "true|false", num_args = 0..=1, default_missing_value = "true", hide_possible_values = true)]
    pub block_redirects: Option<bool>,
}

#[derive(Args, Debug)]
pub struct CreateArgs {
    #[command(flatten)]
    pub settings: Settings,
    /// Skip the trial run after creating
    #[arg(long)]
    pub no_run_now: bool,
    /// Do not schedule on this machine yet
    #[arg(long)]
    pub disabled: bool,
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct UpdateArgs {
    #[command(flatten)]
    pub one: OneArgs,
    #[command(flatten)]
    pub settings: Settings,
    /// Run the whole collection again, in tree order
    #[arg(long, conflicts_with = "item", help_heading = "Monitor")]
    pub clear_items: bool,
    /// Run without an environment
    #[arg(long, conflicts_with = "environment", help_heading = "Monitor")]
    pub clear_environment: bool,
}

#[derive(Args, Debug)]
pub struct DeleteArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Do not ask
    #[arg(long, help_heading = "Delete")]
    pub yes: bool,
}

#[derive(Args, Debug)]
#[command(group = ArgGroup::new("action")
    .required(true)
    .args(["keep", "forget", "allow_scripts", "revoke_scripts"]))]
pub struct VaultArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Keep a copy of this vault item for the monitor. Repeatable, and replaces what was kept before.
    /// Needs S1POST_VAULT_PASSWORD when the vault is locked
    #[arg(long, value_name = "NAME", help_heading = "Vault")]
    pub keep: Vec<String>,
    /// Delete every kept copy
    #[arg(long, help_heading = "Vault")]
    pub forget: bool,
    /// Read the monitor's scripts that use the vault, then always allow them, like the button in the app
    #[arg(long, help_heading = "Vault")]
    pub allow_scripts: bool,
    /// Revoke vault access from the scripts of the collections the monitor runs
    #[arg(long, help_heading = "Vault")]
    pub revoke_scripts: bool,
    /// Do not ask
    #[arg(long, help_heading = "Vault")]
    pub yes: bool,
}
