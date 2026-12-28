//! Datasets: peek at files, load, query with SQL and page through results. The computation lives in
//! `s1post-dataset`; this only connects it to the workspace and UI.

mod edit;
mod generate;
mod look;
mod query;
mod results;
mod rows;
mod script;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::AtomicBool},
};

use s1post_dataset::{Cache, ResultStore, Trouble, TroubleKind};
use s1post_store::{DatasetDoc, Doc, StoreError};
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route, space::lock};

pub(crate) use look::Trusted;
pub(crate) use rows::run_rows;
pub(crate) use script::{dataset_names, datasets_through, script_datasets};

/// A query running longer than this many seconds is stopped.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = look::routes();
    routes.extend(query::routes());
    routes.extend(results::routes());
    routes.extend(edit::routes());
    routes.extend(generate::routes());
    routes.extend(rows::routes());
    routes
}

/// What the app keeps for datasets outside the workspace: caches, results and running jobs.
pub(crate) struct Datasets {
    dir: PathBuf,
    /// One store for the whole app, since it also holds results that exist only in memory.
    results: ResultStore,
    /// Cancellable jobs, by the ID the UI gives.
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// The query of each result, to export all rows even when the shown result is cut.
    kept: Mutex<HashMap<String, Arc<results::Kept>>>,
}

impl Datasets {
    pub fn new(data_dir: &Path) -> Self {
        let dir = data_dir.join("datasets");
        Self {
            results: ResultStore::new(dir.join("results")),
            dir,
            jobs: Mutex::default(),
            kept: Mutex::default(),
        }
    }

    /// Removes what the previous launch left. Only the app may call it: background runs open the
    /// same directory while the app may be showing those results.
    pub fn sweep(&self) {
        self.results.clear();
        let _ = std::fs::remove_dir_all(self.dropped());
    }

    pub fn cache(&self, limit_gb: u16) -> Cache {
        Cache::new(&self.dir, u64::from(limit_gb) << 30)
    }

    /// Where files dropped on the window are kept.
    pub fn dropped(&self) -> PathBuf {
        self.dir.join("dropped")
    }

    pub fn results(&self) -> ResultStore {
        self.results.clone()
    }

    pub fn begin(&self, job: &str) -> Arc<AtomicBool> {
        let stop = Arc::new(AtomicBool::new(false));
        lock(&self.jobs).insert(job.to_owned(), stop.clone());
        stop
    }

    pub fn finish(&self, job: &str) {
        lock(&self.jobs).remove(job);
    }

    fn cancel(&self, job: &str) {
        if let Some(stop) = lock(&self.jobs).remove(job) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

impl Ctx {
    pub(crate) fn dataset_cache(&self) -> Cache {
        self.app
            .datasets()
            .cache(self.app.settings().datasets.cache_gb)
    }

    /// The unsaved version if any, otherwise the file's.
    async fn dataset(&self, id: &str, draft: Option<DatasetDoc>) -> Result<DatasetDoc, ApiError> {
        if let Some(draft) = draft {
            return Ok(draft);
        }
        let id = id.to_owned();
        self.files(move |files| {
            let entry = files.get(&id)?;
            if let Some(problem) = &entry.problem {
                return Err(StoreError::Broken(problem.message.clone()));
            }
            match entry.doc.as_ref() {
                Doc::Dataset(doc) => Ok(doc.as_ref().clone()),
                _ => Err(StoreError::Refused("this item is not a dataset".into())),
            }
        })
        .await
    }
}

/// Why a query or source cannot be used, with the position in the query.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DatasetTrouble {
    kind: TroubleKind,
    message: String,
    /// Characters from the start of the query.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    at: Option<u32>,
}

impl From<Trouble> for DatasetTrouble {
    fn from(trouble: Trouble) -> Self {
        Self {
            kind: trouble.kind,
            message: trouble.message,
            at: trouble.at.and_then(|at| u32::try_from(at).ok()),
        }
    }
}

impl From<Trouble> for ApiError {
    fn from(trouble: Trouble) -> Self {
        let detail: Value = json!({ "trouble": DatasetTrouble::from(trouble.clone()) });
        let error = match trouble.kind {
            TroubleKind::Missing => Self::not_found(trouble.message),
            _ => Self::refused(trouble.message),
        };
        Self {
            detail: Some(detail),
            ..error
        }
    }
}
