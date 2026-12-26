//! `pm.datasets` của app và dòng lệnh: chạy câu, giữ kết quả trong file tạm rồi đưa từng phần.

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
use s1post_core::Scopes;
use s1post_runner::{Batch, Cursor, DatasetAsked, DatasetQuery, Datasets, Opened};
use s1post_store::{DatasetDoc, new_id};
use serde_json::{Map, Value};

use crate::{
    Cache, Cell, Files, Query, ResultStore, RowReader, Trouble, ask, carries_secret, cell_of_json,
    sql::{self, Bound, Dialect},
    variable, view_sql,
};

/// Số dòng mỗi lần script lấy.
const PART: u64 = 500;
const MOST: u64 = u32::MAX as u64;
const TIMEOUT: Duration = Duration::from_secs(60);

/// Một dataset mà script được thấy. Đường dẫn file của nguồn tính từ `root`.
pub struct Shown {
    pub id: String,
    pub doc: DatasetDoc,
    pub root: PathBuf,
}

type Find = dyn Fn(&str) -> Result<Shown, String> + Send + Sync;
type Text = dyn Fn(&str) -> Option<String> + Send + Sync;

/// Phần của app hay dòng lệnh mà `pm.datasets` cần.
pub struct Given {
    /// Dataset theo ID hoặc tên. Lỗi là câu nói cho người dùng.
    pub find: Box<Find>,
    /// Gọi lúc cần, vì người dùng có thể đổi trần của bản đệm giữa chừng.
    pub cache: Box<dyn Fn() -> Cache + Send + Sync>,
    pub store: ResultStore,
    /// File nằm ngoài `root` có được đọc không.
    pub outside: Box<dyn Fn(&Path) -> bool + Send + Sync>,
    /// Giá trị của `{{env:TÊN}}`.
    pub env: Box<Text>,
}

pub struct ScriptData(Arc<Inner>);

struct Inner {
    given: Given,
    open: Mutex<HashMap<u32, Reading>>,
    count: AtomicU32,
}

struct Reading {
    reader: RowReader,
    /// ID của file kết quả.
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

/// Script bị dừng giữa chừng thì câu đang chạy cũng phải dừng.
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
            result: Err("không hỏi được dataset".into()),
        })
    }

    async fn next(&self, cursor: u32) -> Result<Batch, String> {
        let inner = self.0.clone();
        let read = tokio::task::spawn_blocking(move || inner.next(cursor)).await;
        read.unwrap_or_else(|_| Err("không đọc được kết quả".into()))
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
        let bound = match &query.what {
            DatasetAsked::Sql {
                source: Some(source),
                ..
            } => return Err(direct(&shown.doc, source)),
            DatasetAsked::Sql { .. } => sql::bind_as_written(typed, &params, Dialect::Sqlite)?,
            DatasetAsked::View(_) => self.bound(typed, &params, &query.scopes)?,
        };
        let file = new_id();
        if carries_secret(&query.scopes, &bound) {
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

    fn bound(&self, typed: &str, params: &[Cell], scopes: &Scopes) -> Result<Bound, Trouble> {
        let env = |name: &str| (self.given.env)(name);
        let known = |name: &str| variable(scopes, &env, name);
        sql::bind(typed, params, &known, Dialect::Sqlite)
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
            return Err("kết quả này đã đóng".into());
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
                "tham số chỉ nhận chữ, số, true, false hoặc null",
            )),
            value => Ok(cell_of_json(value)),
        })
        .collect()
}

/// Chưa có loại nguồn nào là CSDL.
fn direct(dataset: &DatasetDoc, source: &str) -> Trouble {
    match dataset.source(source) {
        Some(_) => Trouble::sql("nguồn này là file, không có CSDL để hỏi thẳng"),
        None => Trouble::missing(format!("không có nguồn nào tên {source}")),
    }
}
