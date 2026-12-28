//! Flags of the machine's workspace commands, `status` and `init`.

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use super::{Common, HELP};

pub(super) const WORKSPACE_EXAMPLES: &str = "\
Examples:
  s1post workspace list
  s1post workspace context --json
  s1post workspace create ~/api/shop --name 'Shop'
  s1post workspace activity --limit 5";

pub(super) const INIT_EXAMPLES: &str = "\
In a repo that already holds other files, the workspace is created in an s1post/ folder.

Examples:
  s1post init
  s1post init --spec docs/openapi.yaml --agent-note
  s1post init ./api-tests --name 'API tests' --dry-run

Exit codes:
  0  Set up, or the workspace already existed
  2  Invalid command, or several API descriptions were found and none was chosen with --spec";

#[derive(Subcommand, Debug)]
pub enum WorkspaceCommand {
    /// List the workspaces the app has opened on this machine
    #[command(help_template = HELP, override_usage = "s1post workspace list [OPTIONS]")]
    List {
        /// Only those whose name or path contains this text
        #[arg(long, value_name = "TEXT", help_heading = "Filter")]
        filter: Option<String>,
        /// Include archived workspaces
        #[arg(long, help_heading = "Filter")]
        all: bool,
    },
    /// Show the name, location and item counts of a workspace
    #[command(help_template = HELP, override_usage = "s1post workspace get [WORKSPACE]")]
    Get {
        /// Name or folder. Defaults to the workspace holding the current folder
        #[arg(value_name = "WORKSPACE", help_heading = "Arguments")]
        place: Option<String>,
    },
    /// Overview of a workspace: collections, requests, environments, mocks and recent changes
    #[command(help_template = HELP, override_usage = "s1post workspace context [WORKSPACE] [OPTIONS]")]
    Context {
        /// Name or folder. Defaults to the workspace holding the current folder
        #[arg(value_name = "WORKSPACE", help_heading = "Arguments")]
        place: Option<String>,
        /// Only these sections: collections, requests, environments, datasets, mocks, specs, activity.
        /// Repeatable
        #[arg(
            long,
            value_name = "SECTION",
            help_heading = "Filter",
            hide_possible_values = true
        )]
        section: Vec<Section>,
        /// Maximum number of entries per section. Defaults to 25
        #[arg(
            long,
            value_name = "N",
            default_value_t = 25,
            hide_default_value = true,
            help_heading = "Filter"
        )]
        limit: usize,
    },
    /// Create a workspace in a folder
    #[command(help_template = HELP, override_usage = "s1post workspace create <FOLDER> [OPTIONS]")]
    Create {
        /// Folder of the workspace
        #[arg(value_name = "FOLDER", help_heading = "Arguments")]
        dir: PathBuf,
        /// Workspace name. Defaults to the folder name
        #[arg(long, value_name = "NAME", help_heading = "New workspace")]
        name: Option<String>,
        /// A note about the workspace
        #[arg(
            long,
            visible_alias = "summary",
            value_name = "TEXT",
            help_heading = "New workspace"
        )]
        description: Option<String>,
    },
    /// Delete a workspace: files go to the system trash; secrets and history on this machine are erased
    #[command(help_template = HELP, override_usage = "s1post workspace delete <WORKSPACE> [--yes]")]
    Delete {
        /// Name or folder of the workspace
        #[arg(value_name = "WORKSPACE", help_heading = "Arguments")]
        place: String,
    },
    /// Who changed what, and when: from the versions the app keeps on this machine and from Git
    #[command(help_template = HELP, override_usage = "s1post workspace activity [WORKSPACE] [OPTIONS]")]
    Activity {
        /// Name or folder of the workspace
        #[arg(value_name = "WORKSPACE", help_heading = "Arguments")]
        place: Option<String>,
        /// Maximum number of changes to show. Defaults to 20
        #[arg(
            long,
            value_name = "N",
            default_value_t = 20,
            hide_default_value = true,
            help_heading = "Filter"
        )]
        limit: usize,
        /// Only commits by people whose name contains this text
        #[arg(long, value_name = "NAME", help_heading = "Filter")]
        contributor: Option<String>,
        /// Only changes of this type. Repeatable
        #[arg(
            long = "type",
            value_name = "TYPE",
            help_heading = "Filter",
            value_enum
        )]
        kinds: Vec<ElementKind>,
        /// Print Markdown to paste into a merge request description or a report
        #[arg(long, help_heading = "Output", conflicts_with = "json")]
        markdown: bool,
        /// Only count the items added, edited and deleted each time, without names
        #[arg(long, help_heading = "Output")]
        brief: bool,
    },
    /// Add a workspace folder to the app's list
    #[command(help_template = HELP, override_usage = "s1post workspace add <FOLDER>", visible_alias = "connect")]
    Add {
        /// Folder of the workspace
        #[arg(value_name = "FOLDER", help_heading = "Arguments")]
        dir: PathBuf,
    },
    /// Remove from the app's list without touching files
    #[command(help_template = HELP, override_usage = "s1post workspace forget <WORKSPACE>", visible_alias = "disconnect")]
    Forget {
        /// Name or folder of the workspace
        #[arg(value_name = "WORKSPACE", help_heading = "Arguments")]
        place: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Section {
    Collections,
    Requests,
    Environments,
    Datasets,
    Mocks,
    Specs,
    Activity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ElementKind {
    Collection,
    Folder,
    Request,
    Websocket,
    Grpc,
    Environment,
    Dataset,
    Mock,
}

#[derive(Args, Debug)]
pub struct StatusArgs {
    /// Folder to inspect. Defaults to the current folder
    #[arg(value_name = "FOLDER", help_heading = "Arguments")]
    pub dir: Option<PathBuf>,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Args, Debug)]
pub struct InitArgs {
    /// Folder for the workspace. Defaults to the current folder, or s1post/ when it holds other files
    #[arg(value_name = "FOLDER", help_heading = "Arguments")]
    pub dir: Option<PathBuf>,
    /// Workspace name. Defaults to the project folder name
    #[arg(long, value_name = "NAME", help_heading = "New workspace")]
    pub name: Option<String>,
    /// Import this API description into the workspace. When omitted, the folder is searched for one
    #[arg(long, value_name = "FILE", help_heading = "API description")]
    pub spec: Option<PathBuf>,
    /// Do not import an API description
    #[arg(long, help_heading = "API description", conflicts_with = "spec")]
    pub no_spec: bool,
    /// Write short instructions for coding agents to AGENTS.md or CLAUDE.md
    #[arg(long, help_heading = "Coding agent")]
    pub agent_note: bool,
    /// Do not ask and do not write instructions
    #[arg(long, help_heading = "Coding agent", conflicts_with = "agent_note")]
    pub no_agent_note: bool,
    /// Show what would be done without writing anything
    #[arg(long, help_heading = "Other")]
    pub dry_run: bool,
    #[command(flatten)]
    pub common: Common,
}
