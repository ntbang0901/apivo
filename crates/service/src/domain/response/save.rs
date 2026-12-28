//! Saves a response to a file.

use std::path::PathBuf;

use serde::Deserialize;
use ts_rs::TS;

use super::view::ViewOf;
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("response.save", save)]
}

/// Without `view` and `text` writes the body byte for byte.
#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SaveResponse {
    id: String,
    path: PathBuf,
    /// Writes this view's text as UTF-8.
    view: Option<ViewOf>,
    /// Writes this text instead of the body.
    text: Option<String>,
    /// What precedes the body: status line and headers.
    head: Option<String>,
}

async fn save(ctx: Ctx, params: SaveResponse) -> Result<(), ApiError> {
    let SaveResponse {
        id,
        path,
        view,
        text,
        head,
    } = params;
    let write = move || {
        let mut parts: Vec<Vec<u8>> = head.map(String::into_bytes).into_iter().collect();
        let failed =
            |error| ApiError::refused(format!("could not write {}: {error}", path.display()));
        let mut write = |body: &[u8]| {
            if parts.is_empty() {
                return std::fs::write(&path, body).map_err(failed);
            }
            parts.push(body.to_vec());
            std::fs::write(&path, parts.concat()).map_err(failed)
        };
        match (text, view) {
            (Some(text), _) => write(text.as_bytes()),
            (None, Some(view)) => write(ctx.view(view)?.text.as_bytes()),
            (None, None) => write(&ctx.response(&id)?.body),
        }
    };
    tokio::task::spawn_blocking(write).await?
}
