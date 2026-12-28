//! Flags of `env` and `globals`.

use clap::{Args, Subcommand};

use super::HELP;

pub(super) const ENV_EXAMPLES: &str = "\
Examples:
  s1post env list
  s1post env create Staging url=https://staging.example.com --extends Shared
  s1post env set Prod url=https://api.example.com
  echo \"$TOKEN\" | s1post env set Prod token --secret
  s1post env get Prod url";

pub(super) const GLOBALS_EXAMPLES: &str = "\
Examples:
  s1post globals get
  s1post globals set version=2 region=vn
  s1post globals unset region";

#[derive(Subcommand, Debug)]
pub enum EnvCommand {
    /// List environments
    #[command(help_template = HELP, override_usage = "s1post env list [OPTIONS]")]
    List {
        /// Only environments whose name contains this text
        #[arg(short, long, value_name = "TEXT", help_heading = "Filter")]
        filter: Option<String>,
    },
    /// Show an environment, or the value of one of its variables
    #[command(help_template = HELP, override_usage = "s1post env get <ENV> [VARIABLE]")]
    Get {
        /// Name, ID or file of the environment
        #[arg(value_name = "ENV", help_heading = "Arguments")]
        env: String,
        /// Print only the value of this variable
        #[arg(value_name = "VARIABLE", help_heading = "Arguments")]
        name: Option<String>,
    },
    /// Create an environment
    #[command(help_template = HELP, override_usage = "s1post env create <NAME> [NAME=VALUE]... [OPTIONS]")]
    Create {
        /// Name of the new item
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        name: String,
        /// Variables to start the environment with
        #[arg(value_name = "NAME=VALUE", help_heading = "Arguments")]
        values: Vec<String>,
        /// Inherit variables from this environment, then add its own
        #[arg(long, value_name = "ENV", help_heading = "Environment")]
        extends: Option<String>,
        /// A note about the environment
        #[arg(long, value_name = "TEXT", help_heading = "Environment")]
        description: Option<String>,
        /// Color that marks it in the app, for example red
        #[arg(long, value_name = "COLOR", help_heading = "Environment")]
        color: Option<String>,
        /// Mark as production; the app warns when sending
        #[arg(long, help_heading = "Environment")]
        careful: bool,
        /// Mark as production; confirm before sending a request that can change data
        #[arg(long, help_heading = "Environment")]
        confirm_changes: bool,
        /// Write a value that looks like a secret into the file anyway, when you know it is not one
        #[arg(long, help_heading = "Environment")]
        plain: bool,
        /// Replace an environment of the same name, keeping its ID. Local values and secrets
        /// this machine holds for the old one are dropped too
        #[arg(long, help_heading = "Environment")]
        force: bool,
    },
    /// Set variable values, adding variables that do not exist
    #[command(help_template = HELP, override_usage = "s1post env set <ENV> <NAME=VALUE>... [OPTIONS]", after_help = SET_EXAMPLES)]
    Set {
        /// Name, ID or file of the environment
        #[arg(value_name = "ENV", help_heading = "Arguments")]
        env: String,
        #[command(flatten)]
        change: SetArgs,
    },
    /// Remove variables from an environment
    #[command(help_template = HELP, override_usage = "s1post env unset <ENV> <VARIABLE>...")]
    Unset {
        /// Name, ID or file of the environment
        #[arg(value_name = "ENV", help_heading = "Arguments")]
        env: String,
        /// Variable names
        #[arg(value_name = "VARIABLE", required = true, help_heading = "Arguments")]
        names: Vec<String>,
    },
    /// Delete an environment. The file goes to the app's trash
    #[command(help_template = HELP, override_usage = "s1post env delete <ENV> [--yes]")]
    Delete {
        /// Name, ID or file of the environment
        #[arg(value_name = "ENV", help_heading = "Arguments")]
        env: String,
    },
}

impl EnvCommand {
    /// May write to the workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::List { .. } | Self::Get { .. })
    }
}

#[derive(Subcommand, Debug)]
pub enum GlobalsCommand {
    /// Show all globals, or the value of one
    #[command(help_template = HELP, override_usage = "s1post globals get [VARIABLE]", visible_alias = "list")]
    Get {
        /// Print only the value of this variable
        #[arg(value_name = "VARIABLE", help_heading = "Arguments")]
        name: Option<String>,
    },
    /// Set global variable values, adding variables that do not exist
    #[command(help_template = HELP, override_usage = "s1post globals set <NAME=VALUE>... [OPTIONS]")]
    Set {
        #[command(flatten)]
        change: SetArgs,
    },
    /// Remove globals
    #[command(help_template = HELP, override_usage = "s1post globals unset <VARIABLE>...")]
    Unset {
        /// Variable names
        #[arg(value_name = "VARIABLE", required = true, help_heading = "Arguments")]
        names: Vec<String>,
    },
}

impl GlobalsCommand {
    /// May write to the workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::Get { .. })
    }
}

#[derive(Args, Debug)]
pub struct SetArgs {
    /// NAME=VALUE pairs. With --secret and --vault give only the variable name
    #[arg(value_name = "NAME=VALUE", required = true, help_heading = "Arguments")]
    pub values: Vec<String>,
    /// Secret variable: the value is prompted for in the terminal or read from stdin, and stored on this machine, not in the file
    #[arg(long, help_heading = "Variable", conflicts_with = "vault")]
    pub secret: bool,
    /// Secret variable that takes its value from this vault item
    #[arg(long, value_name = "ITEM", help_heading = "Variable")]
    pub vault: Option<String>,
    /// A note for the variable
    #[arg(long, value_name = "TEXT", help_heading = "Variable")]
    pub description: Option<String>,
    /// Disable the variable
    #[arg(long, help_heading = "Variable", conflicts_with = "enable")]
    pub disable: bool,
    /// Enable a disabled variable
    #[arg(long, help_heading = "Variable")]
    pub enable: bool,
    /// Drop this machine's local value, so the value just written takes effect
    #[arg(long, help_heading = "Variable")]
    pub forget_local: bool,
    /// Write a value that looks like a secret into the file anyway, when you know it is not one
    #[arg(long, help_heading = "Variable", conflicts_with_all = ["secret", "vault"])]
    pub plain: bool,
}

const SET_EXAMPLES: &str = "\
Examples:
  s1post env set Prod url=https://api.example.com timeout=30
  echo \"$TOKEN\" | s1post env set Prod token --secret
  s1post env set Prod apiKey --vault prod-key";
