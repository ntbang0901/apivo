//! File mà nội dung nằm ngay trong request, như khi collection được nhập kèm luôn file.

use std::path::PathBuf;

use s1post_runner::decode_base64;
use serde::Deserialize;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("request.saveFile", save)]
}

#[derive(Deserialize, TS)]
struct SaveEmbedded {
    path: PathBuf,
    /// Dạng base64. Không phải base64 thì ghi nguyên chữ, vì lúc gửi cũng vậy.
    content: String,
}

async fn save(_: Ctx, params: SaveEmbedded) -> Result<(), ApiError> {
    let SaveEmbedded { path, content } = params;
    let bytes = decode_base64(&content).unwrap_or_else(|| content.into_bytes());
    tokio::fs::write(&path, bytes)
        .await
        .map_err(|error| ApiError::refused(format!("could not write {}: {error}", path.display())))
}
