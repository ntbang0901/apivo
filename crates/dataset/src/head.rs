//! Vài dòng đầu của một nguồn, để dựng dữ liệu ban đầu ở nơi khác.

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
                // Cột lồng nhau được giữ thành chữ JSON trong bản đệm.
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

/// Nhiều nhất `most` dòng đầu của nguồn, mỗi dòng là một object theo tên cột.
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
