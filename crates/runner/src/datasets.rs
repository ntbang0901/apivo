//! `pm.datasets`: the host supplies datasets; the engine only forwards the script's calls.

use std::fmt;

use async_trait::async_trait;
use s1post_script::DatasetQuery;
use serde_json::Value;

#[async_trait]
pub trait Datasets: fmt::Debug + Send + Sync {
    /// Runs one query and keeps the result for the script to read in parts.
    async fn open(&self, query: DatasetQuery) -> Opened;

    /// The next batch of rows. The error is a sentence for the user.
    async fn next(&self, cursor: u32) -> Result<Batch, String>;

    /// The script stopped reading.
    fn close(&self, cursor: u32);
}

/// A query that was asked, including a failed one.
#[derive(Debug)]
pub struct Opened {
    /// Name of the dataset found, or what the script passed when none was.
    pub dataset: String,
    pub source: Option<String>,
    /// The SQL as written, nothing substituted.
    pub sql: String,
    pub result: Result<Cursor, String>,
}

#[derive(Debug)]
pub struct Cursor {
    pub id: u32,
    pub columns: Vec<String>,
    /// Row count of the whole result.
    pub rows: u64,
    pub first: Batch,
}

#[derive(Debug)]
pub struct Batch {
    /// One object per row, keyed by column name.
    pub rows: Vec<Value>,
    pub done: bool,
}
