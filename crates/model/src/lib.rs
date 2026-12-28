//! Reads and writes Postman collections and environments; substitutes variables; turns the URL the user typed into the URL sent.
//!
//! This crate does no networking. The reader is more lenient than the schema: real files often lack fields,
//! or use a string where the schema says object.

mod auth;
mod body;
mod collection;
mod dotenv;
mod json;
mod param;
mod request;
mod rows;
mod scope;
mod substitute;
mod text;
mod url;

use serde_json::{Map, Value};

pub use body::{BodyDef, BodyMode, FileSource, FormContent, FormPart, GraphQl};
pub use collection::{CallDef, Collection, Event, Folder, Item, Listen, Node, PROXY_KEY, Settings};
pub use dotenv::parse_dotenv;
pub use param::Param;
pub use request::RequestDef;
pub use rows::{RowFormat, parse_csv_text, parse_rows, uneven_lines};
pub use scope::{ScopeFile, parse_scope, scope_to_value};
pub use substitute::{Lookup, substitute, variable_names};
pub use url::{Encoding, UrlDef, UrlError};

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("the file is not valid JSON: error at line {}, column {}", .0.line(), .0.column())]
    Json(#[from] serde_json::Error),
    /// The file could be read but is not of the expected kind, with a reason for the user.
    #[error("{0}")]
    Shape(String),
}

/// Unknown keys met while reading. Kept so that writing does not lose the user's data.
///
/// Unknown keys one level down (in `info`, `script`, `auth`, `options`, `graphql`, `file`)
/// are stored under the name of their parent key; on writing they are mixed back where they were.
pub type Extra = Map<String, Value>;
