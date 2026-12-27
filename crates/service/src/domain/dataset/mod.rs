//! Dataset: đọc thử file, nạp, hỏi bằng SQL và đọc kết quả theo trang. Phần tính toán nằm ở
//! `s1post-dataset`; ở đây chỉ nối nó với workspace và giao diện.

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

/// Một câu chạy quá chừng này giây thì bị dừng.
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

/// Những gì app giữ cho dataset ngoài workspace: bản đệm, kết quả và việc đang chạy.
pub(crate) struct Datasets {
    dir: PathBuf,
    /// Một kho cho cả app, vì nó còn giữ các kết quả chỉ nằm trong bộ nhớ.
    results: ResultStore,
    /// Việc hủy được, theo ID do giao diện đặt.
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Câu đã chạy của từng kết quả, để xuất đủ cả khi kết quả trên màn hình bị cắt.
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

    /// Bỏ những gì lần mở trước để lại. Chỉ app được gọi: lượt chạy nền mở cùng thư mục này khi app
    /// có thể đang hiện các kết quả đó.
    pub fn sweep(&self) {
        self.results.clear();
        let _ = std::fs::remove_dir_all(self.dropped());
    }

    pub fn cache(&self, limit_gb: u16) -> Cache {
        Cache::new(&self.dir, u64::from(limit_gb) << 30)
    }

    /// Nơi giữ tạm file được thả vào cửa sổ.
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

    /// Bản đang sửa nếu có, không thì bản trong file.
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
                _ => Err(StoreError::Refused("phần tử này không phải dataset".into())),
            }
        })
        .await
    }
}

/// Vì sao một câu hay một nguồn không dùng được, kèm chỗ sai trong câu.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DatasetTrouble {
    kind: TroubleKind,
    message: String,
    /// Số ký tự từ đầu câu.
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
