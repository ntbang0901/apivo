//! Tìm và thay chữ trong cả workspace, trên bản người dùng đang sửa.

pub(crate) mod change;
mod hit;
mod presets;
mod problems;
mod replace;
mod scan;
mod settle;
mod source;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use s1post_inspect::find::{self, Finder, PatternError};
use s1post_store::{Doc, Kind, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

pub(crate) use s1post_shared::search::places;

use crate::{ApiError, ctx::Ctx, route::Route};
use hit::SearchHit;
use places::Place;
use scan::Scan;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("search.find", find),
        Route::new("search.cancel", cancel),
        Route::new("search.plan", replace::plan),
        Route::new("search.replace", replace::replace),
        Route::new("search.restore", replace::restore),
    ]
}

/// Danh sách dài hơn thì người dùng nên lọc bớt chứ không ai đọc hết.
const MOST_SHOWN: usize = 2000;

#[derive(Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct SearchQuery {
    text: String,
    /// Phân biệt hoa thường.
    case: bool,
    /// Phân biệt dấu tiếng Việt.
    marks: bool,
    word: bool,
    regex: bool,
}

/// Danh sách trống là không lọc.
#[derive(Clone, Default, Deserialize, TS)]
#[serde(default)]
#[ts(optional_fields)]
struct SearchFilter {
    places: Vec<Place>,
    methods: Vec<String>,
    tags: Vec<String>,
    /// Chỉ tìm trong collection hoặc folder này.
    within: Option<String>,
}

/// Bản đang sửa của một phần tử, dùng thay cho bản trong file.
#[derive(Clone, Deserialize, TS)]
#[ts(optional_fields)]
struct SearchDraft {
    id: String,
    doc: Doc,
    /// Chỗ sẽ lưu, khi phần tử chưa có file.
    parent: Option<String>,
}

#[derive(Clone, Deserialize, TS)]
struct SearchScope {
    query: SearchQuery,
    filter: SearchFilter,
    drafts: Vec<SearchDraft>,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SearchParams {
    /// Để hủy bằng `search.cancel` khi người dùng gõ tiếp.
    search: String,
    scope: SearchScope,
    /// Có thì mỗi chỗ khớp kèm chữ sau khi thay.
    with: Option<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct SearchItem {
    id: String,
    kind: Kind,
    name: String,
    /// Tên các cấp chứa phần tử, collection đứng đầu.
    path: Vec<String>,
    method: Option<String>,
    /// Có thay đổi chưa lưu, nên thay chữ sẽ không ghi vào file.
    unsaved: bool,
    hits: Vec<SearchHit>,
    /// Số chỗ khớp, kể cả những chỗ không nằm trong `hits`.
    total: usize,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct SearchResult {
    items: Vec<SearchItem>,
    total: usize,
    total_items: usize,
    /// Số chỗ thay được. Ô bí mật chỉ báo là có khớp chứ không thay.
    replaceable: usize,
    /// ID những phần tử có đoạn chữ mà biểu thức chính quy phải thử quá lâu nên bị bỏ qua.
    skipped: Vec<String>,
    /// ID những phần tử có file hỏng nên không tìm được.
    unread: Vec<String>,
    /// Không tính vào các con số ở trên.
    presets: Vec<presets::PresetHit>,
    /// Gửi lại khi thay, để chắc rằng đang thay đúng những gì người dùng đã xem.
    stamp: String,
}

async fn find(ctx: Ctx, params: SearchParams) -> Result<SearchResult, ApiError> {
    let SearchParams {
        search,
        scope,
        with,
    } = params;
    let finder = Finder::new(&scope.query.clone().into())?;
    let space = ctx.space()?.clone();
    let stopped = Arc::new(AtomicBool::new(false));
    let stop = space.begin(&search);
    let filter = scope.filter.clone();
    let sources = ctx
        .files(move |files| {
            let presets = files.manifest().header_presets.clone();
            Ok::<_, StoreError>((source::sources(files, &scope)?, presets))
        })
        .await;
    let (sources, presets) = match sources {
        Ok(sources) => sources,
        Err(error) => {
            space.finish(&search);
            return Err(error);
        }
    };
    let flag = stopped.clone();
    let work = tokio::task::spawn_blocking(move || {
        let scan = Scan {
            finder: &finder,
            places: &filter.places,
            with: with.as_deref(),
            stopped: &flag,
            limit: MOST_SHOWN,
        };
        let matches = scan.run(&sources.list);
        let presets = presets::find(presets, &filter, &finder);
        SearchResult {
            presets,
            ..scan::results(sources, matches, MOST_SHOWN)
        }
    });
    let result = tokio::select! {
        result = work => result?,
        () = stop.notified() => {
            stopped.store(true, Ordering::Relaxed);
            return Err(ApiError::refused("search stopped"));
        }
    };
    space.finish(&search);
    Ok(result)
}

#[derive(Deserialize, TS)]
struct CancelSearch {
    search: String,
}

async fn cancel(ctx: Ctx, params: CancelSearch) -> Result<bool, ApiError> {
    Ok(ctx.space()?.cancel(&params.search))
}

impl From<SearchQuery> for find::Query {
    fn from(query: SearchQuery) -> Self {
        Self {
            text: query.text,
            case: query.case,
            marks: query.marks,
            word: query.word,
            regex: query.regex,
        }
    }
}

impl From<PatternError> for ApiError {
    fn from(error: PatternError) -> Self {
        Self {
            detail: Some(json!({ "at": error.at })),
            ..Self::invalid(error.message)
        }
    }
}
