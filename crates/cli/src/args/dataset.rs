//! Arguments of `s1post dataset`.

use std::path::PathBuf;

use clap::{Args, Subcommand};

use super::{HELP, values::pair};

#[derive(Subcommand, Debug)]
pub enum DatasetCommand {
    /// Create an empty dataset, in the current workspace or at FILE
    #[command(help_template = HELP, override_usage = "s1post dataset create [FILE] --name NAME [OPTIONS]")]
    Create(CreateDatasetArgs),
    /// List the datasets of a workspace
    #[command(help_template = HELP, override_usage = "s1post dataset list [FOLDER] [OPTIONS]")]
    List(ListDatasetsArgs),
    /// Show sources, columns, row counts and views
    #[command(help_template = HELP, override_usage = "s1post dataset get <DATASET> [OPTIONS]")]
    Get(GetDatasetArgs),
    /// Delete a dataset file. The data files are kept
    #[command(help_template = HELP, override_usage = "s1post dataset delete <DATASET> [-y]")]
    Delete(DeleteDatasetArgs),
    /// Add, show, edit and remove data sources
    #[command(help_template = HELP, override_usage = "s1post dataset source <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true)]
    Source {
        #[command(subcommand)]
        command: SourceCommand,
    },
    /// Show, save, edit, delete and run views
    #[command(help_template = HELP, override_usage = "s1post dataset view <COMMAND>", subcommand_help_heading = "Commands", arg_required_else_help = true)]
    View {
        #[command(subcommand)]
        command: ViewCommand,
    },
    /// Run a read-only SQL query
    #[command(help_template = HELP, override_usage = "s1post dataset query <DATASET> -q SQL [OPTIONS]")]
    Query(QueryDatasetArgs),
}

#[derive(Args, Debug)]
pub struct CreateDatasetArgs {
    /// Write to this .yaml file instead of the workspace's `datasets/`
    #[arg(value_name = "FILE", help_heading = "Arguments")]
    pub file: Option<PathBuf>,
    /// Dataset name
    #[arg(long, value_name = "NAME", help_heading = "Dataset")]
    pub name: String,
    /// Description
    #[arg(long, value_name = "TEXT", help_heading = "Dataset")]
    pub description: Option<String>,
    /// Overwrite an existing dataset file, or allow a duplicate name
    #[arg(long, help_heading = "Dataset")]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct ListDatasetsArgs {
    /// Workspace folder, defaults to the current folder
    #[arg(value_name = "FOLDER", help_heading = "Arguments")]
    pub folder: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct GetDatasetArgs {
    /// A .yaml file, or an ID or name in the current workspace
    #[arg(value_name = "DATASET", help_heading = "Arguments")]
    pub dataset: String,
    /// Do not read data files, only report what is already loaded
    #[arg(long, help_heading = "Dataset")]
    pub no_load: bool,
}

#[derive(Args, Debug)]
pub struct DeleteDatasetArgs {
    /// A .yaml file, or an ID or name in the current workspace
    #[arg(value_name = "DATASET", help_heading = "Arguments")]
    pub dataset: String,
    /// Delete without asking
    #[arg(short = 'y', long, help_heading = "Dataset")]
    pub yes: bool,
}

#[derive(Subcommand, Debug)]
pub enum SourceCommand {
    /// Add a CSV, JSON or spreadsheet file
    #[command(help_template = HELP, override_usage = "s1post dataset source add <DATASET> --file FILE [OPTIONS]")]
    Add(AddSourceArgs),
    /// List the sources
    #[command(help_template = HELP, override_usage = "s1post dataset source list <DATASET>")]
    List(OneDatasetArgs),
    /// Change the name, file or read settings of a source
    #[command(help_template = HELP, override_usage = "s1post dataset source update <DATASET> <SOURCE> [OPTIONS]")]
    Update(UpdateSourceArgs),
    /// Remove a source. The data file is kept
    #[command(help_template = HELP, override_usage = "s1post dataset source remove <DATASET> <SOURCE>")]
    Remove(SourceArgs),
}

#[derive(Args, Debug)]
pub struct OneDatasetArgs {
    /// A .yaml file, or an ID or name in the current workspace
    #[arg(value_name = "DATASET", help_heading = "Arguments")]
    pub dataset: String,
}

#[derive(Args, Debug)]
pub struct SourceArgs {
    /// A .yaml file, or an ID or name in the current workspace
    #[arg(value_name = "DATASET", help_heading = "Arguments")]
    pub dataset: String,
    /// Name or ID of the source
    #[arg(value_name = "SOURCE", help_heading = "Arguments")]
    pub source: String,
}

#[derive(Args, Debug)]
pub struct ReadArgs {
    /// CSV column delimiter, for example ";" or "tab"
    #[arg(long, value_name = "CHAR", help_heading = "Reading")]
    pub delimiter: Option<String>,
    /// CSV encoding, for example windows-1258
    #[arg(long, value_name = "NAME", help_heading = "Reading")]
    pub encoding: Option<String>,
    /// The first CSV row is already data
    #[arg(long, help_heading = "Reading")]
    pub no_header: bool,
    /// JSONPath to the array of rows, for example $.data.items
    #[arg(long, value_name = "PATH", help_heading = "Reading")]
    pub rows_path: Option<String>,
    /// Spreadsheet sheet name, defaults to the first sheet
    #[arg(long, value_name = "NAME", help_heading = "Reading")]
    pub sheet: Option<String>,
}

#[derive(Args, Debug)]
pub struct AddSourceArgs {
    /// A .yaml file, or an ID or name in the current workspace
    #[arg(value_name = "DATASET", help_heading = "Arguments")]
    pub dataset: String,
    /// Data file. A file outside the workspace is copied into `datasets/files`
    #[arg(long, value_name = "FILE", help_heading = "Source")]
    pub file: PathBuf,
    /// Table name in SQL, defaults to the file name
    #[arg(long, value_name = "NAME", help_heading = "Source")]
    pub name: Option<String>,
    /// Do not copy, only record the path to the existing file
    #[arg(long, help_heading = "Source")]
    pub ref_only: bool,
    #[command(flatten)]
    pub read: ReadArgs,
}

#[derive(Args, Debug)]
pub struct UpdateSourceArgs {
    #[command(flatten)]
    pub which: SourceArgs,
    /// Rename the table; views that use it are updated
    #[arg(long, value_name = "NAME", help_heading = "Source")]
    pub name: Option<String>,
    /// Switch to another file
    #[arg(long, value_name = "FILE", help_heading = "Source")]
    pub file: Option<PathBuf>,
    /// With --file: do not copy, only record the path
    #[arg(long, requires = "file", help_heading = "Source")]
    pub ref_only: bool,
    /// The first CSV row holds column names
    #[arg(long, conflicts_with = "no_header", help_heading = "Reading")]
    pub header: bool,
    #[command(flatten)]
    pub read: ReadArgs,
}

#[derive(Subcommand, Debug)]
pub enum ViewCommand {
    /// List the views
    #[command(help_template = HELP, override_usage = "s1post dataset view list <DATASET>")]
    List(OneDatasetArgs),
    /// Save a SQL query as a view
    #[command(help_template = HELP, override_usage = "s1post dataset view create <DATASET> --name NAME --query SQL")]
    Create(CreateViewArgs),
    /// Change the name or SQL of a view
    #[command(help_template = HELP, override_usage = "s1post dataset view update <DATASET> <VIEW> [OPTIONS]")]
    Update(UpdateViewArgs),
    /// Delete a view and print its query
    #[command(help_template = HELP, override_usage = "s1post dataset view delete <DATASET> <VIEW>")]
    Delete(ViewArgs),
    /// Run a view
    #[command(help_template = HELP, override_usage = "s1post dataset view run <DATASET> <VIEW> [-p VALUE]...")]
    Run(RunViewArgs),
}

#[derive(Args, Debug)]
pub struct ViewArgs {
    /// A .yaml file, or an ID or name in the current workspace
    #[arg(value_name = "DATASET", help_heading = "Arguments")]
    pub dataset: String,
    /// Name or ID of the view
    #[arg(value_name = "VIEW", help_heading = "Arguments")]
    pub view: String,
}

#[derive(Args, Debug)]
pub struct CreateViewArgs {
    /// A .yaml file, or an ID or name in the current workspace
    #[arg(value_name = "DATASET", help_heading = "Arguments")]
    pub dataset: String,
    /// View name, instead of --name
    #[arg(
        value_name = "VIEW",
        required_unless_present = "name",
        help_heading = "Arguments"
    )]
    pub view: Option<String>,
    /// View name
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with = "view",
        help_heading = "View"
    )]
    pub name: Option<String>,
    /// SQL query
    #[arg(
        short = 'q',
        long,
        value_name = "SQL",
        allow_hyphen_values = true,
        help_heading = "View"
    )]
    pub query: String,
    /// Save without trying the query against the data
    #[arg(long, help_heading = "View")]
    pub no_validate: bool,
}

#[derive(Args, Debug)]
pub struct UpdateViewArgs {
    #[command(flatten)]
    pub which: ViewArgs,
    /// New name
    #[arg(long, value_name = "NAME", help_heading = "View")]
    pub name: Option<String>,
    /// New SQL query
    #[arg(
        short = 'q',
        long,
        value_name = "SQL",
        allow_hyphen_values = true,
        help_heading = "View"
    )]
    pub query: Option<String>,
    /// Save without trying the query against the data
    #[arg(long, help_heading = "View")]
    pub no_validate: bool,
}

/// Values for a SQL query.
#[derive(Args, Debug)]
pub struct ParamArgs {
    /// Value for each ? in the query, in order. Repeatable
    #[arg(
        short = 'p',
        long = "param",
        value_name = "VALUE",
        allow_hyphen_values = true,
        help_heading = "Values"
    )]
    pub params: Vec<String>,
    /// Environment file for {{variables}}. Repeatable; later files override earlier ones
    #[arg(short = 'e', long, value_name = "FILE", help_heading = "Values")]
    pub environment: Vec<PathBuf>,
    /// Set a variable for {{variables}}. Repeatable
    #[arg(long, value_name = "NAME=VALUE", value_parser = pair, help_heading = "Values")]
    pub env_var: Vec<(String, String)>,
}

#[derive(Args, Debug)]
pub struct RunViewArgs {
    #[command(flatten)]
    pub which: ViewArgs,
    #[command(flatten)]
    pub values: ParamArgs,
}

#[derive(Args, Debug)]
pub struct QueryDatasetArgs {
    /// A .yaml file, or an ID or name in the current workspace
    #[arg(value_name = "DATASET", help_heading = "Arguments")]
    pub dataset: String,
    /// SQL query; table names are source names
    #[arg(
        short = 'q',
        long,
        value_name = "SQL",
        allow_hyphen_values = true,
        help_heading = "Query"
    )]
    pub query: String,
    #[command(flatten)]
    pub values: ParamArgs,
}
