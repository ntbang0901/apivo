//! Gợi ý địa chỉ đã dùng khi người dùng gõ vào ô địa chỉ.

mod address;
mod candidates;

use s1post_store::{Doc, RequestDoc, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
    /// ID của request đang mở, để không gợi ý chính nó.
    except: Option<String>,
}

#[derive(Debug, Serialize, TS)]
struct UrlSuggestion {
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
    let wanted = readable(&without_scheme(params.text.trim()).to_lowercase());
    if wanted.is_empty() {
        return Ok(vec![]);
    }
    let except = params.except;
    let worker = ctx.clone();
    let space = ctx.space()?.id.clone();
    let text = wanted.clone();
    let sent = tokio::task::spawn_blocking(move || {
        let encoded = address::encoded(&text);
        worker
            .db()
            .sent_addresses(&space, [&text, &encoded], LOOKED_AT)
    });
    let (text, open) = (wanted.clone(), except.clone());
    let saved = ctx.files(move |files| saved_requests(files, &text, open.as_deref()));
    let (sent, saved) = tokio::try_join!(async { Ok::<_, ApiError>(sent.await??) }, saved)?;

    let mut found = Candidates::new(&wanted);
    // Request trong workspace đứng trước: có tên để nhận ra, và lần gửi của nó được cộng vào sau.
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

fn saved_requests(
    files: &mut Workspace,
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
        let Doc::Request(doc) = entry.doc.as_ref() else {
            continue;
        };
        let url = full_url(doc);
        if except == Some(id.as_str()) || !readable(&url).to_lowercase().contains(wanted) {
            continue;
        }
        let line = files.lineage(&id);
        found.push(Saved {
            method: doc.method.to_ascii_uppercase(),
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
    let (doc, item) = match params.source {
        UrlSource::Item { id, .. } => (None, Some(id)),
        UrlSource::History { id, .. } => {
            let gone = || ApiError::not_found("lần gửi này không còn trong lịch sử");
            let (doc, item) = ctx.db().history_request(id)?.ok_or_else(gone)?;
            (Some(serde_json::from_value(doc)?), item)
        }
    };
    ctx.files(move |files| {
        let entry = item.as_deref().map(|id| files.get(id));
        let (parent, saved) = match entry {
            Some(Ok(entry)) => (entry.parent.clone(), Some(entry.doc.as_ref())),
            // Request gốc đã bị xóa thì bản trong lịch sử vẫn dùng được.
            Some(Err(error)) if doc.is_none() => return Err(error),
            _ => (None, None),
        };
        let doc = match (doc, saved) {
            (Some(doc), _) => doc,
            (None, Some(Doc::Request(doc))) => (**doc).clone(),
            _ => RequestDoc::default(),
        };
        Ok(SuggestedRequest { doc, parent })
    })
    .await
}
