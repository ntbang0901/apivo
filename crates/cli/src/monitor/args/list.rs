//! Flags of the viewing commands: the list, past runs and metrics.

use clap::{Args, Subcommand, ValueEnum};

use super::OneArgs;
use crate::args::{HELP, at_least_one};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Health {
    Healthy,
    Unhealthy,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum State {
    Active,
    Paused,
    Removed,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Sort {
    Name,
    Next,
}

#[derive(Args, Debug)]
#[command(next_help_heading = "Filter")]
pub struct ListArgs {
    /// healthy, unhealthy (failing) or unknown
    #[arg(long, value_name = "HEALTH", hide_possible_values = true)]
    pub health: Option<Health>,
    /// active (scheduled on this machine), paused or removed (deleted)
    #[arg(long, value_name = "STATE", hide_possible_values = true)]
    pub state: Option<State>,
    /// Only monitors running something in this collection
    #[arg(long, value_name = "NAME")]
    pub collection: Option<String>,
    /// Only monitors running with this environment
    #[arg(long, value_name = "NAME")]
    pub environment: Option<String>,
    /// name (by name, the default) or next (soonest next run first)
    #[arg(
        long,
        value_name = "ORDER",
        default_value = "name",
        hide_default_value = true,
        hide_possible_values = true
    )]
    pub sort: Sort,
    /// Maximum number of monitors to list
    #[arg(long, value_name = "N", value_parser = at_least_one)]
    pub limit: Option<u32>,
    /// Continue after the monitor with this ID, given at the end of the previous page
    #[arg(long, value_name = "ID")]
    pub cursor: Option<String>,
    /// Print only these columns, comma separated: name, state, health, schedule, last, next,
    /// collection, environment, id
    #[arg(
        long,
        value_name = "COLUMN",
        value_delimiter = ',',
        hide_possible_values = true,
        conflicts_with = "json",
        help_heading = "Output"
    )]
    pub columns: Vec<Column>,
    /// Do not print the header row
    #[arg(long, conflicts_with = "json", help_heading = "Output")]
    pub no_headers: bool,
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Column {
    Name,
    State,
    Health,
    Schedule,
    Last,
    Next,
    Collection,
    Environment,
    Id,
}

#[derive(Args, Debug)]
pub struct RunsArgs {
    #[command(subcommand)]
    pub command: Option<RunsCommand>,
    /// Name or ID of the monitor
    #[arg(value_name = "MONITOR", required = true, help_heading = "Arguments")]
    pub monitor: Option<String>,
    /// Only runs with this result, repeatable: passed, failed, error, timedOut, blocked, stopped,
    /// missed, offline, slept
    #[arg(long, value_name = "RESULT", value_parser = ["passed", "failed", "error", "timedOut", "blocked", "stopped", "missed", "offline", "slept"], hide_possible_values = true, help_heading = "Filter")]
    pub result: Vec<String>,
    /// What started it: schedule, manual (run from the app) or cli (command line)
    #[arg(long, value_name = "TRIGGER", value_parser = ["schedule", "manual", "cli"], hide_possible_values = true, help_heading = "Filter")]
    pub trigger: Option<String>,
    /// Since when: 30m, 24h, 7d or 2026-05-31
    #[arg(long, value_name = "TIME", help_heading = "Filter")]
    pub since: Option<String>,
    /// Maximum number of runs to show. Defaults to 20
    #[arg(
        long,
        value_name = "N",
        value_parser = at_least_one,
        default_value_t = 20,
        hide_default_value = true,
        help_heading = "Filter"
    )]
    pub limit: u32,
    /// Show runs older than this number, given at the end of the previous page
    #[arg(long, value_name = "N", help_heading = "Filter")]
    pub cursor: Option<i64>,
    /// Only failed runs
    #[arg(long, conflicts_with = "result", help_heading = "Filter")]
    pub failed_only: bool,
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Subcommand, Debug)]
pub enum RunsCommand {
    /// View one run by the number in the RUN column
    #[command(help_template = HELP, override_usage = "s1post monitor runs get <RUN> [OPTIONS]")]
    Get {
        /// Run number
        #[arg(value_name = "RUN", help_heading = "Arguments")]
        number: i64,
        /// Only failed requests
        #[arg(long, help_heading = "Filter")]
        failed_only: bool,
        /// Print as JSON
        #[arg(long, help_heading = "Output")]
        json: bool,
    },
}

#[derive(Args, Debug)]
pub struct MetricsArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Since when: 24h, 30d or 2026-05-31. Defaults to 7 days ago
    #[arg(long, value_name = "TIME", help_heading = "Filter")]
    pub since: Option<String>,
    /// Until when. Defaults to now
    #[arg(long, value_name = "TIME", help_heading = "Filter")]
    pub until: Option<String>,
    /// Maximum number of requests to list. Defaults to 10
    #[arg(
        long,
        value_name = "N",
        value_parser = at_least_one,
        default_value_t = 10,
        hide_default_value = true,
        help_heading = "Filter"
    )]
    pub limit: u32,
}
