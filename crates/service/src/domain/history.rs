pub(crate) mod hide;

use std::{
    borrow::Cow,
    time::{Duration, SystemTime},
};

use bytes::Bytes;
use s1post_core::{Headers, charset};
use s1post_local::{Db, HistoryDetail, HistoryEntry, HistoryFilter, HistoryUsage, NewHistory, now};
use s1post_runner::{Answer, MASK, Redactor};
use s1post_script::decode_text;
use s1post_store::{RequestDoc, Tree, new_id};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    request::{
        Compose,
        plan::Plan,
        recorder::Recorder,
        report::{ResponseView, SendReport, SendState},
    },
    response::{StoredResponse, head_text},
};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
};
use hide::Hider;

/// Well beyond how long the Undo button stays on screen.
pub(crate) const UNDO: Duration = Duration::from_secs(120);

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("history.list", list),
        Route::new("history.open", open),
        Route::new("history.peek", peek),
        Route::new("history.request", sent_request),
        Route::new("history.remove", remove),
        Route::new("history.restore", restore),
        Route::new("history.clear", clear),
        Route::new("history.keep", keep),
        Route::new("history.adopt", adopt),
        Route::new("history.usage", usage),
    ]
}

/// Records the finished send in history, if the user keeps that on.
pub(crate) async fn remember(
    ctx: &Ctx,
    compose: &Compose,
    plan: &Plan,
    report: &mut SendReport,
    recorder: &Recorder,
) -> Result<(), ApiError> {
    let settings = ctx.app.settings().history.clone();
    let skipped = matches!(report.state, SendState::Skipped | SendState::NotSent);
    if !settings.enabled || skipped {
        return Ok(());
    }
    let hider = Hider::new(plan, &compose.doc, recorder.redactor());
    let mut doc = compose.doc.clone();
    if compose.place.item.is_some() {
        // The example lives in the request file; it was not just sent.
        doc.examples.clear();
    }
    let exact = serde_json::to_value(&doc)?;
    let shown = hider.request(&doc)?;
    let response = report.response.as_ref();
    let body = ctx.app.responses().get(&report.id);
    let body = body.filter(|response| settings.saves(response.body.len()));
    let vaulted = recorder.vaulted();
    let mut kept = hider.report(report);
    kept.environment.clone_from(&compose.place.environment);
    if body.is_none() {
        // The script preview is built from the body, so without the body it is not kept either.
        kept.visualizer = None;
    }
    let parent = match compose.place.item.clone() {
        // A deleted request reopened from history still needs the variables and auth of what
        // contained it.
        Some(id) => {
            let home = |entry: &s1post_store::Entry| entry.parent.clone();
            ctx.files(move |files| Ok(files.get(&id).ok().and_then(home)))
                .await?
        }
        None => compose.place.parent.clone(),
    };
    let new = NewHistory {
        at: report.at,
        item: compose
            .place
            .item
            .clone()
            .or_else(|| compose.place.draft.clone()),
        parent,
        name: hider.name(&plan.name),
        method: hider.name(&doc.method.to_ascii_uppercase()),
        // The substituted address is what helps the user recognise a send.
        url: hider.url(&match report.hops.first() {
            Some(hop) => Cow::Borrowed(hop.url.as_str()),
            None => typed_address(&doc),
        }),
        status: response.map(|response| response.status),
        elapsed: Some(report.elapsed),
        size: response.map(|response| (response.header_bytes + response.body_bytes) as i64),
        error: report
            .error
            .as_ref()
            .map(|error| hider.text(&error.message)),
        source: "send".into(),
        report: serde_json::to_value(kept)?,
        body: body.map_or(vec![], |response| without_vaulted(&response.body, &vaulted)),
        request: shown,
    };
    let entry = ctx
        .history(move |ctx, db, space| {
            let id = db.add_history(space, &new)?;
            if new.request != exact
                && let Ok(key) = ctx.app.key()
            {
                db.seal_history_request(key, id, &exact)?;
            }
            db.trim_history(space, settings.keep)?;
            Ok(db.history_detail(space, id)?.map(|detail| detail.entry))
        })
        .await?;
    if let Some(entry) = entry {
        report.history = Some(entry.id);
        ctx.emit(AppEvent::HistoryAdded { entry });
    }
    Ok(())
}

/// The address as typed, for a send that never left: the file keeps the query apart from it.
fn typed_address(doc: &RequestDoc) -> Cow<'_, str> {
    let query: Vec<String> = doc
        .params
        .iter()
        .filter(|one| one.enabled)
        .map(|one| match &one.value {
            None => one.name.clone(),
            Some(value) => format!("{}={value}", one.name),
        })
        .collect();
    match query.is_empty() {
        true => Cow::Borrowed(&doc.url),
        false => Cow::Owned(format!("{}?{}", doc.url, query.join("&"))),
    }
}

/// The latest response still in history of a request under that environment. `None` when there is
/// none, or the body was not stored.
pub(crate) async fn latest(
    ctx: &Ctx,
    item: &str,
    environment: Option<String>,
) -> Result<Option<Answer>, ApiError> {
    let filter = HistoryFilter {
        item: Some(item.to_owned()),
        limit: Some(50),
        ..HistoryFilter::default()
    };
    ctx.history(move |_, db, space| {
        let list = db.history(space, &filter)?;
        let mut found = None;
        for entry in list.into_iter().filter(|entry| entry.status.is_some()) {
            let detail = detail(db, space, entry.id)?;
            let report: SendReport = serde_json::from_value(detail.report)?;
            if report.environment == environment {
                found = Some((entry, report));
                break;
            }
        }
        let Some((entry, report)) = found else {
            return Ok(None);
        };
        let Some(response) = report.response else {
            return Ok(None);
        };
        let body = db.history_body(entry.id)?;
        if body.is_none() && response.size > 0 {
            return Ok(None);
        }
        // Sensitive headers are only masks in history and must not be sent.
        let headers = response.headers.into_iter();
        let headers = headers.filter(|pair| !pair.value.contains(MASK));
        let headers: Headers = headers.map(|pair| (pair.name, pair.value)).collect();
        let kind = headers.get("content-type").and_then(charset);
        let at = Duration::from_millis(entry.at.max(0).unsigned_abs());
        Ok(Some(Answer {
            at: SystemTime::UNIX_EPOCH + at,
            status: response.status,
            body: decode_text(&body.unwrap_or_default(), kind.unwrap_or_default()).into_owned(),
            headers,
        }))
    })
    .await
}

/// The server may echo a received value, and the body sits readable on disk.
fn without_vaulted(body: &[u8], vaulted: &Redactor) -> Vec<u8> {
    match std::str::from_utf8(body) {
        Ok(text) => vaulted.known(text).into_owned().into_bytes(),
        Err(_) if vaulted.is_in(body) => vec![],
        Err(_) => body.to_vec(),
    }
}

impl Ctx {
    /// History can be very long, so read and write on a separate thread.
    async fn history<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Ctx, &Db, &str) -> Result<T, ApiError> + Send + 'static,
    {
        self.blocking(move |ctx| work(ctx, ctx.db(), &ctx.space()?.id))
            .await
    }
}

async fn list(ctx: Ctx, mut filter: HistoryFilter) -> Result<Vec<HistoryEntry>, ApiError> {
    if let Some(id) = filter.within.clone() {
        filter.items = Some(
            ctx.files(move |files| Ok(files.tree(&id).map(ids)))
                .await?
                .unwrap_or_default(),
        );
    }
    ctx.history(move |_, db, space| Ok(db.history(space, &filter)?))
        .await
}

fn ids(tree: Tree) -> Vec<String> {
    let mut found = vec![];
    let mut waiting = vec![tree];
    while let Some(tree) = waiting.pop() {
        found.push(tree.id);
        waiting.extend(tree.children);
    }
    found
}

#[derive(Deserialize, TS)]
struct HistoryId {
    id: i64,
}

/// The request of one send, enough to resend or save into a collection.
#[derive(Serialize, TS)]
pub(crate) struct SentRequest {
    pub entry: HistoryEntry,
    /// As when sent, with `{{variables}}`.
    pub doc: RequestDoc,
    /// The folder or collection holding the request when sent.
    pub parent: Option<String>,
    /// `false` when the encrypted part could not be opened, so passwords typed in `doc` are only
    /// `****`.
    exact: bool,
}

impl SentRequest {
    fn read(ctx: &Ctx, detail: HistoryDetail) -> Result<Self, ApiError> {
        let exact = match detail.sealed {
            true => ctx.app.key().ok().and_then(|key| {
                let found = ctx.db().exact_history_request(key, detail.entry.id);
                found.ok().flatten()
            }),
            false => None,
        };
        Ok(Self {
            entry: detail.entry,
            parent: detail.parent,
            // The encrypted part may also have failed to open at send time, so there is nothing to
            // decrypt.
            exact: exact.is_some() || !detail.request.to_string().contains(MASK),
            doc: serde_json::from_value(exact.unwrap_or(detail.request))?,
        })
    }
}

fn detail(db: &Db, space: &str, id: i64) -> Result<HistoryDetail, ApiError> {
    db.history_detail(space, id)?
        .ok_or_else(|| ApiError::not_found("this entry is no longer in history"))
}

async fn sent_request(ctx: Ctx, params: HistoryId) -> Result<SentRequest, ApiError> {
    sent(&ctx, params.id).await
}

pub(crate) async fn sent(ctx: &Ctx, id: i64) -> Result<SentRequest, ApiError> {
    ctx.history(move |ctx, db, space| SentRequest::read(ctx, detail(db, space, id)?))
        .await
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct OpenedHistory {
    request: SentRequest,
    /// `false` when the response body was not stored, by setting or size.
    body_saved: bool,
    report: SendReport,
}

/// Reopens an old send. Its body is loaded back into memory under `report.id`.
async fn open(ctx: Ctx, params: HistoryId) -> Result<OpenedHistory, ApiError> {
    let id = params.id;
    ctx.history(move |ctx, db, space| {
        let mut detail = detail(db, space, id)?;
        let mut report: SendReport = serde_json::from_value(detail.report.take())?;
        report.id = new_id();
        report.history = Some(id);
        let mut body_saved = true;
        if let Some(response) = &report.response {
            let body = db.history_body(id)?;
            body_saved = body.is_some() || response.size == 0;
            if body_saved {
                ctx.app.responses().put(
                    &report.id,
                    StoredResponse {
                        mime: response.mime.clone(),
                        kind: response.language,
                        body: body.unwrap_or_default().into(),
                        arrivals: report.arrivals.as_slice().into(),
                    },
                );
            }
        }
        Ok(OpenedHistory {
            request: SentRequest::read(ctx, detail)?,
            body_saved,
            report,
        })
    })
    .await
}

/// Enough to fill a few screens, while a huge body does not slow opening the tab.
const PEEKED_BYTES: usize = 64 * 1024;
const PEEKED_LINES: usize = 200;
/// A one-line body must be cut off somewhere too.
const PEEKED_WIDTH: usize = 500;

/// The head of an old send, enough to skim without loading it into the response pane.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct PeekedSend {
    /// `null` when no response was received.
    status: Option<u16>,
    reason: String,
    /// Why no response was received.
    error: Option<String>,
    elapsed: f64,
    /// Headers plus body as they crossed the network.
    received: u64,
    /// `false` when the body was not stored, by setting or size.
    saved: bool,
    /// First lines of the body. `null` when not text or not stored.
    text: Option<String>,
    /// The body continues after `text`.
    more: bool,
}

async fn peek(ctx: Ctx, params: HistoryId) -> Result<PeekedSend, ApiError> {
    let id = params.id;
    let editor = &ctx.app.settings().editor;
    let indent = if editor.use_tabs {
        "\t".to_owned()
    } else {
        " ".repeat(editor.indent.into())
    };
    ctx.history(move |_, db, space| {
        let report: SendReport = serde_json::from_value(detail(db, space, id)?.report)?;
        let mut peeked = PeekedSend {
            status: None,
            reason: String::new(),
            error: report.error.map(|error| error.message),
            elapsed: report.elapsed,
            received: 0,
            saved: true,
            text: None,
            more: false,
        };
        let Some(response) = report.response else {
            return Ok(peeked);
        };
        peeked.status = Some(response.status);
        peeked.reason = response.reason;
        peeked.received = response.header_bytes + response.body_bytes;
        if response.size == 0 {
            peeked.text = Some(String::new());
            return Ok(peeked);
        }
        let Some((head, length)) = db.history_body_head(id, PEEKED_BYTES)? else {
            peeked.saved = false;
            return Ok(peeked);
        };
        let is_cut = head.len() < length;
        let kind = response.headers.iter();
        let kind = kind
            .filter(|pair| pair.name.eq_ignore_ascii_case("content-type"))
            .map(|pair| pair.value.as_str())
            .next()
            .unwrap_or_default();
        if let Some(text) = head_text(&response.mime, kind, &head, is_cut, &indent) {
            let (text, is_shortened) = first_lines(&text, is_cut);
            peeked.text = Some(text);
            peeked.more = is_cut || is_shortened;
        }
        Ok(peeked)
    })
    .await
}

/// The first lines of `text`, and whether anything was dropped.
fn first_lines(text: &str, is_cut: bool) -> (String, bool) {
    let mut lines: Vec<&str> = text.lines().collect();
    // The last line of a head is often partial, sometimes mid-word.
    if is_cut && lines.len() > 1 {
        lines.pop();
    }
    let mut shortened = lines.len() > PEEKED_LINES;
    lines.truncate(PEEKED_LINES);
    let narrow = lines
        .into_iter()
        .map(|line| match line.char_indices().nth(PEEKED_WIDTH) {
            Some((end, _)) => {
                shortened = true;
                format!("{}…", &line[..end])
            }
            None => line.to_owned(),
        });
    let text = narrow.collect::<Vec<_>>().join("\n");
    (text, shortened)
}

/// The response of an old send. No body means it was not stored.
pub(crate) async fn answer(ctx: &Ctx, id: i64) -> Result<(ResponseView, Option<Bytes>), ApiError> {
    ctx.history(move |_, db, space| {
        let report: SendReport = serde_json::from_value(detail(db, space, id)?.report)?;
        let response = report
            .response
            .ok_or_else(|| ApiError::refused("this send got no response"))?;
        let body = db.history_body(id)?.map(Bytes::from);
        let body = body.or_else(|| (response.size == 0).then(Bytes::new));
        Ok((response, body))
    })
    .await
}

#[derive(Deserialize, TS)]
struct HistoryIds {
    ids: Vec<i64>,
}

/// Recoverable with `history.restore` for a while.
async fn remove(ctx: Ctx, params: HistoryIds) -> Result<(), ApiError> {
    ctx.history(move |_, db, space| Ok(db.remove_history(space, &params.ids)?))
        .await?;
    ctx.emit(AppEvent::HistoryChanged);
    let app = ctx.app.downgrade();
    let removed_at = now();
    tokio::spawn(async move {
        tokio::time::sleep(UNDO).await;
        if let Some(app) = app.upgrade() {
            // If deletion fails the next launch deletes it.
            let _ = app.db().purge_history(removed_at);
        }
    });
    Ok(())
}

async fn restore(ctx: Ctx, params: HistoryIds) -> Result<(), ApiError> {
    let restored = ctx
        .history(move |_, db, space| Ok(db.restore_history(space, &params.ids)?))
        .await?;
    if restored == 0 {
        return Err(ApiError::not_found(
            "these entries were permanently deleted and cannot be restored",
        ));
    }
    ctx.emit(AppEvent::HistoryChanged);
    Ok(())
}

/// Deletes everything except pinned sends.
async fn clear(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    ctx.history(|_, db, space| Ok(db.clear_history(space)?))
        .await?;
    ctx.emit(AppEvent::HistoryChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
struct KeepHistory {
    ids: Vec<i64>,
    kept: bool,
}

async fn keep(ctx: Ctx, params: KeepHistory) -> Result<(), ApiError> {
    ctx.history(move |_, db, space| Ok(db.keep_history(space, &params.ids, params.kept)?))
        .await?;
    ctx.emit(AppEvent::HistoryChanged);
    Ok(())
}

async fn usage(ctx: Ctx, _: Nothing) -> Result<HistoryUsage, ApiError> {
    ctx.history(|_, db, space| Ok(db.history_usage(space)?))
        .await
}

#[derive(Deserialize, TS)]
struct AdoptHistory {
    /// ID of the draft.
    from: String,
    /// ID of the request just saved.
    to: String,
}

async fn adopt(ctx: Ctx, params: AdoptHistory) -> Result<(), ApiError> {
    ctx.history(move |_, db, space| Ok(db.adopt_history(space, &params.from, &params.to)?))
        .await?;
    ctx.emit(AppEvent::HistoryChanged);
    Ok(())
}
