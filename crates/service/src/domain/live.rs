//! The UI reads and clears messages of open connections.

use std::path::PathBuf;

use serde::Deserialize;
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    live::{Filter, Log, MessagePage, MessageText},
    route::Route,
};

/// Leading bytes read of a message when not said otherwise.
const SHOWN: u64 = 1024 * 1024;
const MOST_SHOWN: u64 = 16 * 1024 * 1024;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("live.page", page),
        Route::new("live.message", message),
        Route::new("live.clear", clear),
        Route::new("live.restore", restore),
        Route::new("live.save", save),
    ]
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadLog {
    log: String,
    filter: Option<Filter>,
    from: u64,
    count: u64,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadMessage {
    log: String,
    seq: u64,
    limit: Option<u64>,
}

#[derive(Deserialize, TS)]
struct LogName {
    log: String,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SaveLog {
    log: String,
    /// Empty means every message matching `filter`.
    seq: Option<u64>,
    filter: Option<Filter>,
    path: PathBuf,
}

/// A session that never connected has no message log.
fn found(ctx: &Ctx, name: &str) -> Result<Option<Log>, ApiError> {
    Ok(ctx.space()?.logs.get(name))
}

fn kept(ctx: &Ctx, name: &str) -> Result<Log, ApiError> {
    found(ctx, name)?.ok_or_else(|| ApiError::refused("the messages of this session are gone"))
}

async fn page(ctx: Ctx, params: ReadLog) -> Result<MessagePage, ApiError> {
    let Some(log) = found(&ctx, &params.log)? else {
        return Ok(MessagePage::default());
    };
    let filter = params.filter.unwrap_or_default();
    let read = move || log.page(&filter, params.from, params.count);
    Ok(tokio::task::spawn_blocking(read).await?)
}

async fn message(ctx: Ctx, params: ReadMessage) -> Result<MessageText, ApiError> {
    let log = kept(&ctx, &params.log)?;
    let limit = params.limit.unwrap_or(SHOWN).min(MOST_SHOWN) as usize;
    let read = move || log.get(params.seq, limit).map_err(ApiError::refused);
    tokio::task::spawn_blocking(read).await?
}

async fn clear(ctx: Ctx, params: LogName) -> Result<(), ApiError> {
    if let Some(log) = found(&ctx, &params.log)? {
        log.clear();
    }
    Ok(())
}

async fn restore(ctx: Ctx, params: LogName) -> Result<bool, ApiError> {
    Ok(found(&ctx, &params.log)?.is_some_and(|log| log.restore()))
}

async fn save(ctx: Ctx, params: SaveLog) -> Result<(), ApiError> {
    let log = kept(&ctx, &params.log)?;
    let write = move || {
        let filter = params.filter.unwrap_or_default();
        let content = log.export(params.seq, &filter).map_err(ApiError::refused)?;
        std::fs::write(&params.path, content).map_err(|error| {
            let path = params.path.display();
            ApiError::refused(format!("could not write {path}: {error}"))
        })
    };
    tokio::task::spawn_blocking(write).await?
}
