//! The first rows of a source, to seed data elsewhere.

use std::{
    collections::HashMap,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use s1post_core::Scopes;
use s1post_store::{DatasetDoc, SourceDoc};
use serde_json::{Map, Value};

use crate::{Cache, Cell, Column, Files, Known, Query, Sink, Trouble, ask, sql::quote_name};

const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Head {
    columns: Vec<Column>,
    rows: Vec<Map<String, Value>>,
}

impl Sink for Head {
    fn column(&mut self, column: Column) -> Result<(), Trouble> {
        self.columns.push(column);
        Ok(())
    }

    fn row(&mut self, cells: Vec<Cell>) -> Result<bool, Trouble> {
        let row = self.columns.iter().enumerate().map(|(at, column)| {
            let value = match cells.get(at) {
                // Nested columns are kept as JSON text in the cache.
                Some(Cell::Text(text)) if column.kind == "json" => {
                    serde_json::from_str(text).unwrap_or_else(|_| text.as_str().into())
                }
                Some(cell) => cell.to_json(),
                None => Value::Null,
            };
            (column.name.clone(), value)
        });
        self.rows.push(row.collect());
        Ok(true)
    }
}

/// At most the first `most` rows of the source, each an object keyed by column name.
pub fn first_rows(
    cache: &Cache,
    files: Files<'_>,
    source: &SourceDoc,
    most: usize,
) -> Result<Vec<Map<String, Value>>, Trouble> {
    let typed = format!("SELECT * FROM {} LIMIT {most}", quote_name(&source.name));
    let (scopes, named) = (Scopes::default(), HashMap::new());
    let bound = Known::with_named(&scopes, &named).bind_as_written(&typed, &[])?;
    let dataset = DatasetDoc {
        sources: vec![source.clone()],
        ..DatasetDoc::default()
    };
    let query = Query {
        dataset: &dataset,
        files,
        bound: &bound,
        typed: &typed,
        timeout: TIMEOUT,
    };
    let mut head = Head::default();
    let stop = Arc::new(AtomicBool::new(false));
    ask(cache, &query, &stop, &mut head, &mut |_, _, _| {})?;
    Ok(head.rows)
}
