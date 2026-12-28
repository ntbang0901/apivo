//! Flags of the import, export and convert commands.

use std::path::PathBuf;

use clap::Args;

use super::Common;

#[derive(Args, Debug)]
pub struct ImportArgs {
    /// Files, folders, archives, web or Git addresses, or - for stdin
    #[arg(value_name = "SOURCE", required = true, help_heading = "Arguments")]
    pub sources: Vec<String>,
    /// Put what gets imported into this collection or folder
    #[arg(long, value_name = "PLACE", help_heading = "Import")]
    pub into: Option<String>,
    /// Name for what gets imported, when the source gives exactly one item
    #[arg(
        long,
        value_name = "NAME",
        help_heading = "Import",
        conflicts_with = "replace"
    )]
    pub name: Option<String>,
    /// Read as this format instead of detecting it, for example openapi, postman, curl
    #[arg(long, value_name = "FORMAT", help_heading = "Import")]
    pub format: Option<String>,
    /// An option of the format. Repeatable
    #[arg(long, value_name = "NAME=VALUE", help_heading = "Import")]
    pub option: Vec<String>,
    /// Replace collections and environments with the same ID or name instead of adding copies. The old ones
    /// go to the trash
    #[arg(long, help_heading = "Import", conflicts_with = "into")]
    pub replace: bool,
    /// Import even without a secret store on this machine, leaving secret values out
    #[arg(long, help_heading = "Import")]
    pub skip_secrets: bool,
    /// Only show what would be imported, write nothing
    #[arg(long, help_heading = "Import")]
    pub dry_run: bool,
    /// Exit with code 1 on any note or unreadable file
    #[arg(long, help_heading = "Output")]
    pub strict: bool,
    /// Do not verify certificates when downloading from a web address
    #[arg(short = 'k', long, help_heading = "Network")]
    pub insecure: bool,
    /// PEM file with extra CA certificates to trust when downloading
    #[arg(long, value_name = "FILE", help_heading = "Network")]
    pub ssl_extra_ca_certs: Vec<PathBuf>,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// A collection, folder, request, environment or "globals". Empty means the whole workspace
    #[arg(value_name = "ITEM", help_heading = "Arguments")]
    pub places: Vec<String>,
    /// Format: postman, postman-dump, s1post, http
    #[arg(
        long,
        value_name = "FORMAT",
        default_value = "postman",
        help_heading = "Export"
    )]
    pub format: String,
    /// Write this machine's local values instead of the shared ones. Secret variables are never written
    #[arg(long, help_heading = "Export")]
    pub local_values: bool,
    #[command(flatten)]
    pub out: OutputArgs,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Args, Debug)]
pub struct ConvertArgs {
    /// Files, folders, archives, web addresses, or - for stdin
    #[arg(value_name = "SOURCE", required = true, help_heading = "Arguments")]
    pub sources: Vec<String>,
    /// Target format: postman, postman-dump, s1post, http
    #[arg(
        long,
        value_name = "FORMAT",
        default_value = "postman",
        help_heading = "Convert"
    )]
    pub to: String,
    /// Read as this format instead of detecting it
    #[arg(long, value_name = "FORMAT", help_heading = "Convert")]
    pub format: Option<String>,
    #[command(flatten)]
    pub out: OutputArgs,
    #[command(flatten)]
    pub common: Common,
}

/// Where and how `export` and `convert` write their result.
#[derive(Args, Debug)]
pub struct OutputArgs {
    /// File to write, or a folder when there are several files. With s1post, a name ending in .zip is a ZIP
    /// file, anything else a folder. Prints to stdout when empty
    #[arg(short = 'o', long, value_name = "FILE", help_heading = "Write")]
    pub output: Option<PathBuf>,
    /// Pack all files into one ZIP file
    #[arg(long, help_heading = "Write", requires = "output")]
    pub zip: bool,
    /// Replace existing files
    #[arg(short = 'f', long, help_heading = "Write")]
    pub force: bool,
    /// An option of the target format. Repeatable
    #[arg(long, value_name = "NAME=VALUE", help_heading = "Write")]
    pub option: Vec<String>,
}

pub(super) const EXPORT_EXAMPLES: &str = "\
Examples:
    s1post export 'Shop' -o shop.postman_collection.json
    s1post export 'Shop/Orders' Staging --format postman -o out/
    s1post export --format s1post -o backup.zip";

pub(super) const CONVERT_EXAMPLES: &str = "\
No workspace needed.

Examples:
  s1post convert openapi.yaml -o api.postman_collection.json
    s1post convert old.postman_v1.json --to postman -o new.json
    s1post convert shop.postman_collection.json --to s1post -o shop/";

pub(super) const IMPORT_EXAMPLES: &str = "\
Reads: Postman (v1, v2, environment, data dump), OpenAPI, Swagger, RAML, WSDL, WADL, cURL, HAR,
Insomnia, Bruno, JMeter, SoapUI, Hoppscotch, Thunder Client, .http files, .env files.

Examples:
  s1post import shop.postman_collection.json
    s1post import openapi.yaml --into 'Shop'
  pbpaste | s1post import - --format curl
  s1post import ./bruno-collection --dry-run --json";
