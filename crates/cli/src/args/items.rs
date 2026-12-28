//! Flags of `collection`, `folder`, `request` and `example`.

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use super::HELP;

const MIGRATE_EXAMPLES: &str = "\
Examples:
  s1post collection migrate shop.postman_collection.json -o api/
  s1post collection migrate old-v1.json -o . --skip-secrets";

pub(super) const COLLECTION_EXAMPLES: &str = "\
Examples:
  s1post collection list
    s1post collection create 'Shop' --description 'Sales API'
    s1post collection get 'Shop' --json
    s1post collection update 'Shop' --auth bearer --bearer '{{token}}'
    s1post collection delete 'Shop' --yes";

const REQUEST_CREATE_EXAMPLES: &str = "\
Examples:
    s1post request create 'Shop/Orders' 'Create order' --url '{{base}}/orders' --body '{\"qty\": 1}'";

const REQUEST_UPDATE_EXAMPLES: &str = "\
Examples:
    s1post request update 'Shop/Orders/Get' --method POST --header 'Accept: application/json'
    s1post request update 'Shop/Orders/Get' --body @order.json --script-after @check.js
    s1post request update Get --auth bearer --bearer '{{token}}' --description @description.md";

pub(super) const FOLDER_EXAMPLES: &str = "\
Examples:
    s1post folder create 'Shop' 'Orders'
    s1post folder update 'Shop/Orders' --name Purchases
    s1post folder delete 'Shop/Orders' --yes";

pub(super) const REQUEST_EXAMPLES: &str = "\
Items are given as a file path, a name path such as 'Shop/Orders/Get', or an ID.

Examples:
    s1post request list 'Shop'
    s1post request create 'Shop/Orders' Get --url '{{base}}/orders/:id' --path-param id=1
    s1post request update 'Shop/Orders/Get' --method POST --header 'Accept: application/json' --body @order.json
    cat script.js | s1post request update Get --script-after -";

pub(super) const EXAMPLE_EXAMPLES: &str = "\
Examples:
    s1post example list 'Shop/Orders/Get'
    s1post example create 'Shop/Orders/Get' 'Not found' --status 404 --body '{\"error\":\"not found\"}'
    s1post example delete 'Shop/Orders/Get/Not found' --yes";

#[derive(Subcommand, Debug)]
pub enum CollectionCommand {
    /// Convert a collection file (Postman v1, v2.0, v2.1 or another format) into a folder of YAML files
    #[command(help_template = HELP, override_usage = "s1post collection migrate <FILE> -o <FOLDER>", after_help = MIGRATE_EXAMPLES)]
    Migrate {
        /// File, folder, web address, or - for stdin
        #[arg(value_name = "FILE", help_heading = "Arguments")]
        source: String,
        /// Workspace folder to hold it: created when empty or missing, imported into when it is a workspace
        #[arg(short = 'o', long, value_name = "FOLDER", help_heading = "Write")]
        output: PathBuf,
        /// Convert even without a secret store on this machine, leaving secret values out
        #[arg(long, help_heading = "Write")]
        skip_secrets: bool,
    },
    /// List collections
    #[command(help_template = HELP, override_usage = "s1post collection list [OPTIONS]")]
    List {
        /// Only collections whose name contains this text
        #[arg(short, long, value_name = "TEXT", help_heading = "Filter")]
        filter: Option<String>,
    },
    /// Show a collection and everything in it
    #[command(help_template = HELP, override_usage = "s1post collection get <COLLECTION>")]
    Get {
        /// Name, ID or folder of the collection
        #[arg(value_name = "COLLECTION", help_heading = "Arguments")]
        item: String,
    },
    /// Create a collection
    #[command(help_template = HELP, override_usage = "s1post collection create <NAME> [OPTIONS]", visible_aliases = ["new", "add"])]
    Create {
        /// Name of the new item
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        name: String,
        /// If a collection of this name exists, move it to the trash and create a new one
        #[arg(long, help_heading = "Content")]
        force: bool,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Score how ready a collection is for AI agents, with what to fix
    #[command(help_template = HELP, override_usage = "s1post collection score <COLLECTION> [OPTIONS]")]
    Score {
        /// Name, ID or folder of the collection
        #[arg(value_name = "COLLECTION", help_heading = "Arguments")]
        item: String,
        /// Exit with code 1 when the score is below this
        #[arg(long, value_name = "SCORE", value_parser = clap::value_parser!(u8).range(0..=100), help_heading = "Score")]
        min_score: Option<u8>,
        /// Also write an HTML report to this file
        #[arg(long, value_name = "FILE", help_heading = "Score")]
        export: Option<PathBuf>,
    },
    /// Edit the name, description, authorization or scripts of a collection
    #[command(help_template = HELP, override_usage = "s1post collection update <COLLECTION> [OPTIONS]", args_override_self = true)]
    Update {
        /// Name, ID or folder of the collection
        #[arg(value_name = "COLLECTION", help_heading = "Arguments")]
        item: String,
        /// New name
        #[arg(
            long,
            visible_alias = "rename",
            value_name = "NAME",
            help_heading = "Content"
        )]
        name: Option<String>,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Delete a collection. The files go to the app's trash
    #[command(help_template = HELP, override_usage = "s1post collection delete <COLLECTION> [--yes]", visible_alias = "rm")]
    Delete {
        /// Name, ID or folder of the collection
        #[arg(value_name = "COLLECTION", help_heading = "Arguments")]
        item: String,
    },
}

impl CollectionCommand {
    /// May write to the workspace.
    pub fn edits(&self) -> bool {
        !matches!(
            self,
            Self::List { .. } | Self::Get { .. } | Self::Score { .. }
        )
    }
}

#[derive(Subcommand, Debug)]
pub enum FolderCommand {
    /// List folders, in the whole workspace or in one collection or folder
    #[command(help_template = HELP, override_usage = "s1post folder list [PLACE]")]
    List {
        /// Collection hay folder
        #[arg(value_name = "PLACE", help_heading = "Arguments")]
        place: Option<String>,
    },
    /// Show a folder and everything in it
    #[command(help_template = HELP, override_usage = "s1post folder get <FOLDER>")]
    Get {
        /// Name, ID or folder of the folder
        #[arg(value_name = "FOLDER", help_heading = "Arguments")]
        item: String,
    },
    /// Create a folder in a collection or folder
    #[command(help_template = HELP, override_usage = "s1post folder create <PLACE> <NAME> [OPTIONS]", visible_alias = "add")]
    Create {
        /// Collection or folder to hold it
        #[arg(value_name = "PLACE", help_heading = "Arguments")]
        place: String,
        /// Name of the new item
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        name: String,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Edit the name, description, authorization or scripts of a folder
    #[command(help_template = HELP, override_usage = "s1post folder update <FOLDER> [OPTIONS]", args_override_self = true)]
    Update {
        /// Name, ID or folder of the folder
        #[arg(value_name = "FOLDER", help_heading = "Arguments")]
        item: String,
        /// New name
        #[arg(
            long,
            visible_alias = "rename",
            value_name = "NAME",
            help_heading = "Content"
        )]
        name: Option<String>,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Delete a folder. The files go to the app's trash
    #[command(help_template = HELP, override_usage = "s1post folder delete <FOLDER> [--yes]", visible_alias = "rm")]
    Delete {
        /// Name, ID or folder of the folder
        #[arg(value_name = "FOLDER", help_heading = "Arguments")]
        item: String,
    },
}

impl FolderCommand {
    /// May write to the workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::List { .. } | Self::Get { .. })
    }
}

#[derive(Subcommand, Debug)]
pub enum RequestCommand {
    /// List requests, in the whole workspace or in one collection or folder
    #[command(help_template = HELP, override_usage = "s1post request list [PLACE] [OPTIONS]")]
    List {
        /// Collection hay folder
        #[arg(value_name = "PLACE", help_heading = "Arguments")]
        place: Option<String>,
        /// Only requests with this method
        #[arg(long, value_name = "METHOD", help_heading = "Filter")]
        method: Option<String>,
    },
    /// Show a request
    #[command(help_template = HELP, override_usage = "s1post request get <REQUEST> [OPTIONS]")]
    Get {
        /// Name, ID or file of the request
        #[arg(value_name = "REQUEST", help_heading = "Arguments")]
        item: String,
        /// Show values that look like secrets too
        #[arg(long, help_heading = "Output")]
        show_secrets: bool,
    },
    /// Create a request in a collection or folder
    #[command(help_template = HELP, override_usage = "s1post request create <PLACE> <NAME> [OPTIONS]", visible_alias = "add", args_override_self = true, after_help = REQUEST_CREATE_EXAMPLES)]
    Create {
        /// Collection or folder to hold it
        #[arg(value_name = "PLACE", help_heading = "Arguments")]
        place: String,
        /// Name of the new item
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        name: String,
        /// Item type: http (default), graphql, websocket
        #[arg(
            long = "type",
            value_name = "TYPE",
            help_heading = "What to send",
            hide_possible_values = true
        )]
        kind: Option<ItemType>,
        #[command(flatten)]
        change: Box<RequestChange>,
    },
    /// Edit a request; several changes are written at once
    #[command(help_template = HELP, override_usage = "s1post request update <REQUEST> [OPTIONS]", args_override_self = true, after_help = REQUEST_UPDATE_EXAMPLES)]
    Update {
        /// Name, ID or file of the request
        #[arg(value_name = "REQUEST", help_heading = "Arguments")]
        item: String,
        /// New name
        #[arg(
            long,
            visible_alias = "rename",
            value_name = "NAME",
            help_heading = "Content"
        )]
        name: Option<String>,
        #[command(flatten)]
        change: Box<RequestChange>,
    },
    /// Delete a request. The file goes to the app's trash
    #[command(help_template = HELP, override_usage = "s1post request delete <REQUEST> [--yes]", visible_alias = "rm")]
    Delete {
        /// Name, ID or file of the request
        #[arg(value_name = "REQUEST", help_heading = "Arguments")]
        item: String,
    },
}

impl RequestCommand {
    /// May write to the workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::List { .. } | Self::Get { .. })
    }
}

/// Authorization and scripts, shared by collections, folders and requests.
#[derive(Args, Debug, Default)]
pub struct SharedChange {
    /// Markdown description. @file reads a file, - reads stdin
    #[arg(long, value_name = "TEXT", help_heading = "Content")]
    pub description: Option<String>,
    /// Tags, replacing all existing ones. Repeatable; "--tag ''" removes them all
    #[arg(long, value_name = "TAG", help_heading = "Content")]
    pub tag: Vec<String>,
    /// Authorization type such as bearer, basic or apikey. "none" is no authorization, "inherit" uses the parent's
    #[arg(long, value_name = "TYPE", help_heading = "Authorization")]
    pub auth: Option<String>,
    /// Parameter of the authorization type, named as in a collection file. Repeatable
    #[arg(long, value_name = "NAME=VALUE", help_heading = "Authorization")]
    pub auth_param: Vec<String>,
    /// Basic: user name, and password as {{variable}}
    #[arg(long, value_name = "USER:PASSWORD", help_heading = "Authorization")]
    pub user: Option<String>,
    /// Bearer: token as {{variable}}
    #[arg(long, value_name = "TOKEN", help_heading = "Authorization")]
    pub bearer: Option<String>,
    /// Script to run before sending. @file reads a file, - reads stdin, an empty string removes it
    #[arg(long, value_name = "SCRIPT", help_heading = "Script")]
    pub script_before: Option<String>,
    /// Script to run after the response arrives
    #[arg(long, value_name = "SCRIPT", help_heading = "Script")]
    pub script_after: Option<String>,
}

#[derive(Args, Debug, Default)]
pub struct RequestChange {
    /// URL. A part after ? replaces the query params; without it they are kept
    #[arg(long, value_name = "URL", help_heading = "What to send")]
    pub url: Option<String>,
    /// Method
    #[arg(
        short = 'X',
        long,
        value_name = "METHOD",
        help_heading = "What to send"
    )]
    pub method: Option<String>,
    /// Set a header, replacing one of the same name. Repeatable; a name given twice makes two rows
    #[arg(
        short = 'H',
        long,
        value_name = "NAME: VALUE",
        help_heading = "What to send"
    )]
    pub header: Vec<String>,
    /// Remove a header. Repeatable
    #[arg(long, value_name = "NAME", help_heading = "What to send")]
    pub remove_header: Vec<String>,
    /// Set a query param, replacing one of the same name. Repeatable; a name given twice makes two rows
    #[arg(long, value_name = "NAME=VALUE", help_heading = "What to send")]
    pub param: Vec<String>,
    /// Remove a query param. Repeatable
    #[arg(long, value_name = "NAME", help_heading = "What to send")]
    pub remove_param: Vec<String>,
    /// Remove every query param
    #[arg(long, help_heading = "What to send", conflicts_with_all = ["param", "remove_param"])]
    pub clear_params: bool,
    /// Value for a :name segment in the URL. Repeatable
    #[arg(long, value_name = "NAME=VALUE", help_heading = "What to send")]
    pub path_param: Vec<String>,
    /// Body. @file reads the file's content, - reads stdin. For GraphQL this is the query
    #[arg(
        short = 'd',
        long,
        value_name = "BODY",
        help_heading = "Body",
        conflicts_with = "form"
    )]
    pub body: Option<String>,
    /// Body type: none, json, xml, html, javascript, text, form, multipart, file, graphql. For file,
    /// --body is the path
    #[arg(
        long,
        value_name = "TYPE",
        help_heading = "Body",
        hide_possible_values = true
    )]
    pub body_type: Option<BodyType>,
    /// Variables of the GraphQL query, as JSON. @file reads a file, - reads stdin
    #[arg(long, value_name = "JSON", help_heading = "Body")]
    pub variables: Option<String>,
    /// GraphQL operation to send when the query has several. An empty string removes it
    #[arg(long, value_name = "NAME", help_heading = "Body")]
    pub operation_name: Option<String>,
    /// One form field, name=value or name=@file-path. Repeatable
    #[arg(short = 'F', long, value_name = "FIELD", help_heading = "Body")]
    pub form: Vec<String>,
    #[command(flatten)]
    pub shared: SharedChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ItemType {
    Http,
    Graphql,
    Websocket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum BodyType {
    None,
    Json,
    Xml,
    Html,
    Javascript,
    Text,
    #[value(alias = "urlencoded")]
    Form,
    #[value(alias = "formdata")]
    Multipart,
    File,
    Graphql,
}

#[derive(Subcommand, Debug)]
pub enum ExampleCommand {
    /// List the examples of a request
    #[command(help_template = HELP, override_usage = "s1post example list <REQUEST>")]
    List {
        /// Name, ID or file of the request
        #[arg(value_name = "REQUEST", help_heading = "Arguments")]
        request: String,
    },
    /// Show an example
    #[command(help_template = HELP, override_usage = "s1post example get <REQUEST/EXAMPLE|ID>")]
    Get {
        /// Name path of the request followed by the example name, or the example ID
        #[arg(value_name = "EXAMPLE", help_heading = "Arguments")]
        item: String,
        /// Show values that look like secrets too
        #[arg(long, help_heading = "Output")]
        show_secrets: bool,
    },
    /// Add an example to a request
    #[command(help_template = HELP, override_usage = "s1post example create <REQUEST> <NAME> [OPTIONS]", visible_alias = "add", args_override_self = true)]
    Create {
        /// Name, ID or file of the request
        #[arg(value_name = "REQUEST", help_heading = "Arguments")]
        request: String,
        /// Name of the new item
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        name: String,
        #[command(flatten)]
        change: ExampleChange,
    },
    /// Edit an example
    #[command(help_template = HELP, override_usage = "s1post example update <REQUEST/EXAMPLE|ID> [OPTIONS]", args_override_self = true)]
    Update {
        /// Name path of the request followed by the example name, or the example ID
        #[arg(value_name = "EXAMPLE", help_heading = "Arguments")]
        item: String,
        /// New name
        #[arg(
            long,
            visible_alias = "rename",
            value_name = "NAME",
            help_heading = "Example"
        )]
        name: Option<String>,
        #[command(flatten)]
        change: ExampleChange,
    },
    /// Remove an example from a request
    #[command(help_template = HELP, override_usage = "s1post example delete <REQUEST/EXAMPLE|ID> [--yes]", visible_alias = "rm")]
    Delete {
        /// Name path of the request followed by the example name, or the example ID
        #[arg(value_name = "EXAMPLE", help_heading = "Arguments")]
        item: String,
    },
}

impl ExampleCommand {
    /// May write to the workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::List { .. } | Self::Get { .. })
    }
}

#[derive(Args, Debug, Default)]
pub struct ExampleChange {
    /// Response status code
    #[arg(
        long,
        visible_alias = "status-code",
        value_name = "CODE",
        value_parser = clap::value_parser!(u16).range(100..=599),
        help_heading = "Example"
    )]
    pub status: Option<u16>,
    /// Set a response header. Repeatable
    #[arg(
        short = 'H',
        long,
        visible_alias = "headers",
        value_name = "NAME: VALUE",
        help_heading = "Example"
    )]
    pub header: Vec<String>,
    /// Response body. @file reads a file, - reads stdin
    #[arg(short = 'd', long, value_name = "BODY", help_heading = "Example")]
    pub body: Option<String>,
    /// Reason phrase for the status code. Empty means the standard one
    #[arg(long, value_name = "TEXT", help_heading = "Example")]
    pub status_text: Option<String>,
    /// URL in the example's request. The saved request is not changed
    #[arg(long, value_name = "URL", help_heading = "Example request")]
    pub url: Option<String>,
    /// Method in the example's request
    #[arg(
        short = 'X',
        long,
        value_name = "METHOD",
        help_heading = "Example request"
    )]
    pub method: Option<String>,
    /// Set a request header. Repeatable
    #[arg(
        long,
        visible_alias = "request-headers",
        value_name = "NAME: VALUE",
        help_heading = "Example request"
    )]
    pub request_header: Vec<String>,
    /// Set a query param. Repeatable
    #[arg(long, value_name = "NAME=VALUE", help_heading = "Example request")]
    pub request_param: Vec<String>,
    /// Request body. @file reads a file, - reads stdin
    #[arg(long, value_name = "BODY", help_heading = "Example request")]
    pub request_body: Option<String>,
    /// Copy the current request into the example, replacing the saved request part
    #[arg(long, help_heading = "Example", conflicts_with = "clear_request")]
    pub copy_request: bool,
    /// Remove the request part of the example
    #[arg(
        long,
        help_heading = "Example",
        conflicts_with_all = ["url", "method", "request_header", "request_param", "request_body"]
    )]
    pub clear_request: bool,
}
