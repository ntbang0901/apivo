//! Files whose content sits in the request, as when a collection was imported with files.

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
    /// Base64. Non-base64 is written as is, since sending does the same.
    content: String,
}

async fn save(_: Ctx, params: SaveEmbedded) -> Result<(), ApiError> {
    let SaveEmbedded { path, content } = params;
    let bytes = decode_base64(&content).unwrap_or_else(|| content.into_bytes());
    tokio::fs::write(&path, bytes)
        .await
        .map_err(|error| ApiError::refused(format!("could not write {}: {error}", path.display())))
}
