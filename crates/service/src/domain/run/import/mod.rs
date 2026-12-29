//! Opens run results from a file: this app's, `apivo run`'s, Newman's or Postman's.
//!
//! Foreign files may still hold tokens, so everything is masked before storing.

mod newman;
mod postman;

use std::{collections::HashMap, path::PathBuf};

use apivo_core::{COMMAND, Scopes};
use apivo_local::{NewRun, NewRunItem, now};
use apivo_model::{Collection, parse_scope};
use apivo_runner::Redactor;
use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use super::{
    export::{EARLIER_FORMAT, FORMAT, Kept, Whole},
    past::entry,
    result::{RunCounts, RunEntry, RunItemInfo, RunSource, RunState},
    tally::Tally,
};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::{history::hide::Hider, request::plan::redactor},
};

/// Requests written per batch.
const BATCH: usize = 500;

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct ImportRun {
    path: Option<PathBuf>,
    /// File content, when dragged onto the window: the app then has no path.
    text: Option<String>,
}

pub(super) async fn import(ctx: Ctx, params: ImportRun) -> Result<RunEntry, ApiError> {
    let entry = ctx
        .blocking(move |ctx| {
            let text = match (params.text, params.path) {
                (Some(text), _) => text.into_bytes(),
                (None, Some(path)) => std::fs::read(&path).map_err(|error| {
                    let path = path.display();
                    ApiError::refused(format!("could not read {path}: {error}"))
                })?,
                (None, None) => return Err(ApiError::invalid("no results file is selected")),
            };
            let (whole, hider) = read(&text)?;
            save(ctx, whole, &hider)
        })
        .await?;
    ctx.emit(AppEvent::RunsChanged);
    Ok(entry)
}

fn read(text: &[u8]) -> Result<(Whole, Hider), ApiError> {
    let text = text.strip_prefix("\u{feff}".as_bytes()).unwrap_or(text);
    let broken = |error| ApiError::refused(format!("this file is not readable JSON: {error}"));
    let file: Value = serde_json::from_slice(text).map_err(broken)?;
    let nothing = || Hider::whole(&Collection::default(), [], Redactor::new());
    if file["format"] == FORMAT || file["format"] == EARLIER_FORMAT {
        let whole = serde_json::from_value(file).map_err(broken)?;
        return Ok((whole, nothing()));
    }
    if file["run"]["executions"].is_array() {
        return Ok((newman::read(&file), hider(&file)));
    }
    if file["results"].is_array()
        && (file["totalPass"].is_u64() || file["collection_id"].is_string())
    {
        return Ok((postman::read(&file), nothing()));
    }
    Err(ApiError::refused(format!(
        "this is not a run results file. Accepted are JSON files exported from this app, from {COMMAND} run, from Newman and from Postman"
    )))
}

/// A Newman file includes the collection and variables, so which secrets are in it is known.
fn hider(file: &Value) -> Hider {
    let scope = |key: &str| parse_scope(file[key].to_string().as_bytes()).unwrap_or_default();
    let collection = file["collection"].to_string();
    let collection = Collection::parse(collection.as_bytes()).unwrap_or_default();
    let scopes = Scopes {
        environment: scope("environment"),
        globals: scope("globals"),
        ..Scopes::default()
    };
    let known = redactor(&collection, &scopes);
    Hider::whole(&collection, [], known)
}

fn save(ctx: &Ctx, whole: Whole, hider: &Hider) -> Result<RunEntry, ApiError> {
    let Whole {
        entry: old,
        setup,
        items,
        summary,
        mut results,
        ..
    } = whole;
    let mut counts = RunCounts::default();
    let mut tally = Tally::default();
    for (seq, one) in (0..).zip(&mut results) {
        one.row.seq = seq;
        clean(one, hider);
        counts.add(&one.row);
        tally.add(&one.row);
        tally.add_certificates(&one.detail.report);
    }
    counts.planned = old.counts.planned.max(counts.done);
    // Only runs inside this app can be running.
    let state = match old.state {
        RunState::Running => RunState::Interrupted,
        state => state,
    };
    let summary = super::tally::RunSummary {
        bodies_dropped: summary.as_ref().map_or(0, |summary| summary.bodies_dropped),
        stopped_by: summary.and_then(|summary| summary.stopped_by),
        ..tally.summary()
    };
    let space = &ctx.space()?.id;
    let new = NewRun {
        at: if old.at > 0 { old.at } else { now() },
        name: hider.text(&old.name),
        targets: old.targets,
        environment: old.environment,
        environment_name: old.environment_name,
        source: old.source.name().into(),
        // Switch to the real state after writing: if the app quits midway, the next launch sees it
        // unfinished.
        state: RunState::Running.name().into(),
        config: serde_json::to_value(setup)?,
        items: serde_json::to_value(items)?,
        counts: serde_json::to_value(counts)?,
        ..NewRun::default()
    };
    let db = ctx.db();
    let run = db.start_run(space, &new)?;
    let counts = serde_json::to_value(counts)?;
    for batch in results.chunks(BATCH) {
        let batch: Vec<NewRunItem> = batch.iter().map(kept).collect::<Result<_, ApiError>>()?;
        db.add_run_items(run, &batch, &counts, old.elapsed)?;
    }
    let summary = serde_json::to_value(summary)?;
    db.finish_run(run, state.name(), old.elapsed, &counts, &summary)?;
    entry(ctx, run)
}

fn clean(one: &mut Kept, hider: &Hider) {
    one.detail.report = hider.report(&one.detail.report);
    one.detail.report.id.clear();
    one.detail.report.history = None;
    one.row.problem = one.row.problem.as_deref().map(|text| hider.text(text));
    if let Some(body) = one.body() {
        let shown = hider.response_body(&body);
        one.detail.body_dropped |= shown.is_none();
        match shown.map(String::from_utf8) {
            Some(Ok(text)) => (one.text, one.base64) = (Some(text), None),
            Some(Err(_)) => {}
            None => (one.text, one.base64) = (None, None),
        }
    }
}

fn kept(one: &Kept) -> Result<NewRunItem, ApiError> {
    Ok(NewRunItem {
        seq: one.row.seq,
        row: serde_json::to_string(&one.row)?,
        detail: serde_json::to_vec(&one.detail)?,
        body: one.body(),
    })
}

/// Groups requests in the order first seen.
#[derive(Default)]
struct Items {
    list: Vec<RunItemInfo>,
    known: HashMap<String, u32>,
}

impl Items {
    fn place(&mut self, key: String, info: impl FnOnce() -> RunItemInfo) -> u32 {
        *self.known.entry(key).or_insert_with(|| {
            self.list.push(info());
            self.list.len() as u32 - 1
        })
    }
}

fn past_entry(name: &str, at: i64, elapsed: f64, source: RunSource) -> RunEntry {
    RunEntry {
        name: name.to_owned(),
        at,
        elapsed,
        source,
        state: RunState::Completed,
        ..RunEntry::default()
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}
