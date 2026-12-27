//! Sửa dataset bằng chữ YAML, đổi tên nguồn, và kể xem một phần đang được dùng ở đâu.

use std::fs;

use s1post_dataset::sql;
use s1post_store::{DatasetDoc, Doc, Kind, StoreError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, domain::scan::refuse_new_secrets, route::Route};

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
    let id = params.id.clone();
    let (path, old) = ctx
        .files(move |files| {
            let path = &files.get(&id)?.path;
            let old = fs::read_to_string(path).unwrap_or_default();
            let inside = path.strip_prefix(files.root()).unwrap_or(path);
            let parts: Vec<_> = inside.iter().map(|part| part.to_string_lossy()).collect();
            Ok((parts.join("/"), old))
        })
        .await?;
    refuse_new_secrets(&ctx, Kind::Dataset, &path, &old, &params.text).await?;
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
    s1post_dataset::rename_source(&mut doc, &params.source, &name).map_err(ApiError::invalid)?;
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
    /// Các cách chạy đã lưu lấy dữ liệu từ đúng phần này, dạng `collection / cách chạy`.
    runs: Vec<String>,
}

async fn usage(ctx: Ctx, params: ReadDatasetUsage) -> Result<DatasetUsage, ApiError> {
    let doc = ctx.dataset(&params.id, params.doc).await?;
    let part = params.part.as_deref();
    let source = part.and_then(|part| doc.sources.iter().find(|source| source.id == part));
    let view = part.and_then(|part| doc.views.iter().find(|view| view.id == part));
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
    let names: Vec<String> = match (source, view) {
        (Some(source), _) => vec![source.id.clone(), source.name.clone()],
        (None, Some(view)) => vec![view.id.clone(), view.name.clone()],
        (None, None) => vec![],
    };
    let dataset = params.id;
    let runs = ctx
        .files(move |files| {
            let mut runs = vec![];
            for id in files.collections() {
                let entry = files.get(id)?;
                let Doc::Collection(collection) = entry.doc.as_ref() else {
                    continue;
                };
                let using = collection.runs.iter().filter(|run| {
                    run.rows.as_ref().is_some_and(|rows| {
                        rows.dataset == dataset && (names.is_empty() || names.contains(&rows.view))
                    })
                });
                runs.extend(using.map(|run| format!("{} / {}", collection.name, run.name)));
            }
            Ok(runs)
        })
        .await?;
    Ok(DatasetUsage { views, runs })
}
