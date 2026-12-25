//! Gợi ý địa chỉ đã dùng khi người dùng gõ vào ô địa chỉ.

use std::{
    cmp::Reverse,
    collections::{HashMap, hash_map::Entry as Slot},
};

use s1post_local::{SentAddress, now};
use s1post_runner::Redactor;
use s1post_store::{Doc, RequestDoc, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("suggest.urls", urls),
        Route::new("suggest.request", request),
    ]
}

const MOST: usize = 50;
/// Số địa chỉ mới gửi được xem xét, để gõ hai chữ khớp cả lịch sử dài cũng không phải chờ.
const LOOKED_AT: u32 = 500;
const DAY: i64 = 24 * 60 * 60 * 1000;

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

struct Candidate {
    suggestion: UrlSuggestion,
    at: i64,
    times: u32,
}

async fn urls(ctx: Ctx, params: SuggestUrls) -> Result<Vec<UrlSuggestion>, ApiError> {
    let wanted = without_scheme(params.text.trim()).to_lowercase();
    if wanted.is_empty() {
        return Ok(vec![]);
    }
    let except = params.except;
    let worker = ctx.clone();
    let space = ctx.space()?.id.clone();
    let text = wanted.clone();
    let sent =
        tokio::task::spawn_blocking(move || worker.db().sent_addresses(&space, &text, LOOKED_AT));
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

struct Candidates<'a> {
    wanted: &'a str,
    redactor: Redactor,
    known: HashMap<(String, String), Candidate>,
    /// Khóa của request đã lưu trong `known`, theo ID.
    by_item: HashMap<String, (String, String)>,
}

impl<'a> Candidates<'a> {
    fn new(wanted: &'a str) -> Self {
        Self {
            wanted,
            redactor: Redactor::new(),
            known: HashMap::new(),
            by_item: HashMap::new(),
        }
    }

    /// Địa chỉ để hiện. `None` khi chỗ khớp nằm trong phần bị che, vì hiện ra thì không ai hiểu vì
    /// sao có dòng đó.
    fn shown(&self, url: &str) -> Option<String> {
        let shown = self.redactor.url(url);
        let matches = shown == url || shown.to_lowercase().contains(self.wanted);
        matches.then_some(shown)
    }

    fn add_saved(&mut self, saved: Saved) {
        let Some(url) = self.shown(&saved.url) else {
            return;
        };
        let key = (saved.method.clone(), url.clone());
        self.by_item.insert(saved.id.clone(), key.clone());
        self.known.entry(key).or_insert_with(|| Candidate {
            suggestion: UrlSuggestion {
                method: saved.method,
                url,
                source: UrlSource::Item {
                    id: saved.id,
                    path: saved.path,
                },
            },
            at: 0,
            times: 0,
        });
    }

    fn add_sent(&mut self, sent: SentAddress) {
        let saved = sent.item.as_ref().and_then(|id| self.by_item.get(id));
        if let Some(candidate) = saved.and_then(|key| self.known.get_mut(key)) {
            candidate.used(&sent);
            // Cùng một request, chỉ khác là biến đã được thay, thì hiện một dòng là đủ.
            if fills(&candidate.suggestion.url, &sent.url) {
                return;
            }
        }
        let Some(url) = self.shown(&sent.url) else {
            return;
        };
        match self.known.entry((sent.method.clone(), url.clone())) {
            Slot::Occupied(mut slot) => slot.get_mut().used(&sent),
            Slot::Vacant(slot) => {
                slot.insert(Candidate {
                    suggestion: UrlSuggestion {
                        method: sent.method,
                        url,
                        source: UrlSource::History {
                            id: sent.last,
                            at: sent.at,
                        },
                    },
                    at: sent.at,
                    times: sent.times,
                });
            }
        }
    }

    /// Khớp từ đầu tên máy, rồi mới dùng, rồi dùng nhiều.
    fn best(self, limit: usize) -> Vec<UrlSuggestion> {
        let now = now();
        let mut all: Vec<_> = self.known.into_values().collect();
        all.sort_by_cached_key(|candidate| {
            let url = candidate.suggestion.url.to_lowercase();
            let age = match (now - candidate.at) / DAY {
                0 => 0,
                1..7 => 1,
                7..30 => 2,
                _ => 3,
            };
            (
                !without_scheme(&url).starts_with(self.wanted),
                age,
                Reverse(candidate.times),
                Reverse(candidate.at),
                url,
                candidate.suggestion.method.clone(),
            )
        });
        let best = all.into_iter().take(limit);
        best.map(|candidate| candidate.suggestion).collect()
    }
}

impl Candidate {
    fn used(&mut self, sent: &SentAddress) {
        self.times += sent.times;
        if sent.at <= self.at {
            return;
        }
        self.at = sent.at;
        if let UrlSource::History { id, at } = &mut self.suggestion.source {
            (*id, *at) = (sent.last, sent.at);
        }
    }
}

/// `url` có thể là `template` sau khi thay các `{{biến}}` không.
fn fills(template: &str, url: &str) -> bool {
    let mut literals = template.split("{{").enumerate().map(|(at, part)| match at {
        0 => part,
        _ => part.split_once("}}").map_or(part, |(_, after)| after),
    });
    let first = literals.next().unwrap_or_default();
    let Some(mut rest) = url.strip_prefix(first) else {
        return false;
    };
    let mut ended = rest.is_empty();
    for literal in literals {
        let Some(at) = rest.find(literal) else {
            return false;
        };
        rest = &rest[at + literal.len()..];
        // Biến đứng cuối nhận hết phần còn lại.
        ended = rest.is_empty() || literal.is_empty();
    }
    ended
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
        if except == Some(id.as_str()) || !url.to_lowercase().contains(wanted) {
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

fn full_url(doc: &RequestDoc) -> String {
    let on = doc.params.iter().filter(|param| param.enabled);
    let query: Vec<_> = on
        .map(|param| match &param.value {
            Some(value) => format!("{}={value}", param.name),
            None => param.name.clone(),
        })
        .collect();
    if query.is_empty() {
        return doc.url.clone();
    }
    let (address, hash) = doc.url.split_at(doc.url.find('#').unwrap_or(doc.url.len()));
    format!("{address}?{}{hash}", query.join("&"))
}

fn without_scheme(url: &str) -> &str {
    let cut = |scheme: &str| {
        let start = url.get(..scheme.len())?;
        start
            .eq_ignore_ascii_case(scheme)
            .then(|| &url[scheme.len()..])
    };
    cut("https://").or_else(|| cut("http://")).unwrap_or(url)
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
