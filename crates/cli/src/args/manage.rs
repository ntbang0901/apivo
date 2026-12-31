//! Commands that work on a workspace without opening the app.

use clap::{Args, Subcommand, ValueEnum};

use super::{
    CollectionCommand, Color, ConvertArgs, EnvCommand, ExampleCommand, ExportArgs, FolderCommand,
    GlobalsCommand, HELP, ImportArgs, InitArgs, RequestCommand, StatusArgs, WorkspaceCommand,
    exchange::{CONVERT_EXAMPLES, EXPORT_EXAMPLES, IMPORT_EXAMPLES},
    items::{COLLECTION_EXAMPLES, EXAMPLE_EXAMPLES, FOLDER_EXAMPLES, REQUEST_EXAMPLES},
    space::{INIT_EXAMPLES, WORKSPACE_EXAMPLES},
    variables::{ENV_EXAMPLES, GLOBALS_EXAMPLES},
};

#[derive(Args, Debug, Clone, Default)]
pub struct Common {
    /// Workspace folder, or the name of a workspace the app has opened. Defaults to the one holding the current folder
    #[arg(
        short,
        long,
        global = true,
        value_name = "FOLDER|NAME",
        help_heading = "Workspace"
    )]
    pub workspace: Option<String>,
    /// Print JSON for programs. Other messages go to stderr
    #[arg(long, global = true, help_heading = "Output")]
    pub json: bool,
    /// Print errors only; the exit code tells the result
    #[arg(long, global = true, help_heading = "Output")]
    pub silent: bool,
    /// Color severity levels: auto (default), on, off
    #[arg(
        long,
        global = true,
        value_name = "WHEN",
        help_heading = "Output",
        hide_possible_values = true
    )]
    pub color: Option<Color>,
    /// Answer yes to every prompt; required to delete without a terminal
    #[arg(short = 'y', long, global = true, help_heading = "Other")]
    pub yes: bool,
}

#[derive(Subcommand, Debug)]
pub enum ManageCommand {
    /// List, show, create and delete the workspaces on this machine
    #[command(help_template = HELP, override_usage = "apivo workspace <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true, after_help = WORKSPACE_EXAMPLES)]
    Workspace {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: WorkspaceCommand,
    },
    /// Show how this folder is set up: workspace, app and coding agent instructions
    #[command(help_template = HELP, override_usage = "apivo status [FOLDER]")]
    Status(Box<StatusArgs>),
    /// Set up a workspace in an existing repo
    #[command(help_template = HELP, override_usage = "apivo init [FOLDER] [OPTIONS]", after_help = INIT_EXAMPLES)]
    Init(Box<InitArgs>),
    /// Show and edit environments and their variables
    #[command(help_template = HELP, override_usage = "apivo env <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true, after_help = ENV_EXAMPLES)]
    Env {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: EnvCommand,
    },
    /// Show and edit the workspace globals
    #[command(help_template = HELP, override_usage = "apivo globals <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true, after_help = GLOBALS_EXAMPLES)]
    Globals {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: GlobalsCommand,
    },
    /// Show, create, edit and delete collections
    #[command(help_template = HELP, override_usage = "apivo collection <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true, after_help = COLLECTION_EXAMPLES)]
    Collection {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: CollectionCommand,
    },
    /// Show, create, edit and delete folders
    #[command(help_template = HELP, override_usage = "apivo folder <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true, after_help = FOLDER_EXAMPLES)]
    Folder {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: FolderCommand,
    },
    /// Show, create, edit and delete saved requests
    #[command(help_template = HELP, override_usage = "apivo request <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true, after_help = REQUEST_EXAMPLES)]
    Request {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: RequestCommand,
    },
    /// Show, create, edit and delete request examples
    #[command(help_template = HELP, override_usage = "apivo example <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true, after_help = EXAMPLE_EXAMPLES)]
    Example {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: ExampleCommand,
    },
    /// Import files, folders, links or pasted text from other apps into a workspace
    #[command(help_template = HELP, override_usage = "apivo import <SOURCE>... [OPTIONS]", after_help = IMPORT_EXAMPLES)]
    Import(Box<ImportArgs>),
    /// Export collections and environments to Postman files or another format
    #[command(help_template = HELP, override_usage = "apivo export [ITEM]... [OPTIONS]", after_help = EXPORT_EXAMPLES)]
    Export(Box<ExportArgs>),
    /// Convert another app's file to a different format, without a workspace
    #[command(help_template = HELP, override_usage = "apivo convert <SOURCE>... [OPTIONS]", after_help = CONVERT_EXAMPLES)]
    Convert(Box<ConvertArgs>),
    /// Describe the commands, or one item, for people and coding agents
    #[command(help_template = HELP, override_usage = "apivo describe [ITEM] [OPTIONS]", after_help = DESCRIBE_EXAMPLES)]
    Describe(Box<DescribeArgs>),
    /// Check workspace files before committing or merging
    #[command(help_template = HELP, override_usage = "apivo lint [ITEM] [OPTIONS]", after_help = LINT_EXAMPLES)]
    Lint(Box<LintArgs>),
    /// Find requests, collections, folders, environments, datasets, mocks, specs and workspaces
    #[command(help_template = HELP, override_usage = "apivo search [TEXT] [OPTIONS]", after_help = SEARCH_EXAMPLES)]
    Search(Box<SearchArgs>),
    /// Check a collection against the API specification it came from
    #[command(help_template = HELP, override_usage = "apivo spec <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true)]
    Spec {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: SpecCommand,
    },
}

#[derive(Subcommand, Debug)]
pub enum SpecCommand {
    /// List what differs between a collection and its specification. Writes nothing
    #[command(help_template = HELP, override_usage = "apivo spec check <COLLECTION> [OPTIONS]", after_help = SPEC_EXAMPLES)]
    Check {
        /// Name, ID or folder of the collection
        #[arg(value_name = "COLLECTION", help_heading = "Arguments")]
        collection: String,
        /// Specification file or http(s) address. Defaults to the one the collection is linked to
        #[arg(long, value_name = "FILE|URL", help_heading = "Options")]
        spec: Option<String>,
    },
}

const SPEC_EXAMPLES: &str = "\
Exit codes:
  0  The collection matches the specification
  1  They differ
  2  Invalid command, or the collection or the specification could not be read

Examples:
  apivo spec check 'Shop'
  apivo spec check 'Shop' --spec openapi.yaml --json";

#[derive(Args, Debug)]
pub struct DescribeArgs {
    /// A collection, folder, request, environment, dataset, mock or globals. Omit to describe the commands
    #[arg(value_name = "ITEM", help_heading = "Arguments")]
    pub place: Option<String>,
    /// Print the documentation of every command as Markdown
    #[arg(long, help_heading = "Output", conflicts_with_all = ["place", "json"])]
    pub markdown: bool,
    /// Print a man page, for example to save as ~/.local/share/man/man1/apivo.1
    #[arg(long, help_heading = "Output", conflicts_with_all = ["place", "json", "markdown"])]
    pub man: bool,
    #[command(flatten)]
    pub common: Common,
}

const DESCRIBE_EXAMPLES: &str = "\
Examples:
  apivo describe --json
  apivo describe 'Shop/Orders/Get'";

#[derive(Args, Debug)]
pub struct SearchArgs {
    /// Text to find anywhere, ignoring case and accents
    #[arg(value_name = "TEXT", help_heading = "Arguments")]
    pub text: Option<String>,
    /// Only this kind: request, collection, folder, environment, dataset, mock, workspace, spec.
    /// Repeatable
    #[arg(
        long,
        value_name = "KIND",
        help_heading = "Filter",
        hide_possible_values = true
    )]
    pub kind: Vec<SearchKind>,
    /// Only requests with this method
    #[arg(long, value_name = "METHOD", help_heading = "Filter")]
    pub method: Option<String>,
    /// Only items with this tag
    #[arg(long, value_name = "TAG", help_heading = "Filter")]
    pub tag: Option<String>,
    /// Search only inside this collection or folder
    #[arg(long = "in", value_name = "PLACE", help_heading = "Filter")]
    pub within: Option<String>,
    /// Expression over the fields kind, name, method, url, tag, auth, collection, path, variable,
    /// type, id, workspaceId, collectionId, requestId, environmentId, datasetId, mockId
    #[arg(long, value_name = "EXPRESSION", help_heading = "Filter")]
    pub filter: Option<String>,
    /// The same conditions as JSON, overriding --filter: {"$and":[{"method":{"$eq":"GET"}}]}
    #[arg(long, value_name = "JSON", help_heading = "Filter")]
    pub filter_json: Option<String>,
    /// Match case
    #[arg(long, help_heading = "Filter")]
    pub case: bool,
    /// The text is a regular expression
    #[arg(long, help_heading = "Filter")]
    pub regex: bool,
    /// Search every workspace the app has opened on this machine
    #[arg(long, help_heading = "Filter", conflicts_with = "within")]
    pub all_workspaces: bool,
    /// Maximum number of results to print. Defaults to 50
    #[arg(
        short = 'n',
        long,
        value_name = "N",
        default_value_t = 50,
        hide_default_value = true,
        help_heading = "Output"
    )]
    pub limit: usize,
    /// Skip this many results; use `nextCursor` from the previous run
    #[arg(
        long,
        value_name = "N",
        default_value_t = 0,
        hide_default_value = true,
        help_heading = "Output"
    )]
    pub cursor: usize,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchKind {
    Request,
    Collection,
    Folder,
    Environment,
    Dataset,
    Mock,
    Workspace,
    Spec,
}

#[derive(Args, Debug)]
pub struct LintArgs {
    /// Check only this: a file, folder, "globals", or the name of a collection, environment or request
    #[arg(value_name = "ITEM", help_heading = "Arguments")]
    pub place: Option<String>,
    /// Fix what can be fixed automatically: duplicate IDs and mismatched file names
    #[arg(long, help_heading = "Fix")]
    pub fix: bool,
    /// With --fix, also drop unknown keys from the files
    #[arg(long, help_heading = "Fix", requires = "fix")]
    pub drop_unknown: bool,
    /// Only check scripts: syntax, existing pm.* calls, no leftover SoapUI ${...}
    #[arg(long, help_heading = "Checks")]
    pub scripts: bool,
    /// With --scripts, unconverted Groovy expressions are only warnings
    #[arg(long, help_heading = "Checks", requires = "scripts")]
    pub allow_pending: bool,
    /// Lowest severity that exits with code 1: warning or error
    #[arg(
        short,
        long,
        hide_possible_values = true,
        hide_default_value = true,
        value_name = "LEVEL",
        default_value = "error",
        help_heading = "Checks"
    )]
    pub fail_severity: Severity,
    /// Output format: github (GitHub Actions annotations), gitlab (Code Quality report) or csv
    #[arg(
        long,
        hide_possible_values = true,
        value_name = "FORMAT",
        conflicts_with = "json",
        help_heading = "Output"
    )]
    pub format: Option<LintFormat>,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum LintFormat {
    Github,
    Gitlab,
    Csv,
}

impl ManageCommand {
    pub fn common(&self) -> &Common {
        match self {
            Self::Env { common, .. }
            | Self::Globals { common, .. }
            | Self::Collection { common, .. }
            | Self::Folder { common, .. }
            | Self::Request { common, .. }
            | Self::Example { common, .. }
            | Self::Workspace { common, .. }
            | Self::Spec { common, .. } => common,
            Self::Status(args) => &args.common,
            Self::Init(args) => &args.common,
            Self::Describe(args) => &args.common,
            Self::Import(args) => &args.common,
            Self::Export(args) => &args.common,
            Self::Convert(args) => &args.common,
            Self::Lint(args) => &args.common,
            Self::Search(args) => &args.common,
        }
    }
}

const LINT_EXAMPLES: &str = "\
Exit codes:
  0  No errors
  1  Errors, or warnings with --fail-severity warning
  2  Invalid command, or the workspace could not be read

Examples:
  apivo lint
  apivo lint 'Shop' --fix
  apivo lint --format github";

const SEARCH_EXAMPLES: &str = "\
Examples:
  apivo search order
  apivo search /api/v1 --kind request --method POST
  apivo search --filter 'method IN (PUT, PATCH) AND tag != old' --json
  apivo search checkout --all-workspaces";
