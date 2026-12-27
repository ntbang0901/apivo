//! Collection đã đổi ra sao so với lúc người dùng chọn request.

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;

use super::{config, run::MonitorId, view::found};
use crate::{ApiError, ctx::Ctx};

#[derive(Serialize, TS)]
pub(super) struct ChangedRequest {
    id: String,
    /// Rỗng khi request đã xóa và không còn trong thùng rác.
    name: String,
    method: String,
    /// Tên collection, rồi tới các folder.
    path: Vec<String>,
}

/// Collection đã khác đi thế nào so với lúc người dùng chốt danh sách request.
#[derive(Default, Serialize, TS)]
pub(super) struct MonitorChanges {
    /// Request mới, monitor chưa chạy.
    added: Vec<ChangedRequest>,
    /// Request không còn nữa.
    removed: Vec<ChangedRequest>,
}

pub(super) async fn changes(ctx: Ctx, params: MonitorId) -> Result<MonitorChanges, ApiError> {
    let doc = found(&ctx, &params.id).await?.doc;
    if doc.known.is_empty() {
        return Ok(MonitorChanges::default());
    }
    let (added, gone) = ctx
        .files(move |files| {
            let added = config::requests_of(files, &config::scope_of(files, &doc.targets))
                .into_iter()
                .filter(|request| !doc.known.contains(&request.id))
                .map(|request| ChangedRequest {
                    id: request.id,
                    name: request.name,
                    method: request.method,
                    path: request.path,
                })
                .collect();
            let gone: Vec<String> = doc
                .known
                .iter()
                .filter(|id| files.get(id).is_err())
                .cloned()
                .collect();
            Ok((added, gone))
        })
        .await?;
    let trashed: HashMap<String, String> = ctx
        .db()
        .trash()?
        .into_iter()
        .filter_map(|entry| Some((entry.origin.get("item")?.as_str()?.to_owned(), entry.name)))
        .collect();
    let removed = gone
        .into_iter()
        .map(|id| ChangedRequest {
            name: trashed.get(&id).cloned().unwrap_or_default(),
            id,
            method: String::new(),
            path: vec![],
        })
        .collect();
    Ok(MonitorChanges { added, removed })
}
