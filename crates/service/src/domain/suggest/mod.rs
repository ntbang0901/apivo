//! Gợi ý địa chỉ đã dùng khi người dùng gõ vào ô địa chỉ.

mod address;
mod candidates;

use s1post_local::fold;
use s1post_store::{Doc, Kind, RequestDoc, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::history;
use crate::{ApiError, ctx::Ctx, route::Route};
use address::{full_url, readable, without_scheme};
use candidates::Candidates;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("suggest.urls", urls),
        Route::new("suggest.request", request),
    ]
}

const MOST: usize = 50;
/// Số địa chỉ mới gửi được xem xét, để gõ hai chữ khớp cả lịch sử dài cũng không phải chờ.
const LOOKED_AT: u32 = 500;

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SuggestUrls {
    text: String,
    limit: usize,
    /// Loại của mục đang mở: địa chỉ HTTP không dùng được cho WebSocket. Trống là request HTTP.
    kind: Option<Kind>,
    /// ID của mục đang mở, để không gợi ý chính nó.
    except: Option<String>,
}

#[derive(Debug, Serialize, TS)]
struct UrlSuggestion {
    /// Trống khi mục không có method.
    method: String,
    /// Địa chỉ để hiện, đã che những giá trị giống bí mật.
    url: String,
    source: UrlSource,
}

/// Nơi lấy ra cả request khi người dùng chọn.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
enum UrlSource {
    History {
        id: i64,
        at: i64,
    },
    Item {
        id: String,
        /// Tên từ collection xuống tới request.
        path: Vec<String>,
    },
}

async fn urls(ctx: Ctx, params: SuggestUrls) -> Result<Vec<UrlSuggestion>, ApiError> {
    let wanted = fold(&readable(without_scheme(params.text.trim())));
    if wanted.is_empty() {
        return Ok(vec![]);
    }
    let except = params.except;
    let kind = params.kind.unwrap_or(Kind::Request);
    let worker = ctx.clone();
    let space = ctx.space()?.id.clone();
    let text = wanted.clone();
    let sent = tokio::task::spawn_blocking(move || {
        // Lịch sử chỉ có những lần gửi HTTP.
        if kind != Kind::Request {
            return Ok(vec![]);
        }
        worker.db().sent_addresses(&space, &text, LOOKED_AT)
    });
    let (text, open) = (wanted.clone(), except.clone());
    let saved = ctx.files(move |files| saved_items(files, kind, &text, open.as_deref()));
    let (sent, saved) = tokio::try_join!(async { Ok::<_, ApiError>(sent.await??) }, saved)?;

    let mut found = Candidates::new(&wanted);
    // Mục trong workspace đứng trước: có tên để nhận ra, và lần gửi của nó được cộng vào sau.
    for saved in saved {
        found.add_saved(saved);
    }
    for sent in sent {
        if except.is_none() || sent.item != except {
            found.add_sent(sent);
        }
    }
    Ok(found.best(params.limit.min(MOST)))
}

struct Saved {
    id: String,
    method: String,
    url: String,
    path: Vec<String>,
}

fn saved_items(
    files: &mut Workspace,
    kind: Kind,
    wanted: &str,
    except: Option<&str>,
) -> Result<Vec<Saved>, StoreError> {
    let mut found = vec![];
    let mut waiting: Vec<String> = files.collections().to_vec();
    while let Some(id) = waiting.pop() {
        let Ok(entry) = files.get(&id) else {
            continue;
        };
        waiting.extend(entry.children.iter().cloned());
        let Some(common) = entry.doc.common().filter(|_| entry.kind == kind) else {
            continue;
        };
        let url = full_url(&common);
        if except == Some(id.as_str()) || !fold(&readable(&url)).contains(wanted) {
            continue;
        }
        let method = if let Doc::Request(doc) = entry.doc.as_ref() {
            doc.method.to_ascii_uppercase()
        } else {
            String::new()
        };
        let line = files.lineage(&id);
        found.push(Saved {
            method,
            url,
            path: line.iter().rev().map(|one| one.doc.name().into()).collect(),
            id,
        });
    }
    Ok(found)
}

#[derive(Deserialize, TS)]
struct TakeSuggestion {
    source: UrlSource,
}

#[derive(Serialize, TS)]
struct SuggestedRequest {
    /// Còn nguyên `{{biến}}`, kể cả khi gợi ý đến từ lịch sử.
    doc: RequestDoc,
    /// Nơi request đó lấy biến và xác thực. `null` khi nó đứng riêng hoặc nơi đó không còn.
    parent: Option<String>,
}

async fn request(ctx: Ctx, params: TakeSuggestion) -> Result<SuggestedRequest, ApiError> {
    let sent = match params.source {
        UrlSource::Item { id, .. } => {
            return ctx
                .files(move |files| {
                    let entry = files.get(&id)?;
                    let doc = entry.doc.as_request().unwrap_or_default();
                    let parent = entry.parent.clone();
                    Ok(SuggestedRequest { doc, parent })
                })
                .await;
        }
        UrlSource::History { id, .. } => history::sent(&ctx, id).await?,
    };
    ctx.files(move |files| {
        let home = |id: &String| files.get(id).ok()?.parent.clone();
        // Request gốc có thể đã chuyển chỗ sau lần gửi đó, hoặc đã bị xóa.
        let parent = sent.entry.item.as_ref().and_then(home).or(sent.parent);
        Ok(SuggestedRequest {
            doc: sent.doc,
            parent: parent.filter(|id| files.get(id).is_ok()),
        })
    })
    .await
}
