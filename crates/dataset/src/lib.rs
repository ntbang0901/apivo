//! Datasets: load CSV, JSON and spreadsheet files into SQLite tables, then query them with SQL. The app, the command
//! line and collection runs share this crate; it knows nothing about the UI or how variables are resolved.

mod cache;
mod cell;
mod export;
mod generate;
mod head;
mod keep;
mod kinds;
mod names;
mod pages;
mod query;
mod read;
mod results;
mod rows;
mod sample;
mod script;
pub mod sql;
mod variables;

use std::time::Duration;

use s1post_store::{DatasetDoc, SourceDoc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use cache::{Cache, Files, Loaded, Progress, private_dir, resolve};
pub use cell::Cell;
pub use export::{Format, export};
pub use generate::{Generated, MOST_GENERATED, generate};
pub use head::first_rows;
pub use keep::{copy_into, keep, keep_copy, rename_source, safe_name, same_content};
pub use kinds::{cell_of_json, cell_of_text};
pub use names::{NameKind, Named, ids, names};
pub use pages::{Arranged, Order, Page, page};
pub use query::{Query, ask, check};
pub use read::{Look, look};
pub use results::{ResultStore, RowReader, Writer, shape};
pub use rows::{RowsOf, ViewRows, view_rows};
pub use sample::{SAMPLE_CSV, SAMPLE_FILE};
pub use script::{Given, ScriptData, Shown};
pub use variables::Known;

/// The dataset with this ID, or else with this name ignoring case. The error lists those sharing the name; empty means
/// there is none.
pub fn chosen<T>(
    all: impl IntoIterator<Item = T>,
    wanted: &str,
    key: impl Fn(&T) -> (&str, &str),
) -> Result<T, Vec<T>> {
    let lower = wanted.to_lowercase();
    let mut found: Vec<T> = all
        .into_iter()
        .filter(|one| key(one).0 == wanted || key(one).1.to_lowercase() == lower)
        .collect();
    if let Some(at) = found.iter().position(|one| key(one).0 == wanted) {
        return Ok(found.swap_remove(at));
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        _ => Err(found),
    }
}

/// The SQL of a view, looked up by ID or name. A source name or ID means all rows of that source.
pub fn view_sql(dataset: &DatasetDoc, wanted: &str) -> Result<String, Trouble> {
    if let Some(view) = dataset.view(wanted) {
        return Ok(view.query.clone());
    }
    if let Some(source) = dataset.source(wanted) {
        return Ok(format!("SELECT * FROM {}", sql::quote_name(&source.name)));
    }
    Err(Trouble::missing(format!(
        "dataset {} has no view named {wanted}",
        dataset.name
    )))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "DatasetColumn")]
pub struct Column {
    pub name: String,
    /// For display: `integer`, `number`, `text`, `boolean`, `json`, or the database type.
    pub kind: String,
}

/// Receives the rows of a file or a query. A new column is always appended at the end, before the first row
/// that uses it.
pub trait Sink {
    fn column(&mut self, column: Column) -> Result<(), Trouble>;
    /// Fewer cells than columns means the last ones have no value. `false` means enough, stop reading.
    fn row(&mut self, cells: Vec<Cell>) -> Result<bool, Trouble>;
}

/// A query sent straight to a database.
pub struct Ask {
    pub sql: String,
    pub params: Vec<Cell>,
    pub limit: Option<u64>,
    pub timeout: Option<Duration>,
    pub write: bool,
}

pub struct Answer {
    pub columns: Vec<Column>,
    /// Each batch holds at most 500 rows. Dropping the receiver means reading must stop.
    pub rows: tokio::sync::mpsc::Receiver<Result<Vec<Vec<Cell>>, Trouble>>,
    /// Rows changed, only for a writing statement.
    pub changed: Option<u64>,
}

/// A source that lives in a database. There is no such source kind yet.
#[async_trait::async_trait]
pub trait Live: Send + Sync {
    async fn ask(&self, source: &SourceDoc, ask: Ask) -> Result<Answer, Trouble>;
    /// The whole table, to load into the cache.
    async fn table(&self, source: &SourceDoc) -> Result<Answer, Trouble>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct Trouble {
    pub kind: TroubleKind,
    pub message: String,
    /// Character position in the statement the user typed.
    pub at: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TroubleKind {
    Missing,
    File,
    Sql,
    Refused,
    Connect,
    Login,
    Tls,
    Tunnel,
    Timeout,
    Stopped,
    TooBig,
    Other,
}

impl Trouble {
    pub fn new(kind: TroubleKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            at: None,
        }
    }

    pub fn missing(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::Missing, message)
    }

    pub fn file(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::File, message)
    }

    pub fn sql(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::Sql, message)
    }

    pub fn refused(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::Refused, message)
    }

    pub fn stopped() -> Self {
        Self::new(TroubleKind::Stopped, "canceled")
    }

    pub fn other(error: impl std::fmt::Display) -> Self {
        Self::new(TroubleKind::Other, error.to_string())
    }
}

impl From<rusqlite::Error> for Trouble {
    fn from(error: rusqlite::Error) -> Self {
        Self::other(format!("data cache error: {error}"))
    }
}
