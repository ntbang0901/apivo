//! Find and replace across the whole workspace, on the versions the user is editing.

pub(crate) mod change;
mod hit;
mod presets;
mod problems;
mod replace;
mod rewrite;
mod scan;
mod settle;
mod source;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use apivo_inspect::find::{self, Finder, PatternError};
use apivo_store::{Doc, Kind, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

pub(crate) use apivo_shared::search::places;
pub(crate) use rewrite::rewritten;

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

/// With a longer list the user should narrow it rather than read it all.
const MOST_SHOWN: usize = 2000;

#[derive(Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct SearchQuery {
    text: String,
    /// Match case.
    case: bool,
    /// Match accents.
    marks: bool,
    word: bool,
    regex: bool,
}

/// An empty list filters nothing.
#[derive(Clone, Default, Deserialize, TS)]
#[serde(default)]
#[ts(optional_fields)]
struct SearchFilter {
    places: Vec<Place>,
    methods: Vec<String>,
    tags: Vec<String>,
    /// Search only this collection or folder.
    within: Option<String>,
}

/// An item's edited version, used instead of the file's.
#[derive(Clone, Deserialize, TS)]
#[ts(optional_fields)]
struct SearchDraft {
    id: String,
    doc: Doc,
    /// Where it will be saved, when it has no file yet.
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
    /// To cancel with `search.cancel` when the user keeps typing.
    search: String,
    scope: SearchScope,
    /// When set, each match comes with the text after replacing.
    with: Option<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct SearchItem {
    id: String,
    kind: Kind,
    name: String,
    /// Names of the containing levels, collection first.
    path: Vec<String>,
    method: Option<String>,
    /// There are unsaved changes, so replacing does not write the file.
    unsaved: bool,
    hits: Vec<SearchHit>,
    /// Matches, including those not in `hits`.
    total: usize,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct SearchResult {
    items: Vec<SearchItem>,
    total: usize,
    total_items: usize,
    /// Replaceable matches. Secret fields only report a match and are not replaced.
    replaceable: usize,
    /// IDs of items with text the regular expression took too long on, so skipped.
    skipped: Vec<String>,
    /// IDs of items with broken files that could not be searched.
    unread: Vec<String>,
    /// Not included in the numbers above.
    presets: Vec<presets::PresetHit>,
    /// Send back when replacing, to be sure it replaces exactly what the user saw.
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
