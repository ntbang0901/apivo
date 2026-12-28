//! `pm.datasets` of the app and the command line: run a query, keep the result in a temporary file and hand it out in batches.

use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use s1post_runner::{Batch, Cursor, DatasetAsked, DatasetQuery, Datasets, Opened};
use s1post_store::{DatasetDoc, new_id};
use serde_json::{Map, Value};

use crate::{
    Cache, Cell, Files, Known, Query, ResultStore, RowReader, Trouble, ask, cell_of_json,
    sql::Bound, view_sql,
};

/// Rows a script fetches each time.
const PART: u64 = 500;
const MOST: u64 = u32::MAX as u64;
const TIMEOUT: Duration = Duration::from_secs(60);

/// A dataset a script can see. Source file paths are relative to `root`.
pub struct Shown {
    pub id: String,
    pub doc: DatasetDoc,
    pub root: PathBuf,
}

type Find = dyn Fn(&str) -> Result<Shown, String> + Send + Sync;

/// What `pm.datasets` needs from the app or the command line.
pub struct Given {
    /// A dataset by ID or name. The error is a message for the user.
    pub find: Box<Find>,
    /// Called when needed, because the user may change the cache limit midway.
    pub cache: Box<dyn Fn() -> Cache + Send + Sync>,
    pub store: ResultStore,
    /// Whether files outside `root` may be read.
    pub outside: Box<dyn Fn(&Path) -> bool + Send + Sync>,
    /// What a view can read through `{{env:NAME}}`.
    pub named: HashMap<String, String>,
}

pub struct ScriptData(Arc<Inner>);

struct Inner {
    given: Given,
    open: Mutex<HashMap<u32, Reading>>,
    count: AtomicU32,
}

struct Reading {
    reader: RowReader,
    /// ID of the result file.
    file: String,
    at: u64,
}

impl fmt::Debug for ScriptData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScriptData").finish_non_exhaustive()
    }
}

impl ScriptData {
    pub fn new(given: Given) -> Self {
        Self(Arc::new(Inner {
            given,
            open: Mutex::default(),
            count: AtomicU32::new(0),
        }))
    }
}

/// When a script is stopped midway, the running query must stop too.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[async_trait]
impl Datasets for ScriptData {
    async fn open(&self, query: DatasetQuery) -> Opened {
        let inner = self.0.clone();
        let asked = query.dataset.clone();
        let stop = StopOnDrop(Arc::default());
        let flag = stop.0.clone();
        let ran = tokio::task::spawn_blocking(move || inner.open(&query, &flag)).await;
        ran.unwrap_or_else(|_| Opened {
            dataset: asked,
            source: None,
            sql: String::new(),
            result: Err("could not query the dataset".into()),
        })
    }

    async fn next(&self, cursor: u32) -> Result<Batch, String> {
        let inner = self.0.clone();
        let read = tokio::task::spawn_blocking(move || inner.next(cursor)).await;
        read.unwrap_or_else(|_| Err("could not read the result".into()))
    }

    fn close(&self, cursor: u32) {
        self.0.close(cursor);
    }
}

impl Inner {
    fn open(&self, query: &DatasetQuery, stop: &Arc<AtomicBool>) -> Opened {
        let source = match &query.what {
            DatasetAsked::Sql { source, .. } => source.clone(),
            DatasetAsked::View(_) => None,
        };
        let mut opened = Opened {
            dataset: query.dataset.clone(),
            source,
            sql: String::new(),
            result: Err(String::new()),
        };
        if let DatasetAsked::Sql { sql, .. } = &query.what {
            opened.sql.clone_from(sql);
        }
        opened.result = (self.given.find)(&query.dataset).and_then(|shown| {
            opened.dataset.clone_from(&shown.doc.name);
            if let DatasetAsked::View(view) = &query.what {
                opened.sql = view_sql(&shown.doc, view).map_err(|trouble| trouble.to_string())?;
            }
            self.run(&shown, query, &opened.sql, stop)
                .map_err(|trouble| trouble.to_string())
        });
        opened
    }

    fn run(
        &self,
        shown: &Shown,
        query: &DatasetQuery,
        typed: &str,
        stop: &Arc<AtomicBool>,
    ) -> Result<Cursor, Trouble> {
        let params = params(&query.params)?;
        let known = Known::with_named(&query.scopes, &self.given.named);
        let bound = match &query.what {
            DatasetAsked::Sql {
                source: Some(source),
                ..
            } => return Err(direct(&shown.doc, source)),
            DatasetAsked::Sql { .. } => known.bind_as_written(typed, &params)?,
            DatasetAsked::View(_) => known.bind(typed, &params)?,
        };
        let file = new_id();
        if bound.has_secret() {
            self.given.store.hold_in_memory(&file)?;
        }
        let answered = self
            .answer(shown, typed, &bound, &file, stop)
            .and_then(|()| RowReader::open(&self.given.store.path(&file)));
        let reader = match answered {
            Ok(reader) => reader,
            Err(trouble) => {
                self.given.store.remove(&file);
                return Err(trouble);
            }
        };
        let columns = reader.columns.iter().map(|one| one.name.clone()).collect();
        let rows = reader.rows;
        let id = self.count.fetch_add(1, Ordering::Relaxed);
        self.open_results().insert(
            id,
            Reading {
                reader,
                file,
                at: 0,
            },
        );
        let first = self.next(id).map_err(Trouble::file)?;
        Ok(Cursor {
            id,
            columns,
            rows,
            first,
        })
    }

    fn answer(
        &self,
        shown: &Shown,
        typed: &str,
        bound: &Bound,
        file: &str,
        stop: &Arc<AtomicBool>,
    ) -> Result<(), Trouble> {
        let outside = |path: &Path| (self.given.outside)(path);
        let query = Query {
            dataset: &shown.doc,
            files: Files {
                root: &shown.root,
                outside: &outside,
            },
            bound,
            typed,
            timeout: TIMEOUT,
        };
        let mut writer = self.given.store.create(file, MOST, Box::new(|_| {}))?;
        ask(
            &(self.given.cache)(),
            &query,
            stop,
            &mut writer,
            &mut |_, _, _| {},
        )?;
        writer.finish()?;
        Ok(())
    }

    fn next(&self, cursor: u32) -> Result<Batch, String> {
        let mut open = self.open_results();
        let Some(reading) = open.get_mut(&cursor) else {
            return Err("this result has been closed".into());
        };
        let end = reading.reader.rows.min(reading.at + PART);
        let mut rows = vec![];
        for at in reading.at..end {
            let cells = reading
                .reader
                .row(at)
                .map_err(|trouble| trouble.to_string())?;
            let columns = reading.reader.columns.iter();
            let row: Map<String, Value> = columns
                .zip(&cells)
                .map(|(column, cell)| (column.name.clone(), cell.to_json()))
                .collect();
            rows.push(Value::Object(row));
        }
        reading.at = end;
        let done = end == reading.reader.rows;
        drop(open);
        if done {
            self.close(cursor);
        }
        Ok(Batch { rows, done })
    }

    fn close(&self, cursor: u32) {
        if let Some(reading) = self.open_results().remove(&cursor) {
            drop(reading.reader);
            self.given.store.remove(&reading.file);
        }
    }

    fn open_results(&self) -> MutexGuard<'_, HashMap<u32, Reading>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let open = std::mem::take(&mut *self.open_results());
        for reading in open.into_values() {
            drop(reading.reader);
            self.given.store.remove(&reading.file);
        }
    }
}

fn params(values: &[Value]) -> Result<Vec<Cell>, Trouble> {
    values
        .iter()
        .map(|value| match value {
            Value::Array(_) | Value::Object(_) => Err(Trouble::sql(
                "a parameter can only be a string, a number, true, false or null",
            )),
            value => Ok(cell_of_json(value)),
        })
        .collect()
}

/// No source kind is a database yet.
fn direct(dataset: &DatasetDoc, source: &str) -> Trouble {
    match dataset.source(source) {
        Some(_) => Trouble::sql("this source is a file, there is no database to query directly"),
        None => Trouble::missing(format!("no source named {source}")),
    }
}
