//! Options of the `s1post mock` commands, except `run`.

use std::path::PathBuf;

use clap::{Args, ValueEnum};

use super::values::at_least_one;

#[derive(Args, Debug)]
pub struct GenerateArgs {
    /// Collection (name, ID, folder or Postman file), API description (file or link), dataset (name, ID
    /// or .yaml file), or CSV/JSON files. Omit for a sample shopping cart
    #[arg(
        value_name = "SOURCE",
        help_heading = "Arguments",
        conflicts_with = "update"
    )]
    pub sources: Vec<String>,
    /// static: one fixed response per route. stateful: create, update and delete work. Defaults to
    /// static, except stateful for data files
    #[arg(
        long,
        value_name = "MODE",
        hide_possible_values = true,
        help_heading = "Generate"
    )]
    pub mode: Option<GenerateMode>,
    /// Name of the mock
    #[arg(long, value_name = "NAME", help_heading = "Generate")]
    pub name: Option<String>,
    /// Port written into the mock
    #[arg(short = 'p', long, value_name = "PORT", value_parser = clap::value_parser!(u16).range(1..), help_heading = "Generate")]
    pub port: Option<u16>,
    /// Regenerate automatically when the source changes and the code has not been edited by hand
    #[arg(long, help_heading = "Generate")]
    pub sync: bool,
    /// Regenerate this mock in place from its source
    #[arg(long, value_name = "MOCK", help_heading = "Generate", conflicts_with_all = ["output", "name", "port", "mode", "sync"])]
    pub update: Option<String>,
    /// Write to this folder instead of the workspace's mocks/
    #[arg(long, value_name = "FOLDER", help_heading = "Destination")]
    pub output: Option<PathBuf>,
    /// Overwrite a mock of the same name, or code edited by hand
    #[arg(long, help_heading = "Destination")]
    pub force: bool,
    /// Allow reading source files outside the workspace: dataset sources, and sources in the mock with --update
    #[arg(long, help_heading = "Generate")]
    pub allow_outside_files: bool,
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum GenerateMode {
    Static,
    Stateful,
}

#[derive(Args, Debug)]
pub struct ListMocksArgs {
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct GetMockArgs {
    /// Name, ID or folder of the mock
    #[arg(value_name = "MOCK", help_heading = "Arguments")]
    pub mock: String,
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct StopMockArgs {
    /// Name, ID or folder of the mock
    #[arg(value_name = "MOCK", help_heading = "Arguments")]
    pub mock: String,
    /// Wait at most this many seconds for the mock to stop
    #[arg(long, value_name = "SECONDS", default_value = "15", hide_default_value = true, value_parser = at_least_one, help_heading = "Stop")]
    pub timeout: u32,
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct DeleteMockArgs {
    /// Name, ID or folder of the mock
    #[arg(value_name = "MOCK", help_heading = "Arguments")]
    pub mock: String,
    /// Do not ask. Needed when the mock cannot go to the app's trash
    #[arg(short = 'y', long, help_heading = "Delete")]
    pub yes: bool,
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct MockLogArgs {
    /// Name, ID or folder of the mock. Omit for every mock
    #[arg(value_name = "MOCK", help_heading = "Arguments")]
    pub mock: Option<String>,
    /// Only this method
    #[arg(long, value_name = "METHOD", help_heading = "Filter")]
    pub method: Option<String>,
    /// Only this status, for example 404 or 5xx
    #[arg(long, value_name = "STATUS", help_heading = "Filter")]
    pub status: Option<String>,
    /// Only matching paths, for example "/orders/*". * is any string, ? is one character
    #[arg(long, value_name = "PATTERN", help_heading = "Filter")]
    pub path: Option<String>,
    /// Since this time: 30s, 5m, 2h, 7d or an ISO time
    #[arg(long, value_name = "TIME", help_heading = "Filter")]
    pub since: Option<String>,
    /// Until this time
    #[arg(long, value_name = "TIME", help_heading = "Filter")]
    pub until: Option<String>,
    /// Maximum number of lines to show
    #[arg(long, value_name = "N", default_value = "50", hide_default_value = true, value_parser = at_least_one, help_heading = "Output")]
    pub limit: u32,
    /// Wait and print new calls
    #[arg(short = 'f', long, help_heading = "Output")]
    pub follow: bool,
    /// One call per line as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}
