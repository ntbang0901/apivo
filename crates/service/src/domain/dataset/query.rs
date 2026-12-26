//! Chạy một câu SQL hay một view: trang đầu trả về ngay, phần còn lại đếm dần trong nền.

use std::{
    path::Path,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};

use s1post_core::{Scopes, value_in_request};
use s1post_dataset::{
    Cache, Cell, Column, Files, Query, ResultStore, Sink, Trouble, cell_of_json, cell_of_text,
    sql::{self, Bound, Dialect},
};
use s1post_model::substitute;
use s1post_store::{DatasetDoc, new_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::oneshot;
use ts_rs::TS;

use super::{
    DatasetTrouble, TIMEOUT, Trusted,
    results::{Kept, cells_of},
};
use crate::{
    ApiError, AppEvent, ctx::Ctx, domain::response::listing::TableRow, route::Route, space::lock,
    values::Layer,
};

/// Màn hình chỉ giữ chừng này dòng; xuất ra file thì không có trần.
pub(super) const MOST_KEPT: u64 = 1_000_000;
const FIRST_PAGE: u64 = 100;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("dataset.query", query),
        Route::new("dataset.check", check),
        Route::new("dataset.format", format),
        Route::new("dataset.cancel", cancel),
    ]
}

/// Một câu đã sẵn để chạy, không còn phụ thuộc workspace.
#[derive(Clone)]
pub(super) struct Statement {
    doc: DatasetDoc,
    bound: Bound,
    typed: String,
    root: std::path::PathBuf,
    trusted: Trusted,
}

impl Statement {
    pub fn run(
        &self,
        cache: &Cache,
        stop: &Arc<AtomicBool>,
        sink: &mut dyn Sink,
        progress: &mut dyn FnMut(&str, u64, u64),
    ) -> Result<(), Trouble> {
        let outside = |file: &Path| self.trusted.allows(file);
        let query = self.query(&outside);
        s1post_dataset::ask(cache, &query, stop, sink, progress)
    }

    fn query<'a>(&'a self, outside: &'a dyn Fn(&Path) -> bool) -> Query<'a> {
        Query {
            dataset: &self.doc,
            files: Files {
                root: &self.root,
                outside,
            },
            bound: &self.bound,
            typed: &self.typed,
            timeout: TIMEOUT,
        }
    }
}

impl Ctx {
    /// Biến mà ô SQL nhìn thấy: environment đang chọn rồi tới biến toàn cục.
    async fn sql_variables(&self, environment: Option<String>) -> Result<Scopes, ApiError> {
        let (environments, globals) = self
            .files(move |files| {
                let environments = environment
                    .map(|id| Layer::environments(files, &id))
                    .unwrap_or_default();
                Ok((environments, Layer::globals(files)))
            })
            .await?;
        Ok(Scopes {
            environment: self.stack(&environments)?,
            globals: self.stack(&[globals])?,
            ..Scopes::default()
        })
    }
}

fn lookup(scopes: &Scopes, name: &str) -> Option<String> {
    if let Some(found) = scopes.find(name) {
        return Some(value_in_request(&found.value));
    }
    if let Some(name) = name.strip_prefix("env:") {
        return std::env::var(name).ok();
    }
    if name.starts_with('$') {
        return s1post_dynamic::generate(name);
    }
    None
}

/// Giá trị của biến, đã thay cả biến lồng trong nó.
fn resolved(scopes: &Scopes, name: &str) -> Option<String> {
    let known = |name: &str| lookup(scopes, name);
    Some(substitute(&known(name)?, &known, &mut vec![]))
}

/// Ô nhập thử của `?`: chữ được thay biến rồi trông như số thì là số.
fn param(scopes: &Scopes, value: &Value) -> Cell {
    match value {
        Value::String(text) => {
            let known = |name: &str| lookup(scopes, name);
            cell_of_text(&substitute(text, &known, &mut vec![]))
        }
        other => cell_of_json(other),
    }
}

#[derive(Deserialize, TS)]
#[serde(untagged)]
enum DatasetWhat {
    /// ID hoặc tên của view; của nguồn thì là mọi dòng của nguồn.
    View { view: String },
    Sql {
        sql: String,
        /// Hỏi thẳng CSDL của nguồn này.
        #[ts(optional)]
        source: Option<String>,
    },
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct RunDatasetQuery {
    id: String,
    doc: Option<DatasetDoc>,
    what: DatasetWhat,
    #[serde(default)]
    #[ts(type = "Array<unknown>")]
    params: Vec<Value>,
    environment: Option<String>,
    job: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct DatasetAnswer {
    result: String,
    columns: Vec<Column>,
    /// Số dòng đã có.
    rows: f64,
    done: bool,
    page: Vec<TableRow>,
    elapsed_ms: f64,
}

async fn query(ctx: Ctx, params: RunDatasetQuery) -> Result<DatasetAnswer, ApiError> {
    let started = Instant::now();
    let doc = ctx.dataset(&params.id, params.doc).await?;
    let typed = match params.what {
        DatasetWhat::View { view } => s1post_dataset::view_sql(&doc, &view)?,
        DatasetWhat::Sql { sql, source: None } => sql,
        DatasetWhat::Sql { .. } => {
            return Err(ApiError::refused(
                "nguồn này là file, không có CSDL để hỏi thẳng",
            ));
        }
    };
    let scopes = ctx.sql_variables(params.environment).await?;
    let values: Vec<Cell> = params
        .params
        .iter()
        .map(|one| param(&scopes, one))
        .collect();
    let variable = |name: &str| resolved(&scopes, name);
    let bound = sql::bind(&typed, &values, &variable, Dialect::Sqlite)?;
    let statement = Statement {
        doc,
        bound,
        typed,
        root: ctx.space()?.root.clone(),
        trusted: ctx.trusted_files()?,
    };
    let result = new_id();
    let job = params.job;
    let stop = ctx.app.datasets().begin(&job);
    let store = ctx.app.datasets().results();
    let kept = Kept::new(statement.clone());
    lock(&ctx.app.datasets().kept).insert(result.clone(), Arc::new(kept));
    let (answer, first) = oneshot::channel();
    let background = Background {
        ctx: ctx.clone(),
        statement,
        store,
        result: result.clone(),
        job,
        stop,
    };
    tokio::task::spawn_blocking(move || background.run(answer));
    let first = first
        .await
        .map_err(|_| ApiError::internal("câu dừng bất ngờ"));
    let (rows, done) = match first.and_then(|first| first.map_err(ApiError::from)) {
        Ok(first) => first,
        Err(error) => {
            super::results::forget(&ctx, &result);
            return Err(error);
        }
    };
    let store = ctx.app.datasets().results();
    let db = store.path(&result);
    let page =
        tokio::task::spawn_blocking(move || s1post_dataset::page(&db, 0, FIRST_PAGE, None, ""))
            .await??;
    Ok(DatasetAnswer {
        result,
        page: page
            .page
            .iter()
            .map(|(index, cells)| cells_of(*index, &page.columns, cells))
            .collect(),
        columns: page.columns,
        rows: rows as f64,
        done,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

struct Background {
    ctx: Ctx,
    statement: Statement,
    store: ResultStore,
    result: String,
    job: String,
    stop: Arc<AtomicBool>,
}

/// Câu trả lời đầu tiên: số dòng đã có và đã xong chưa.
type First = Result<(u64, bool), Trouble>;

impl Background {
    fn run(self, answer: oneshot::Sender<First>) {
        let answer = std::cell::RefCell::new(Some(answer));
        let cache = self.ctx.dataset_cache();
        let mut told = Instant::now();
        let seen = |rows: u64| {
            if rows < FIRST_PAGE {
                return;
            }
            if let Some(answer) = answer.borrow_mut().take() {
                let _ = answer.send(Ok((rows, false)));
            } else if told.elapsed() >= Duration::from_millis(100) {
                told = Instant::now();
                self.tell(rows, false, None);
            }
        };
        let ran = self
            .store
            .create(&self.result, MOST_KEPT, Box::new(seen))
            .and_then(|mut writer| {
                let mut loading = Instant::now();
                self.statement.run(
                    &cache,
                    &self.stop,
                    &mut writer,
                    &mut |source, done, total| {
                        if loading.elapsed() >= Duration::from_millis(100) {
                            loading = Instant::now();
                            self.ctx.emit(AppEvent::DataProgress {
                                job: self.job.clone(),
                                source: source.to_owned(),
                                done: done as f64,
                                total: total as f64,
                            });
                        }
                    },
                )?;
                writer.finish()
            });
        self.ctx.app.datasets().finish(&self.job);
        let first = answer.borrow_mut().take();
        match (first, ran) {
            (Some(first), ran) => {
                let _ = first.send(ran.map(|(rows, _)| (rows, true)));
            }
            (None, Ok((rows, _))) => self.tell(rows, true, None),
            (None, Err(trouble)) => {
                let rows = s1post_dataset::shape(&self.store.path(&self.result))
                    .map_or(0, |(_, rows)| rows);
                self.tell(rows, true, Some(trouble.into()));
            }
        }
    }

    fn tell(&self, rows: u64, done: bool, trouble: Option<DatasetTrouble>) {
        self.ctx.emit(AppEvent::QueryProgress {
            job: self.job.clone(),
            rows: rows as f64,
            done,
            trouble,
        });
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct CheckDatasetSql {
    id: String,
    doc: Option<DatasetDoc>,
    sql: String,
    environment: Option<String>,
}

/// Lỗi của câu đang gõ. Nguồn nào chưa nạp thì thôi, gõ chữ không được làm app đi đọc file lớn.
async fn check(ctx: Ctx, params: CheckDatasetSql) -> Result<Option<DatasetTrouble>, ApiError> {
    if params.sql.trim().is_empty() {
        return Ok(None);
    }
    let doc = ctx.dataset(&params.id, params.doc).await?;
    let scopes = ctx.sql_variables(params.environment).await?;
    let typed = params.sql;
    let wanted = match sql::placeholders(&typed, Dialect::Sqlite) {
        Ok(wanted) => wanted,
        Err(trouble) => return Ok(Some(trouble.into())),
    };
    let variable = |name: &str| resolved(&scopes, name);
    let bound = match sql::bind(
        &typed,
        &vec![Cell::Null; wanted],
        &variable,
        Dialect::Sqlite,
    ) {
        Ok(bound) => bound,
        Err(trouble) => return Ok(Some(trouble.into())),
    };
    let statement = Statement {
        doc,
        bound,
        typed,
        root: ctx.space()?.root.clone(),
        trusted: ctx.trusted_files()?,
    };
    let cache = ctx.dataset_cache();
    let checked = tokio::task::spawn_blocking(move || {
        let outside = |file: &Path| statement.trusted.allows(file);
        let query = statement.query(&outside);
        let names = statement.doc.sources.iter().map(|one| one.name.as_str());
        let loaded = sql::mentioned(&statement.bound.sql, names)
            .into_iter()
            .all(|at| {
                let source = &statement.doc.sources[at];
                let file = query.files.open(&source.path);
                file.is_ok_and(|file| cache.cached(&file, &source.read).is_some())
            });
        if !loaded {
            return None;
        }
        s1post_dataset::check(&cache, &query, &Arc::default()).err()
    })
    .await?;
    Ok(checked.map(DatasetTrouble::from))
}

#[derive(Deserialize, Serialize, TS)]
struct DatasetSql {
    sql: String,
}

async fn format(_: Ctx, params: DatasetSql) -> Result<DatasetSql, ApiError> {
    Ok(DatasetSql {
        sql: sql::format(&params.sql),
    })
}

#[derive(Deserialize, TS)]
struct CancelDatasetJob {
    job: String,
}

async fn cancel(ctx: Ctx, params: CancelDatasetJob) -> Result<(), ApiError> {
    ctx.app.datasets().cancel(&params.job);
    Ok(())
}
