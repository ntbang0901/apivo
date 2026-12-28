//! View của dataset làm dữ liệu cho một lần chạy collection.

use std::{path::Path, sync::Arc};

use s1post_core::{Variable, value_in_request};
use s1post_dataset::{Files, Known, RowsOf, view_rows};
use s1post_runner::{Beyond, Redactor, Rows};
use s1post_store::{DatasetDoc, RunRows};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ErrorCode, ctx::Ctx, route::Route};

/// Số dòng cho xem trước ở màn hình cấu hình.
const SHOWN: u32 = 5;

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("dataset.preview", preview)]
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct PreviewRunRows {
    from: RunRows,
    /// Bản đang sửa của dataset. Thiếu thì đọc file.
    doc: Option<DatasetDoc>,
    environment: Option<String>,
}

#[derive(Serialize, TS)]
struct RunRowsPreview {
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    total: u32,
}

/// Đúng những dòng một lần chạy sẽ nhận, kể cả câu báo khi view không cho dòng nào. Bí mật bị che, như
/// ở kết quả của lần chạy.
async fn preview(ctx: Ctx, params: PreviewRunRows) -> Result<RunRowsPreview, ApiError> {
    let mut secrets = Redactor::new();
    secrets.learn(&ctx.sql_variables(params.environment.clone()).await?);
    let rows = run_rows(&ctx, &params.from, params.doc, params.environment).await?;
    let total = rows.len();
    let mut columns = vec![];
    let mut shown = vec![];
    for at in 0..total.min(SHOWN) {
        let row = rows.at(at, Beyond::Last).map_err(ApiError::refused)?;
        if at == 0 {
            columns = row.values.iter().map(|cell| cell.key.clone()).collect();
        }
        let text = |cell: &Variable| secrets.known(&value_in_request(&cell.value)).into_owned();
        shown.push(row.values.iter().map(text).collect());
    }
    Ok(RunRowsPreview {
        columns,
        rows: shown,
        total,
    })
}

/// Chạy view một lần trước khi bắt đầu, để biết ngay có bao nhiêu dòng.
pub(crate) async fn run_rows(
    ctx: &Ctx,
    from: &RunRows,
    draft: Option<DatasetDoc>,
    environment: Option<String>,
) -> Result<Rows, ApiError> {
    let doc = ctx
        .dataset(&from.dataset, draft)
        .await
        .map_err(|error| match error.code {
            ErrorCode::NotFound => {
                ApiError::refused("the dataset chosen for this run no longer exists")
            }
            _ => error,
        })?;
    let scopes = ctx.sql_variables(environment).await?;
    let root = ctx.space()?.root.clone();
    let trusted = ctx.trusted_files()?;
    let cache = ctx.dataset_cache();
    let store = ctx.app.datasets().results();
    let (view, params) = (from.view.clone(), from.params.clone());
    let rows = tokio::task::spawn_blocking(move || {
        let outside = |file: &Path| trusted.allows(file);
        let files = Files {
            root: &root,
            outside: &outside,
        };
        let wanted = RowsOf {
            dataset: &doc,
            view: &view,
            params: &params,
        };
        let known = Known::new(&scopes);
        view_rows(&cache, files, &wanted, &known, store, &Arc::default())
    })
    .await??;
    Ok(Rows::Read(Arc::new(rows)))
}
