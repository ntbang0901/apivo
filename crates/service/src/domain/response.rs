//! Các response còn giữ trong bộ nhớ, để giao diện đọc body mà không phải chép cả body qua JSON.

pub(crate) mod cache;
pub(crate) mod kind;
pub(crate) mod listing;
mod read;
mod save;
mod view;

pub(crate) use view::head_text;

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
};

use bytes::Bytes;
use s1post_inspect::charset::decode;
use s1post_runner::ItemReport;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use self::{
    cache::Cache,
    kind::{ContentKind, media},
    view::{View, ViewOf},
};
use super::{
    request::{report::mime, stream::Live},
    text::pretty,
};
use crate::{ApiError, Blob, blob::UNTRUSTED, ctx::Ctx, route::Route, space::lock};

/// Tổng dung lượng body được giữ. Vượt quá thì bỏ response cũ nhất.
const BUDGET: usize = 512 * 1024 * 1024;

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![Route::new("response.text", text)];
    routes.extend(read::routes());
    routes.extend(listing::routes());
    routes.extend(save::routes());
    routes
}

/// Một response đã nhận xong.
#[derive(Clone, Debug, Default)]
pub(crate) struct StoredResponse {
    pub mime: String,
    pub kind: ContentKind,
    pub body: Bytes,
    /// Mỗi sự kiện SSE về sau header bao nhiêu mili giây. Rỗng khi không biết.
    pub arrivals: Arc<[u32]>,
}

impl StoredResponse {
    fn blob(&self) -> Blob {
        // Ảnh mà server khai là file chung chung thì trình duyệt không chịu vẽ.
        let real = media(&self.body).filter(|(kind, _)| *kind == self.kind);
        let mime = match real {
            Some((_, mime)) if !self.mime.starts_with("image/") => mime.to_owned(),
            _ => self.mime.clone(),
        };
        Blob {
            mime,
            bytes: self.body.clone(),
            policy: UNTRUSTED,
        }
    }

    /// Trang HTML đã đổi sang UTF-8. Bộ mã người dùng chọn phải thắng lời khai trong trang.
    fn page(&self, charset: &str) -> Option<Blob> {
        Some(Blob {
            mime: "text/html; charset=utf-8".into(),
            bytes: decode(&self.body, charset)?.text.into(),
            policy: UNTRUSTED,
        })
    }

    fn picture(&self) -> Blob {
        Blob {
            mime: "image/svg+xml".into(),
            bytes: self.body.clone(),
            policy: UNTRUSTED,
        }
    }
}

#[derive(Default)]
pub(crate) struct Responses {
    recent: Mutex<Recent>,
    views: Cache<ViewOf, View>,
    /// Response còn đang về, theo tên.
    live: Mutex<HashMap<String, Arc<Live>>>,
}

#[derive(Default)]
struct Recent {
    items: HashMap<String, Arc<StoredResponse>>,
    /// Cũ đứng trước.
    order: VecDeque<String>,
    bytes: usize,
}

pub(crate) struct Arriving<'a> {
    responses: &'a Responses,
    id: String,
}

impl Drop for Arriving<'_> {
    fn drop(&mut self) {
        lock(&self.responses.live).remove(&self.id);
    }
}

impl Responses {
    /// Thả ra là thôi coi response này còn đang về. Bản trọn phải được giữ trước đó, để không lúc nào
    /// response biến mất.
    pub fn begin(&self, live: Arc<Live>) -> Arriving<'_> {
        let id = live.id.clone();
        lock(&self.live).insert(id.clone(), live);
        Arriving {
            responses: self,
            id,
        }
    }

    pub fn live(&self, id: &str) -> Option<Arc<Live>> {
        lock(&self.live).get(id).cloned()
    }

    pub fn sending(&self, send: &str) -> Option<Arc<Live>> {
        lock(&self.live)
            .values()
            .find(|live| live.send == send)
            .cloned()
    }

    pub fn add(&self, id: &str, item: &ItemReport, arrivals: &[u32]) {
        if let Some(exchange) = item.exchange() {
            let response = exchange.response();
            let mime = mime(&response.headers);
            self.put(
                id,
                StoredResponse {
                    kind: ContentKind::guess(&mime, &response.body),
                    mime,
                    body: response.body.clone(),
                    arrivals: arrivals.into(),
                },
            );
        }
    }

    pub fn put(&self, id: &str, response: StoredResponse) {
        let mut recent = lock(&self.recent);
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

    /// Nội dung có tên như `response/<id>`, `response/<id>/page/<bộ mã>` hoặc `response/<id>/svg`.
    pub fn blob(&self, name: &str) -> Option<Blob> {
        let (id, form) = name
            .strip_prefix("response/")
            .map(|name| name.split_once('/').unwrap_or((name, "")))?;
        let response = self.get(id)?;
        match form {
            "" => Some(response.blob()),
            "svg" => Some(response.picture()),
            form => response.page(form.strip_prefix("page/")?),
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<StoredResponse>> {
        lock(&self.recent).items.get(id).cloned()
    }
}

impl Ctx {
    pub(crate) fn response(&self, id: &str) -> Result<Arc<StoredResponse>, ApiError> {
        self.app.responses().get(id).ok_or_else(|| {
            ApiError::not_found("this response is no longer in memory; send the request again")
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
