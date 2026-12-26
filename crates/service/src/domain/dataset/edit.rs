//! Sửa dataset bằng chữ YAML, đổi tên nguồn, và kể xem một phần đang được dùng ở đâu.

use std::fs;

use s1post_dataset::sql;
use s1post_store::{DatasetDoc, Kind, StoreError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("dataset.text", text),
        Route::new("dataset.saveText", save_text),
        Route::new("dataset.renameSource", rename_source),
        Route::new("dataset.usage", usage),
    ]
}

#[derive(Deserialize, TS)]
struct ReadDatasetText {
    id: String,
}

#[derive(Serialize, TS)]
struct DatasetText {
    text: String,
    revision: String,
}

async fn text(ctx: Ctx, params: ReadDatasetText) -> Result<DatasetText, ApiError> {
    ctx.files(move |files| {
        files.reload()?;
        let entry = files.get(&params.id)?;
        if entry.kind != Kind::Dataset {
            return Err(StoreError::Refused("phần tử này không phải dataset".into()));
        }
        let text = fs::read_to_string(&entry.path).map_err(|source| StoreError::Io {
            path: entry.path.clone(),
            source,
        })?;
        Ok(DatasetText {
            text,
            revision: entry.revision.clone(),
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct SaveDatasetText {
    id: String,
    text: String,
    revision: String,
}

#[derive(Serialize, TS)]
struct DatasetTextSaved {
    revision: String,
}

async fn save_text(ctx: Ctx, params: SaveDatasetText) -> Result<DatasetTextSaved, ApiError> {
    ctx.files(move |files| {
        let revision = files.save_dataset_text(&params.id, &params.text, &params.revision)?;
        Ok(DatasetTextSaved { revision })
    })
    .await
}

#[derive(Deserialize, TS)]
struct RenameDatasetSource {
    doc: DatasetDoc,
    source: String,
    name: String,
}

/// Đổi tên nguồn trong bản nháp, sửa luôn tên bảng trong các view. Chưa ghi gì.
async fn rename_source(_: Ctx, params: RenameDatasetSource) -> Result<DatasetDoc, ApiError> {
    let mut doc = params.doc;
    let name = params.name.trim().to_owned();
    let source = doc
        .sources
        .iter_mut()
        .find(|source| source.id == params.source)
        .ok_or_else(|| ApiError::not_found("dataset không còn nguồn này"))?;
    let old = std::mem::replace(&mut source.name, name.clone());
    if let Some(problem) = doc.name_clash() {
        return Err(ApiError::invalid(problem));
    }
    for view in &mut doc.views {
        view.query = sql::rename(&view.query, &old, &name);
    }
    Ok(doc)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadDatasetUsage {
    id: String,
    doc: Option<DatasetDoc>,
    /// ID của một nguồn hoặc một view; bỏ trống là cả dataset.
    part: Option<String>,
}

#[derive(Serialize, TS)]
struct DatasetUsage {
    /// Tên các view đang đọc nguồn này.
    views: Vec<String>,
}

async fn usage(ctx: Ctx, params: ReadDatasetUsage) -> Result<DatasetUsage, ApiError> {
    let doc = ctx.dataset(&params.id, params.doc).await?;
    let source = params
        .part
        .as_deref()
        .and_then(|part| doc.sources.iter().find(|source| source.id == part));
    let views = match source {
        Some(source) => doc
            .views
            .iter()
            .filter(|view| {
                !sql::mentioned(&view.query, [source.name.as_str()].into_iter()).is_empty()
            })
            .map(|view| view.name.clone())
            .collect(),
        None => vec![],
    };
    Ok(DatasetUsage { views })
}
