//! Các response còn giữ trong bộ nhớ, để giao diện đọc body mà không phải chép cả body qua JSON.

use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex},
};

use bytes::Bytes;
use s1post_runner::ItemReport;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    request::report::{ContentKind, mime},
    text::pretty,
};
use crate::{ApiError, Blob, ctx::Ctx, route::Route, space::lock};

/// Tổng dung lượng body được giữ. Vượt quá thì bỏ response cũ nhất.
const BUDGET: usize = 512 * 1024 * 1024;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("response.text", text),
        Route::new("response.save", save),
    ]
}

/// Một response đã nhận xong.
#[derive(Clone, Debug)]
pub(crate) struct StoredResponse {
    pub mime: String,
    pub kind: ContentKind,
    pub body: Bytes,
}

impl StoredResponse {
    pub fn blob(&self) -> Blob {
        Blob {
            mime: self.mime.clone(),
            bytes: self.body.clone(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Responses(Mutex<Recent>);

#[derive(Default)]
struct Recent {
    items: HashMap<String, Arc<StoredResponse>>,
    /// Cũ đứng trước.
    order: VecDeque<String>,
    bytes: usize,
}

impl Responses {
    pub fn add(&self, id: &str, item: &ItemReport) {
        if let Some(exchange) = item.exchange() {
            let response = exchange.response();
            let mime = mime(&response.headers);
            self.put(
                id,
                StoredResponse {
                    kind: ContentKind::guess(&mime, &response.body),
                    mime,
                    body: response.body.clone(),
                },
            );
        }
    }

    pub fn put(&self, id: &str, response: StoredResponse) {
        let mut recent = lock(&self.0);
        recent.bytes += response.body.len();
        recent.items.insert(id.to_owned(), Arc::new(response));
        recent.order.push_back(id.to_owned());
        // Response vừa nhận luôn được giữ, dù một mình nó đã vượt mức.
        while recent.bytes > BUDGET && recent.order.len() > 1 {
            let oldest = recent.order.pop_front().unwrap_or_default();
            if let Some(old) = recent.items.remove(&oldest) {
                recent.bytes -= old.body.len();
            }
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<StoredResponse>> {
        lock(&self.0).items.get(id).cloned()
    }
}

impl Ctx {
    pub(crate) fn response(&self, id: &str) -> Result<Arc<StoredResponse>, ApiError> {
        self.app.responses().get(id).ok_or_else(|| {
            ApiError::not_found("response này không còn trong bộ nhớ; hãy gửi lại request")
        })
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadResponse {
    id: String,
    /// Phần thụt vào của mỗi cấp. Có thì trả về bản đã làm đẹp, nếu đọc được nội dung.
    indent: Option<String>,
}

#[derive(Serialize, TS)]
struct ResponseText {
    /// `null` khi nội dung không phải là chữ.
    text: Option<String>,
    kind: ContentKind,
    /// `text` là bản đã làm đẹp.
    pretty: bool,
}

async fn text(ctx: Ctx, params: ReadResponse) -> Result<ResponseText, ApiError> {
    let response = ctx.response(&params.id)?;
    let read = move || {
        let kind = response.kind;
        let raw = std::str::from_utf8(&response.body).ok();
        let laid_out = raw
            .zip(params.indent)
            .and_then(|(raw, indent)| pretty(raw, kind, &indent)?.ok());
        ResponseText {
            pretty: laid_out.is_some(),
            text: laid_out.or_else(|| raw.map(str::to_owned)),
            kind,
        }
    };
    Ok(tokio::task::spawn_blocking(read).await?)
}

#[derive(Deserialize, TS)]
struct SaveResponse {
    id: String,
    path: PathBuf,
}

async fn save(ctx: Ctx, params: SaveResponse) -> Result<(), ApiError> {
    let response = ctx.response(&params.id)?;
    tokio::fs::write(&params.path, &response.body)
        .await
        .map_err(|error| {
            ApiError::refused(format!("không ghi được {}: {error}", params.path.display()))
        })
}
