//! Flags of the commands that make monitors run: now, on schedule, or with the app closed.

use std::time::Duration;

use clap::{Args, Subcommand};

use super::OneArgs;
use super::limit;
use crate::args::HELP;

#[derive(Args, Debug)]
pub struct RunNowArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Start and exit at once; see the result later with "monitor runs"
    #[arg(
        long = "async",
        conflicts_with = "suppress_exit_code",
        help_heading = "Run"
    )]
    pub detached: bool,
    /// Limit for this run, from 1s to 1h
    #[arg(long, value_name = "DURATION", value_parser = limit, help_heading = "Run")]
    pub timeout: Option<Duration>,
    /// Always exit with code 0 once it has run
    #[arg(short = 'x', long, help_heading = "Run")]
    pub suppress_exit_code: bool,
}

#[derive(Args, Debug)]
pub struct WatchArgs {
    /// Also run monitors with a schedule that are not active on this machine
    #[arg(long, help_heading = "Run")]
    pub all: bool,
}

#[derive(Subcommand, Debug)]
pub enum BackgroundCommand {
    /// Let the operating system call s1post every minute
    #[command(help_template = HELP, override_usage = "s1post monitor background on [OPTIONS]")]
    On(ReportArgs),
    /// Stop running in the background
    #[command(help_template = HELP, override_usage = "s1post monitor background off [OPTIONS]")]
    Off(ReportArgs),
    /// Whether it is on, and whether the operating system is calling
    #[command(help_template = HELP, override_usage = "s1post monitor background status [OPTIONS]")]
    Status(ReportArgs),
}

#[derive(Args, Debug)]
pub struct ReportArgs {
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct TickArgs {
    /// The time taken as now, in milliseconds, for tests
    #[arg(long, hide = true)]
    pub at: Option<i64>,
}
