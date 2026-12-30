mod account;
mod dataset;
mod exchange;
mod items;
mod manage;
mod mock;
mod space;
mod values;
mod variables;

pub use account::*;
pub use exchange::*;
pub use items::*;
pub use manage::*;
pub use space::*;
pub use variables::*;

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};

pub use dataset::*;
pub use mock::{
    DeleteMockArgs, GenerateArgs, GenerateMode, GetMockArgs, ListMocksArgs, MockLogArgs,
    StopMockArgs,
};
pub(crate) use values::{at_least_one, duration};
use values::{count, memory, pair, report_target, size};

pub(crate) const HELP: &str = "\
{about}

Usage: {usage}

{all-args}{after-help}";

const EXIT_CODES: &str = "\
Exit codes:
  0    Everything passed
  1    A test failed, a script errored, a request could not be sent, or time ran out
  2    Invalid command, or a file could not be read or written
  129  The terminal window was closed
  130  Ctrl-C was pressed
  143  Stopped by SIGTERM";

const OPEN_EXIT_CODES: &str = "\
Exit codes:
  0  The app was opened
  2  No such folder, an invalid link, or the app was not found";

const SEND_NOTES: &str = "\
A saved request uses its variables, authorization, cookies, scripts and vault as in the app, with \
the environment selected in the app when there is no -e. Flags override this send only, not the \
file.

Examples:
  apivo send https://api.example.com/users
  apivo send 'Shop/Orders/Get' -e Staging
  apivo send collections/shop/orders/get.request.yaml -H 'X-Debug: 1'

Exit codes:
  0  The server replied 2xx or 3xx and every test passed
  1  Another status, the request could not be sent, a test failed or a script errored
  2  Invalid command, or a file could not be read or written";

const SCAN_EXIT_CODES: &str = "\
Exit codes:
  0  No secrets found
  1  Possible secrets found
  2  Invalid command, or a file could not be read

Custom patterns written in the app on this machine are used too.

To use as a pre-commit hook, put `apivo scan` in .git/hooks/pre-commit. It checks the files \
currently in the folder, not only what was `git add`ed.";

const VAULT_NOTES: &str = "\
Environment variables:
  APIVO_VAULT_PASSWORD  Vault password, to avoid the prompt when running in CI
  APIVO_DATA            Data folder, if the app does not use the default location";

#[derive(Parser, Debug)]
#[command(
    name = "apivo",
    version,
    about = "Send requests and run API collections from the command line",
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

    /// Print help
    #[arg(short = 'h', long, global = true, action = ArgAction::Help, help_heading = "Other")]
    help: Option<bool>,
    /// Print the version
    #[arg(
        short = 'V',
        short_alias = 'v',
        long,
        action = ArgAction::Version,
        help_heading = "Other"
    )]
    version: Option<bool>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    #[command(flatten)]
    Manage(ManageCommand),
    /// Run one or more collections
    #[command(help_template = HELP, override_usage = "apivo run <COLLECTION>... [OPTIONS]", args_override_self = true, after_help = EXIT_CODES)]
    Run(Box<RunArgs>),
    /// Print the shell completion script
    #[command(help_template = HELP, override_usage = "apivo completion <SHELL>", after_help = COMPLETION_EXAMPLES)]
    Completion {
        /// zsh, bash or fish
        #[arg(
            value_name = "SHELL",
            hide_possible_values = true,
            help_heading = "Arguments"
        )]
        shell: Shell,
    },
    /// Turn a Newman command into the equivalent apivo command
    #[command(help_template = HELP, override_usage = "apivo from-newman [--json] -- <NEWMAN COMMAND>...", after_help = NEWMAN_EXAMPLES)]
    FromNewman {
        /// The whole command in quotes, or written after --
        #[arg(
            value_name = "COMMAND",
            required = true,
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help_heading = "Arguments"
        )]
        command: Vec<String>,
        /// Print as JSON
        #[arg(long, help_heading = "Output")]
        json: bool,
    },
    /// Send one request
    #[command(help_template = HELP, override_usage = "apivo send [METHOD] <URL|REQUEST> [OPTIONS]", after_help = SEND_NOTES)]
    Send(Box<SendArgs>),
    /// Find hardcoded passwords, tokens and keys before they get into Git
    #[command(help_template = HELP, override_usage = "apivo scan [FOLDER|FILE] [OPTIONS]", after_help = SCAN_EXIT_CODES)]
    Scan(ScanArgs),
    /// Open the app, optionally with a workspace folder or an apivo:// link
    #[command(help_template = HELP, override_usage = "apivo open [FOLDER|LINK]...", after_help = OPEN_EXIT_CODES)]
    Open(OpenArgs),
    /// Create and query datasets: CSV, JSON and spreadsheet files as SQL tables
    #[command(help_template = HELP, override_usage = "apivo dataset <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true)]
    Dataset {
        #[command(subcommand)]
        command: DatasetCommand,
        /// Print as JSON, including errors
        #[arg(long, global = true, help_heading = "Output")]
        json: bool,
    },
    /// Run and manage mock servers in a workspace
    #[command(help_template = HELP, override_usage = "apivo mock <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true)]
    Mock {
        #[command(subcommand)]
        command: MockCommand,
    },
    /// Sign in to a sync server
    #[command(help_template = HELP, override_usage = "apivo login [SERVER] [OPTIONS]", after_help = LOGIN_NOTES)]
    Login(LoginArgs),
    /// Sign out of a sync server
    #[command(help_template = HELP, override_usage = "apivo logout [SERVER]")]
    Logout(LogoutArgs),
    /// Show which account and key the server sees
    #[command(help_template = HELP, override_usage = "apivo whoami [OPTIONS]", after_help = WHOAMI_NOTES)]
    Whoami(WhoamiArgs),
    /// View and add items in this machine's vault, shared with the app
    #[command(help_template = HELP, override_usage = "apivo secret <COMMAND>", after_help = VAULT_NOTES, subcommand_help_heading = "Commands", arg_required_else_help = true)]
    Secret {
        #[command(subcommand)]
        command: SecretCommand,
    },
    /// Let an AI agent work on a workspace over MCP (stdio)
    #[cfg(feature = "monitor")]
    #[command(help_template = HELP, override_usage = "apivo mcp [--workspace <FOLDER>]")]
    Mcp(crate::mcp::McpArgs),
    /// Run collections on a schedule and view the results
    #[cfg(feature = "monitor")]
    #[command(help_template = HELP, override_usage = "apivo monitor <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true)]
    Monitor(Box<crate::monitor::MonitorArgs>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

const COMPLETION_EXAMPLES: &str = "\
Examples:
  echo 'source <(apivo completion zsh)' >> ~/.zshrc
  echo 'source <(apivo completion bash)' >> ~/.bashrc
  apivo completion fish > ~/.config/fish/completions/apivo.fish";

const NEWMAN_EXAMPLES: &str = "\
Examples:
  apivo from-newman 'newman run col.json -e env.json -r cli,junit'";

#[derive(Subcommand, Debug)]
pub enum MockCommand {
    /// Run a mock on this machine until Ctrl-C
    #[command(help_template = HELP, override_usage = "apivo mock run <MOCK> [OPTIONS]")]
    Run(Box<MockRunArgs>),
    /// Generate a JavaScript mock from a collection, API description or data file
    #[command(help_template = HELP, override_usage = "apivo mock generate [SOURCE]... [OPTIONS]")]
    Generate(Box<GenerateArgs>),
    /// List the mocks of a workspace
    #[command(help_template = HELP, override_usage = "apivo mock list [OPTIONS]")]
    List(ListMocksArgs),
    /// Show one mock: address, sources, where it is running
    #[command(help_template = HELP, override_usage = "apivo mock get <MOCK> [OPTIONS]")]
    Get(GetMockArgs),
    /// Stop a mock running on this machine
    #[command(help_template = HELP, override_usage = "apivo mock stop <MOCK> [OPTIONS]")]
    Stop(StopMockArgs),
    /// Delete a mock
    #[command(help_template = HELP, override_usage = "apivo mock delete <MOCK> [OPTIONS]")]
    Delete(DeleteMockArgs),
    /// Show the calls a mock has received
    #[command(help_template = HELP, override_usage = "apivo mock log [MOCK] [OPTIONS]")]
    Log(MockLogArgs),
}

#[derive(Args, Debug)]
pub struct MockRunArgs {
    /// Name, ID or folder of the mock. A .js file or a Postman mock folder also works
    #[arg(value_name = "MOCK", help_heading = "Arguments")]
    pub mock: String,
    /// Port, or "auto" for any free port. Defaults to the port in the mock's file
    #[arg(short = 'p', long, value_name = "PORT", help_heading = "Server")]
    pub port: Option<String>,
    /// Scenario to start with
    #[arg(long, value_name = "NAME", help_heading = "Server")]
    pub scenario: Option<String>,
    /// Accept calls from other machines. Anyone on the network can call it
    #[arg(long, help_heading = "Server")]
    pub lan: bool,
    /// Do not record calls in the app's history
    #[arg(long, help_heading = "Server")]
    pub no_history: bool,
    /// Let the mock's pm.datasets read files outside the workspace
    #[arg(long, help_heading = "Server")]
    pub allow_outside_files: bool,

    #[command(flatten)]
    pub variables: VariableArgs,

    /// Output format: auto for people, ndjson for programs
    #[arg(
        long,
        value_name = "FORMAT",
        default_value = "auto",
        hide_default_value = true,
        hide_possible_values = true,
        help_heading = "Output"
    )]
    pub output: MockOutput,
    /// Print the headers and body of every call
    #[arg(long, help_heading = "Output")]
    pub verbose: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum MockOutput {
    Auto,
    Ndjson,
}

#[derive(Args, Debug)]
pub struct ScanArgs {
    /// Workspace folder, Postman collection or a file. Defaults to the current folder
    #[arg(
        value_name = "FOLDER|FILE",
        default_value = ".",
        hide_default_value = true,
        help_heading = "Arguments"
    )]
    pub target: PathBuf,
    /// Print the result as JSON
    #[arg(long, help_heading = "Options")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct OpenArgs {
    /// Workspace folder, or a link copied from the app. "apivo ." works too
    #[arg(value_name = "FOLDER|LINK", help_heading = "Arguments")]
    pub targets: Vec<OsString>,
}

#[derive(Subcommand, Debug)]
pub enum SecretCommand {
    /// Add an item to the vault. The value is prompted for in the terminal or read from stdin; only the item ID is printed
    #[command(help_template = HELP, override_usage = "apivo secret create <NAME> [OPTIONS]", after_help = VAULT_NOTES)]
    Create(CreateSecretArgs),
    /// List the items in the vault, without values
    #[command(help_template = HELP, override_usage = "apivo secret list [OPTIONS]", after_help = VAULT_NOTES)]
    List(ListSecretsArgs),
    /// Link an item to an external store connected in the app
    #[command(help_template = HELP, override_usage = "apivo secret link <NAME> --from <CONNECTION> --at <LOCATION>", after_help = VAULT_NOTES)]
    Link(LinkSecretArgs),
    /// Try fetching the values of items from external stores. Values are not printed
    #[command(help_template = HELP, override_usage = "apivo secret check [NAME]", after_help = VAULT_NOTES)]
    Check(CheckSecretsArgs),
}

#[derive(Args, Debug)]
pub struct LinkSecretArgs {
    /// Item name. Created when it does not exist
    #[arg(value_name = "NAME", help_heading = "Arguments")]
    pub name: String,
    /// Name of the store connection, as in the app
    #[arg(long, value_name = "CONNECTION", help_heading = "Item")]
    pub from: String,
    /// Location in the store, for example secret/app/prod#password or op://Vault/Item/password
    #[arg(long, value_name = "LOCATION", help_heading = "Item")]
    pub at: String,
    /// Only allow sending to this host. Repeatable
    #[arg(long, value_name = "HOST", help_heading = "Item")]
    pub domain: Vec<String>,
}

#[derive(Args, Debug)]
pub struct CheckSecretsArgs {
    /// Check only this item
    #[arg(value_name = "NAME", help_heading = "Arguments")]
    pub name: Option<String>,
}

#[derive(Args, Debug)]
pub struct CreateSecretArgs {
    /// Item name. Write {{vault:NAME}} in requests
    #[arg(value_name = "NAME", help_heading = "Arguments")]
    pub name: String,
    /// Only allow sending to this host, for example api.example.com or *.example.com. Repeatable
    #[arg(long, value_name = "HOST", help_heading = "Item")]
    pub domain: Vec<String>,
    /// A note, such as where it came from or when it expires
    #[arg(long, value_name = "TEXT", help_heading = "Item")]
    pub note: Option<String>,
}

#[derive(Args, Debug)]
pub struct ListSecretsArgs {
    /// Print as JSON
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// A v2.1 or v2.0 collection file, or a workspace collection by name, ID or folder.
    /// Several collections run one after another, and variables carry over to the next
    #[arg(required = true, value_name = "COLLECTION", help_heading = "Arguments")]
    pub collections: Vec<PathBuf>,

    #[command(flatten)]
    pub variables: VariableArgs,

    /// CSV or JSON file, one row per iteration
    #[arg(short = 'd', long, value_name = "FILE", help_heading = "What to run")]
    pub iteration_data: Option<PathBuf>,
    /// Take iteration data from a dataset: file path, ID or name in the workspace
    #[arg(
        long,
        value_name = "DATASET",
        requires = "iteration_data_view",
        conflicts_with = "iteration_data",
        help_heading = "What to run"
    )]
    pub iteration_data_dataset: Option<String>,
    /// View or source of that dataset, one row per iteration
    #[arg(
        long,
        value_name = "VIEW",
        requires = "iteration_data_dataset",
        help_heading = "What to run"
    )]
    pub iteration_data_view: Option<String>,
    /// Value for each ? in the view, in order. Repeatable
    #[arg(
        long,
        value_name = "VALUE",
        requires = "iteration_data_dataset",
        allow_hyphen_values = true,
        help_heading = "What to run"
    )]
    pub iteration_data_param: Vec<String>,
    /// When there are more iterations than rows: last (default) reuses the last row, loop starts over,
    /// stop runs no more
    #[arg(
        long,
        value_name = "MODE",
        hide_possible_values = true,
        help_heading = "What to run"
    )]
    pub when_rows_end: Option<RowsEnd>,
    /// Number of iterations
    #[arg(short = 'n', long, value_name = "N", value_parser = at_least_one, help_heading = "What to run")]
    pub iteration_count: Option<u32>,
    /// Run only this folder or request, in collection order. Repeatable
    #[arg(
        long,
        value_name = "NAME",
        help_heading = "What to run",
        conflicts_with = "item"
    )]
    pub folder: Vec<String>,
    /// Run only these items, in the order given. Takes a name, ID or "Folder/Request"
    #[arg(short = 'i', long, value_name = "NAME", help_heading = "What to run")]
    pub item: Vec<String>,
    /// Use a run configuration saved in a workspace collection. Extra flags take precedence
    #[arg(long, value_name = "NAME", help_heading = "What to run")]
    pub run: Option<String>,
    /// Point a base URL at a workspace mock: "<url> <mock> [scenario]". Repeatable
    #[arg(long, value_name = "URL AND MOCK", help_heading = "What to run")]
    pub use_mock: Vec<String>,
    /// Mocks of the saved run configuration.
    #[arg(skip)]
    pub mocks: Vec<apivo_store::RunMock>,
    /// Run only requests with this tag, or in a folder with it. Repeatable
    #[arg(long, value_name = "TAG", help_heading = "What to run")]
    pub tag: Vec<String>,
    /// Skip requests with this tag. Repeatable
    #[arg(long, value_name = "TAG", help_heading = "What to run")]
    pub skip_tag: Vec<String>,

    /// Pause between two requests, for example 200, 200ms or 2s
    #[arg(long, value_name = "DURATION", value_parser = duration, default_value = "0", hide_default_value = true, help_heading = "Pacing")]
    pub delay_request: Duration,
    /// Time limit for the whole run
    #[arg(long, value_name = "DURATION", value_parser = duration, help_heading = "Pacing")]
    pub timeout: Option<Duration>,
    /// Stop at the first failure. "folder" keeps going on failed tests and stops only on send or script errors
    #[arg(long, value_name = "MODE", num_args = 0..=1, default_missing_value = "failure", value_delimiter = ',', hide_possible_values = true, help_heading = "Pacing")]
    pub bail: Vec<Bail>,
    /// Iterations to run at once. Each has its own copy of variables and cookies
    #[arg(long, value_name = "N", value_parser = at_least_one, help_heading = "Pacing")]
    pub threads: Option<u32>,
    /// Concurrent iterations share cookies
    #[arg(long, help_heading = "Pacing")]
    pub share_cookies: bool,
    /// With --retry, status 400 and above also counts as a failure
    #[arg(long, help_heading = "Pacing")]
    pub retry_on_error_status: bool,

    #[command(flatten)]
    pub network: NetworkArgs,

    /// Write the environment after the run
    #[arg(long, value_name = "FILE", help_heading = "Write to files")]
    pub export_environment: Option<PathBuf>,
    /// Write the globals after the run
    #[arg(long, value_name = "FILE", help_heading = "Write to files")]
    pub export_globals: Option<PathBuf>,
    /// Write the collection with its new variables after the run
    #[arg(long, value_name = "FILE", help_heading = "Write to files")]
    pub export_collection: Option<PathBuf>,

    /// Reports to produce, comma separated: cli, json, junit, html, har, ndjson
    #[arg(
        short = 'r',
        long,
        value_name = "FORMAT",
        value_delimiter = ',',
        default_value = "cli",
        hide_default_value = true,
        hide_possible_values = true,
        help_heading = "Reports"
    )]
    pub reporters: Vec<ReporterKind>,
    /// Write a report to a file, for example html=results.html
    #[arg(long, value_name = "FORMAT=FILE", value_parser = report_target, help_heading = "Reports")]
    pub report: Vec<(ReporterKind, PathBuf)>,
    #[command(flatten)]
    pub newman_reports: NewmanReportArgs,
    /// What was ignored of Newman's options.
    #[arg(skip)]
    pub notes: Vec<String>,
    /// Print nothing to the screen
    #[arg(long, help_heading = "Reports")]
    pub silent: bool,
    /// Print headers and bodies
    #[arg(long, help_heading = "Reports", conflicts_with = "silent")]
    pub verbose: bool,
    /// Always exit with code 0, even when tests fail
    #[arg(short = 'x', long, help_heading = "Reports")]
    pub suppress_exit_code: bool,

    #[command(flatten)]
    pub display: DisplayArgs,
}

/// Newman's flag names, so old commands work as they are.
#[derive(Args, Debug)]
pub struct NewmanReportArgs {
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_json_export: Option<PathBuf>,
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_junit_export: Option<PathBuf>,
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_html_export: Option<PathBuf>,
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_har_export: Option<PathBuf>,
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_ndjson_export: Option<PathBuf>,
    #[arg(long, alias = "reporter-silent", hide = true)]
    pub reporter_cli_silent: bool,
    #[arg(long, alias = "reporter-show-timestamps", hide = true)]
    pub reporter_cli_show_timestamps: bool,
    #[arg(long, alias = "reporter-no-summary", hide = true)]
    pub reporter_cli_no_summary: bool,
    #[arg(long, alias = "reporter-no-failures", hide = true)]
    pub reporter_cli_no_failures: bool,
    #[arg(long, alias = "reporter-no-assertions", hide = true)]
    pub reporter_cli_no_assertions: bool,
    #[arg(long, alias = "reporter-no-success-assertions", hide = true)]
    pub reporter_cli_no_success_assertions: bool,
    #[arg(long, alias = "reporter-no-console", hide = true)]
    pub reporter_cli_no_console: bool,
    #[arg(long, alias = "reporter-no-banner", hide = true)]
    pub reporter_cli_no_banner: bool,
}

#[derive(Args, Debug)]
pub struct SendArgs {
    /// A URL, or a saved request: file path, name path such as "Shop/Orders/Get", or ID.
    /// ":3000/users" means http://localhost:3000/users. Put the method first if needed: "POST URL"
    #[arg(required = true, num_args = 1..=2, value_name = "URL|REQUEST", help_heading = "Arguments")]
    pub target: Vec<String>,

    /// Workspace of the saved request: folder or name. Defaults to the workspace holding the current folder
    #[arg(
        short,
        long,
        value_name = "FOLDER|NAME",
        help_heading = "Saved request"
    )]
    pub workspace: Option<String>,
    /// Confirm sending to an environment marked as production
    #[arg(short = 'y', long, help_heading = "Saved request")]
    pub yes: bool,

    /// Method. Defaults to GET, or POST when there is a body
    #[arg(short = 'X', long, value_name = "METHOD", help_heading = "Request")]
    pub method: Option<String>,
    /// Header as "Name: value". Repeatable
    #[arg(short = 'H', long, value_name = "HEADER", help_heading = "Request")]
    pub header: Vec<String>,
    /// Body. "@file" reads a file, "-" reads stdin, "@@" is a literal @. JSON and form types are
    /// detected; for anything else add -H "Content-Type: ..."
    #[arg(
        short = 'd',
        long,
        visible_alias = "data",
        value_name = "BODY",
        help_heading = "Request",
        group = "payload"
    )]
    pub body: Option<String>,
    /// One form field: "name=value" or "name=@file". Repeatable
    #[arg(
        short = 'F',
        long,
        value_name = "FIELD",
        help_heading = "Request",
        conflicts_with = "payload"
    )]
    pub form: Vec<String>,
    /// Send the --form fields as x-www-form-urlencoded
    #[arg(long, help_heading = "Request", requires = "form")]
    pub urlencoded: bool,

    /// Basic authorization: "user:password"
    #[arg(short = 'u', long, value_name = "USER:PASSWORD", help_heading = "Authorization", conflicts_with_all = ["bearer", "auth"])]
    pub user: Option<String>,
    /// Token for the Authorization: Bearer header
    #[arg(
        long,
        value_name = "TOKEN",
        help_heading = "Authorization",
        conflicts_with = "auth"
    )]
    pub bearer: Option<String>,
    /// Other authorization types: oauth2, digest, awsv4, oauth1, jwt, hawk, ntlm, apikey, edgegrid, asap.
    /// oauth2 fetches a token itself when grant_type is client_credentials or password
    #[arg(long, value_name = "TYPE", help_heading = "Authorization")]
    pub auth: Option<String>,
    /// Parameter for --auth, for example accessKey=AK. Repeatable
    #[arg(long, value_name = "NAME=VALUE", value_parser = pair, help_heading = "Authorization", requires = "auth")]
    pub auth_param: Vec<(String, String)>,

    #[command(flatten)]
    pub variables: VariableArgs,

    /// JavaScript file to run before sending
    #[arg(long, value_name = "FILE", help_heading = "Script")]
    pub script_before: Option<PathBuf>,
    /// JavaScript file to run after the response arrives, usually for tests
    #[arg(long, value_name = "FILE", help_heading = "Script")]
    pub script_after: Option<PathBuf>,

    #[command(flatten)]
    pub network: NetworkArgs,

    /// Print the body only, without the status line and headers
    #[arg(short = 'b', long, help_heading = "Output")]
    pub body_only: bool,
    /// Print the request as sent and the time of each phase
    #[arg(
        short = 'v',
        long,
        help_heading = "Output",
        conflicts_with = "body_only"
    )]
    pub verbose: bool,
    /// Print the whole result as one line of JSON
    #[arg(long, help_heading = "Output", conflicts_with_all = ["body_only", "verbose"])]
    pub json: bool,
    /// Write the body to a file
    #[arg(short = 'o', long, value_name = "FILE", help_heading = "Output")]
    pub output: Option<PathBuf>,
    /// Write every exchange to a HAR file
    #[arg(long, value_name = "FILE", help_heading = "Output")]
    pub har: Option<PathBuf>,

    #[command(flatten)]
    pub display: DisplayArgs,
}

#[derive(Args, Debug, Clone, Default)]
#[command(next_help_heading = "Variables")]
pub struct VariableArgs {
    /// Environment file, or the name of a workspace environment. Repeatable; later ones override earlier ones
    #[arg(short = 'e', long, value_name = "FILE")]
    pub environment: Vec<PathBuf>,
    /// Globals file
    #[arg(short = 'g', long, value_name = "FILE")]
    pub globals: Option<PathBuf>,
    /// Answer a prompt such as {{?OTP code}}. Repeatable
    #[arg(long, value_name = "NAME=VALUE", value_parser = pair)]
    pub answer: Vec<(String, String)>,
    /// Set an environment variable. Repeatable
    #[arg(long, value_name = "NAME=VALUE", value_parser = pair)]
    pub env_var: Vec<(String, String)>,
    /// Set a global variable. Repeatable
    #[arg(long, value_name = "NAME=VALUE", value_parser = pair)]
    pub global_var: Vec<(String, String)>,
    /// .env file, used in requests as {{env:NAME}}
    #[arg(long, value_name = "FILE")]
    pub env_file: Vec<PathBuf>,
    /// Let {{env:NAME}} read this machine's environment variables too. Only for collections you trust
    #[arg(long)]
    pub system_env: bool,
    /// Let scripts read and write this machine's vault through pm.vault. Only for collections you trust
    #[arg(long)]
    pub allow_vault_scripts: bool,
    /// Dataset file for pm.datasets, repeatable. Without one, scripts see the
    /// datasets of the workspace
    #[arg(long, value_name = "PATH")]
    pub dataset: Vec<PathBuf>,
    /// Do not send a request that still has undeclared variables
    #[arg(long)]
    pub require_variables: bool,
}

#[derive(Args, Debug, Default)]
#[command(next_help_heading = "Network")]
pub struct NetworkArgs {
    /// Maximum time to wait for the server without receiving data
    #[arg(long, value_name = "DURATION", value_parser = duration)]
    pub timeout_request: Option<Duration>,
    /// Time limit for each script
    #[arg(long, value_name = "DURATION", value_parser = duration)]
    pub timeout_script: Option<Duration>,
    /// Script memory in MB, for example 512 or 1GB. Defaults to 256
    #[arg(long, value_name = "MB", value_parser = memory)]
    pub script_memory: Option<usize>,
    /// Fail on a response larger than this, for example 50MB
    #[arg(long, value_name = "SIZE", value_parser = size)]
    pub max_response_size: Option<u64>,
    /// Limit on the response headers, for example 64KB
    #[arg(long, value_name = "SIZE", value_parser = size)]
    pub max_header_size: Option<u64>,
    /// Number of times to retry a failed request
    #[arg(
        long,
        value_name = "N",
        value_parser = count,
        default_value_t = 0,
        hide_default_value = true
    )]
    pub retry: u32,
    /// Pause between retries
    #[arg(long, value_name = "DURATION", value_parser = duration, default_value = "1s", hide_default_value = true)]
    pub retry_delay: Duration,
    /// Build and sign the request and print it without sending
    #[arg(long)]
    pub dry_run: bool,
    /// Do not follow redirects
    #[arg(long)]
    pub ignore_redirects: bool,
    /// Maximum number of redirects
    #[arg(long, value_name = "N", value_parser = count)]
    pub max_redirects: Option<u32>,
    /// HTTP version: 1, 2 or auto
    #[arg(long, value_name = "VERSION", value_parser = ["1", "2", "auto"], hide_possible_values = true)]
    pub http: Option<String>,
    /// Do not verify the server certificate
    #[arg(short = 'k', long)]
    pub insecure: bool,
    /// Do not store or send cookies
    #[arg(long)]
    pub no_cookies: bool,
    /// URL encoding rules: new (standard) or old (legacy, encodes more characters)
    #[arg(long, value_name = "RULES", value_parser = ["new", "old"], hide_possible_values = true)]
    pub url_rules: Option<String>,
    /// Read cookies from a file before running
    #[arg(long, value_name = "FILE")]
    pub cookie_jar: Option<PathBuf>,
    /// Write cookies to a file after running
    #[arg(long, value_name = "FILE")]
    pub export_cookie_jar: Option<PathBuf>,
    /// Proxy, for example http://127.0.0.1:8080 or socks5://127.0.0.1:1080
    #[arg(long, value_name = "URL", conflicts_with = "no_proxy")]
    pub proxy: Option<String>,
    /// Connect directly, ignoring HTTP_PROXY and other proxy variables
    #[arg(long)]
    pub no_proxy: bool,
    /// Use the proxy set in macOS System Settings
    #[arg(long, conflicts_with = "no_proxy")]
    pub system_proxy: bool,
    /// Resolve a host name to an IP: "host:port:ip"
    #[arg(long, value_name = "HOST:PORT:IP")]
    pub resolve: Vec<String>,
    /// Client certificate, PEM or PFX
    #[arg(long, value_name = "FILE")]
    pub ssl_client_cert: Option<PathBuf>,
    /// Key of the client certificate
    #[arg(long, value_name = "FILE", requires = "ssl_client_cert")]
    pub ssl_client_key: Option<PathBuf>,
    /// Passphrase of the client certificate
    #[arg(long, value_name = "PASSPHRASE", requires = "ssl_client_cert")]
    pub ssl_client_passphrase: Option<String>,
    /// JSON file listing client certificates by URL, in Newman's format
    #[arg(long, value_name = "FILE")]
    pub ssl_client_cert_list: Option<PathBuf>,
    /// PEM file with extra CA certificates to trust
    #[arg(long, value_name = "FILE")]
    pub ssl_extra_ca_certs: Vec<PathBuf>,
    /// Write TLS session keys to a file so Wireshark can decrypt the traffic
    #[arg(long, value_name = "FILE")]
    pub tls_key_log: Option<PathBuf>,
    /// Take AWS keys from this profile in ~/.aws
    #[arg(long, value_name = "NAME", num_args = 0..=1, default_missing_value = "default")]
    pub aws_profile: Option<String>,
    /// Folder holding the files requests send. Defaults to the current folder
    #[arg(long, value_name = "FOLDER")]
    pub working_dir: Option<PathBuf>,
    /// Let requests read files outside that folder
    #[arg(long, conflicts_with = "no_insecure_file_read")]
    pub allow_outside_files: bool,
    #[arg(long, hide = true)]
    pub no_insecure_file_read: bool,
    /// Send a random ID in this header, for example X-Request-Id
    #[arg(long, value_name = "HEADER NAME")]
    pub request_id_header: Option<String>,
}

#[derive(Args, Debug)]
#[command(next_help_heading = "Display")]
pub struct DisplayArgs {
    /// Color: on, off or auto
    #[arg(
        long,
        value_name = "MODE",
        default_value = "auto",
        hide_default_value = true,
        hide_possible_values = true
    )]
    pub color: Color,
    /// Do not use special symbols
    #[arg(long)]
    pub disable_unicode: bool,
    /// Show secret values instead of ****
    #[arg(long)]
    pub show_secrets: bool,
}

impl RunArgs {
    /// Every file that gets read, so no report overwrites one.
    pub fn inputs(&self) -> Vec<&Path> {
        let own = self.collections.iter().chain(&self.iteration_data);
        let own = own.map(PathBuf::as_path);
        let dataset = self.iteration_data_dataset.iter().map(Path::new);
        own.chain(dataset)
            .chain(self.variables.inputs())
            .chain(self.network.inputs())
            .collect()
    }
}

impl SendArgs {
    pub fn inputs(&self) -> Vec<&Path> {
        let scripts = self.script_before.iter().chain(&self.script_after);
        let own = scripts.map(PathBuf::as_path);
        own.chain(self.variables.inputs())
            .chain(self.network.inputs())
            .collect()
    }
}

impl VariableArgs {
    pub fn inputs(&self) -> impl Iterator<Item = &Path> {
        let files = self.environment.iter().chain(&self.globals);
        let files = files.chain(&self.env_file).chain(&self.dataset);
        files.map(PathBuf::as_path)
    }
}

impl NetworkArgs {
    pub fn inputs(&self) -> impl Iterator<Item = &Path> {
        let files = [
            &self.cookie_jar,
            &self.ssl_client_cert,
            &self.ssl_client_key,
            &self.ssl_client_cert_list,
        ];
        let files = files.into_iter().flatten().chain(&self.ssl_extra_ca_certs);
        files.map(PathBuf::as_path)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Color {
    On,
    Off,
    Auto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Bail {
    Failure,
    Folder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum RowsEnd {
    Last,
    Loop,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ReporterKind {
    Cli,
    Json,
    Junit,
    Html,
    Har,
    Ndjson,
}

impl ReporterKind {
    pub fn name(&self) -> String {
        let value = self.to_possible_value();
        value.map_or_else(String::new, |value| value.get_name().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn definition_is_consistent() {
        Cli::command().debug_assert();
    }

    /// An argument named like a global flag replaces it for that command, and reading the flag then
    /// panics. `debug_assert` does not notice.
    #[test]
    fn no_argument_takes_the_name_of_a_global_flag() {
        fn walk(command: &clap::Command, above: &[String], path: &str) {
            let mut globals = above.to_vec();
            for arg in command.get_arguments() {
                let name = arg.get_id().to_string();
                if arg.is_global_set() {
                    globals.push(name);
                } else {
                    assert!(!globals.contains(&name), "{path} --{name}");
                }
            }
            for sub in command.get_subcommands() {
                walk(sub, &globals, &format!("{path} {}", sub.get_name()));
            }
        }
        walk(&Cli::command(), &[], "apivo");
    }

    #[test]
    fn zero_iterations_would_silently_run_nothing() {
        assert_eq!(run(&["c.json", "-n", "1"]).iteration_count, Some(1));
        assert!(Cli::try_parse_from(["apivo", "run", "c", "-n", "0"]).is_err());
    }

    fn run(args: &[&str]) -> RunArgs {
        let all = ["apivo", "run"].iter().chain(args);
        match Cli::try_parse_from(all).unwrap().command {
            Command::Run(args) => *args,
            _ => unreachable!(),
        }
    }

    #[test]
    fn accepts_newman_flags() {
        let args = run(&[
            "c.json",
            "-e",
            "e.json",
            "-g",
            "g.json",
            "-d",
            "d.csv",
            "-n",
            "2",
            "--folder",
            "A",
            "--folder",
            "B",
            "--env-var",
            "a=1",
            "--global-var",
            "b=2",
            "--delay-request",
            "100",
            "--timeout",
            "1000",
            "--timeout-request",
            "2000",
            "--timeout-script",
            "3000",
            "--bail",
            "folder",
            "-x",
            "-k",
            "--ignore-redirects",
            "--cookie-jar",
            "j",
            "--export-cookie-jar",
            "k",
            "--ssl-client-cert",
            "c",
            "--ssl-client-key",
            "k",
            "--ssl-client-passphrase",
            "p",
            "--ssl-client-cert-list",
            "l",
            "--ssl-extra-ca-certs",
            "ca",
            "--working-dir",
            ".",
            "--no-insecure-file-read",
            "--export-environment",
            "oe",
            "--export-globals",
            "og",
            "--export-collection",
            "oc",
            "-r",
            "cli,json,junit",
            "--reporter-json-export",
            "r.json",
            "--reporter-junit-export",
            "r.xml",
            "--color",
            "off",
            "--disable-unicode",
            "--verbose",
        ]);
        assert_eq!(args.folder, ["A", "B"]);
        assert_eq!(
            args.reporters,
            [ReporterKind::Cli, ReporterKind::Json, ReporterKind::Junit]
        );
        assert_eq!(args.delay_request, Duration::from_millis(100));
    }

    #[test]
    fn the_last_value_of_a_repeated_flag_wins() {
        let args = run(&[
            "c.json", "-n", "2", "-k", "-n", "3", "-k", "--folder", "A", "--folder", "B",
        ]);
        assert_eq!((args.iteration_count, args.folder.len()), (Some(3), 2));
        // The body is data; dropping it silently would lose it.
        assert!(Cli::try_parse_from(["apivo", "send", "u", "-d", "a", "-d", "b"]).is_err());
    }

    #[test]
    fn bail_takes_an_optional_value() {
        assert_eq!(run(&["c.json", "--bail"]).bail, [Bail::Failure]);
        assert_eq!(run(&["c.json"]).bail, []);
        let both = run(&["c.json", "--bail", "folder,failure"]).bail;
        assert_eq!(both, [Bail::Folder, Bail::Failure]);
    }

    #[test]
    fn report_names_its_file() {
        let args = run(&["c.json", "--report", "html=a=b.html"]);
        assert_eq!(
            args.report,
            [(ReporterKind::Html, PathBuf::from("a=b.html"))]
        );
        assert!(Cli::try_parse_from(["apivo", "run", "c", "--report", "pdf=x"]).is_err());
    }
}
