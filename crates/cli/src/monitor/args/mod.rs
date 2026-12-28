use std::{path::PathBuf, time::Duration};

use clap::{Args, Subcommand};
use s1post_service::RUN_LIMITS;

use crate::args::{HELP, duration};

mod change;
mod list;
mod run;

pub use change::{CreateArgs, DeleteArgs, Settings, UpdateArgs, VaultArgs};
pub use list::{Column, Health, ListArgs, MetricsArgs, RunsArgs, RunsCommand, Sort, State};
pub use run::{BackgroundCommand, RunNowArgs, TickArgs, WatchArgs};

const EXIT_CODES: &str = "\
Exit codes:
  0  The run passed
  1  The run failed or could not run
  2  Invalid command, or the workspace or monitor could not be read";

const SCHEDULE: &str = "A schedule is five cron fields: minute, hour, day, month, weekday. For \
                        example \"*/15 * * * *\" is every 15 minutes, \"0 8 * * mon-fri\" is 8 am \
                        on weekdays. Leave it empty to run only on demand. Monitors run on this \
                        machine, so it has to be awake; to run with the app closed too use \
                        \"s1post monitor background on\".";

/// The limit typed must be the limit the run really uses, never silently adjusted.
fn limit(text: &str) -> Result<Duration, String> {
    let limit = duration(text)?;
    let millis = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
    match millis == 0 || RUN_LIMITS.contains(&millis) {
        true => Ok(limit),
        false => Err("a run limit is from 1s to 1h, or 0 for the default of 10 minutes".into()),
    }
}

#[derive(Args, Debug)]
pub struct MonitorArgs {
    /// Workspace folder. Searched for from the current folder upwards when not given
    #[arg(long, global = true, value_name = "FOLDER", help_heading = "Workspace")]
    pub workspace: Vec<PathBuf>,
    #[command(subcommand)]
    pub command: MonitorCommand,
}

#[derive(Subcommand, Debug)]
pub enum MonitorCommand {
    /// List the monitors of a workspace
    #[command(help_template = HELP, override_usage = "s1post monitor list [OPTIONS]")]
    List(ListArgs),
    /// Show the settings, last run, next run and anything to fix
    #[command(help_template = HELP, override_usage = "s1post monitor get <MONITOR> [OPTIONS]")]
    Get(OneArgs),
    /// Create a monitor and do a trial run
    #[command(help_template = HELP, override_usage = "s1post monitor create --collection <NAME> [OPTIONS]", after_help = SCHEDULE)]
    Create(Box<CreateArgs>),
    /// Edit a monitor
    #[command(help_template = HELP, override_usage = "s1post monitor update <MONITOR> [OPTIONS]", after_help = SCHEDULE)]
    Update(Box<UpdateArgs>),
    /// Pause the schedule on this machine
    #[command(help_template = HELP, override_usage = "s1post monitor pause <MONITOR>")]
    Pause(OneArgs),
    /// Turn on the schedule on this machine
    #[command(help_template = HELP, override_usage = "s1post monitor resume <MONITOR>")]
    Resume(OneArgs),
    /// Delete a monitor; it can be restored while it stays in the trash
    #[command(help_template = HELP, override_usage = "s1post monitor delete <MONITOR> [OPTIONS]")]
    Delete(DeleteArgs),
    /// Restore a deleted monitor
    #[command(help_template = HELP, override_usage = "s1post monitor restore <MONITOR>")]
    Restore(OneArgs),
    /// Let a monitor use the vault: keep copies for when it is locked, allow scripts to read it
    #[command(help_template = HELP, override_usage = "s1post monitor vault <MONITOR> --keep <NAME>... [OPTIONS]\n       s1post monitor vault <MONITOR> --forget\n       s1post monitor vault <MONITOR> --allow-scripts [OPTIONS]\n       s1post monitor vault <MONITOR> --revoke-scripts")]
    Vault(VaultArgs),
    /// Run once now and wait for the result
    #[command(help_template = HELP, override_usage = "s1post monitor run <MONITOR> [OPTIONS]", after_help = EXIT_CODES)]
    Run(RunNowArgs),
    /// View past runs
    #[command(help_template = HELP, override_usage = "s1post monitor runs <MONITOR> [OPTIONS]\n       s1post monitor runs get <RUN> [OPTIONS]", args_conflicts_with_subcommands = true, subcommand_negates_reqs = true, subcommand_help_heading = "Commands")]
    Runs(RunsArgs),
    /// Show wait times and failed runs
    #[command(help_template = HELP, override_usage = "s1post monitor metrics <MONITOR> [OPTIONS]")]
    Metrics(MetricsArgs),
    /// Run the schedules from this terminal until Ctrl-C, for machines without the app open
    #[command(help_template = HELP, override_usage = "s1post monitor watch [OPTIONS]")]
    Watch(WatchArgs),
    /// Run monitors with the app closed too
    #[command(help_template = HELP, override_usage = "s1post monitor background <on|off|status> [OPTIONS]", subcommand_help_heading = "Commands", arg_required_else_help = true)]
    Background {
        #[command(subcommand)]
        command: BackgroundCommand,
    },
    /// One tick of the clock, for the operating system to call every minute
    #[command(hide = true)]
    Tick(TickArgs),
}

#[derive(Args, Debug)]
pub struct OneArgs {
    /// Name or ID of the monitor
    #[arg(value_name = "MONITOR", help_heading = "Arguments")]
    pub monitor: String,
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}
