use s1post_local::{HistoryEntry, HistoryFilter, NewHistory};
use s1post_runner::Redactor;
use s1post_store::{RequestDoc, new_id};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    request::{
        Compose,
        plan::Plan,
        recorder::Recorder,
        report::{HopView, Pair, SendReport, SendState},
    },
    response::StoredResponse,
};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("history.list", list),
        Route::new("history.open", open),
        Route::new("history.remove", remove),
        Route::new("history.clear", clear),
        Route::new("history.keep", keep),
    ]
}

/// Ghi lần gửi vừa xong vào lịch sử, nếu người dùng để bật.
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
    let mut redactor = plan.redactor();
    // Script có thể đã nhận thêm bí mật, ví dụ token vừa đăng nhập được.
    if let Some(scopes) = recorder.scopes() {
        redactor.learn(&scopes);
    }
    let new = NewHistory {
        at: report.at,
        item: compose.item.clone(),
        name: plan.name.clone(),
        method: compose.doc.method.to_ascii_uppercase(),
        // Địa chỉ đã thay biến mới giúp người dùng nhận ra lần gửi nào.
        url: match report.hops.first() {
            Some(hop) => redactor.url(&hop.url),
            None => compose.doc.url.clone(),
        },
        status: report.response.as_ref().map(|response| response.status),
        elapsed: Some(report.elapsed),
        size: report
            .response
            .as_ref()
            .map(|response| response.size as i64),
        error: report.error.as_ref().map(|error| error.message.clone()),
        source: "send".into(),
        request: serde_json::to_value(&compose.doc)?,
        report: serde_json::to_value(masked(report, &redactor))?,
        body: match ctx.app.responses().get(&report.id) {
            Some(response) if settings.save_responses => response.body.to_vec(),
            _ => vec![],
        },
    };
    let space = ctx.space()?.id.clone();
    let worker = ctx.clone();
    let entry = tokio::task::spawn_blocking(move || -> Result<_, ApiError> {
        let db = worker.db();
        let id = db.add_history(&space, &new)?;
        db.trim_history(&space, settings.keep)?;
        Ok(db.history_detail(id)?.map(|detail| detail.entry))
    })
    .await??;
    if let Some(entry) = entry {
        report.history = Some(entry.id);
        ctx.emit(AppEvent::HistoryAdded { entry });
    }
    Ok(())
}

/// Lịch sử nằm lâu trên đĩa nên không giữ token và mật khẩu đã gửi đi.
fn masked(report: &SendReport, redactor: &Redactor) -> SendReport {
    let hide = |pairs: &[Pair]| -> Vec<Pair> {
        let pair = |pair: &Pair| Pair {
            name: pair.name.clone(),
            value: redactor.header(&pair.name, &pair.value),
            secret: false,
        };
        pairs.iter().map(pair).collect()
    };
    let hop = |hop: &HopView| {
        let mut hop = hop.clone();
        hop.url = redactor.url(&hop.url);
        hop.masked_url = None;
        hop.headers = hide(&hop.headers);
        hop.body.text = hop.body.text.map(|text| redactor.body(&text));
        hop.body.masked = None;
        if let Some(response) = &mut hop.response {
            response.headers = hide(&response.headers);
            // Body của response đã được lưu riêng.
            response.body.text = None;
            response.body.masked = None;
        }
        hop
    };
    let mut report = report.clone();
    report.hops = report.hops.iter().map(hop).collect();
    // Script có thể vừa nhận được bí mật rồi in nó ra trong câu báo lỗi.
    let tests = report.tests.iter_mut();
    let messages = tests.flat_map(|test| [Some(&mut test.name), test.message.as_mut()]);
    let problems = report.script_errors.iter_mut();
    let errors = problems.flat_map(|problem| [Some(&mut problem.message), problem.stack.as_mut()]);
    for text in messages.chain(errors).flatten() {
        *text = redactor.text(text).into_owned();
    }
    report
}

async fn list(ctx: Ctx, filter: HistoryFilter) -> Result<Vec<HistoryEntry>, ApiError> {
    Ok(ctx.db().history(&ctx.space()?.id, &filter)?)
}

#[derive(Deserialize, TS)]
struct HistoryId {
    id: i64,
}

#[derive(Serialize, TS)]
struct OpenedHistory {
    entry: HistoryEntry,
    /// Request như lúc bấm gửi, còn nguyên `{{biến}}`.
    doc: RequestDoc,
    report: SendReport,
}

/// Mở lại một lần gửi cũ. Body của nó được nạp lại vào bộ nhớ dưới `report.id`.
async fn open(ctx: Ctx, params: HistoryId) -> Result<OpenedHistory, ApiError> {
    let gone = || ApiError::not_found("lần gửi này không còn trong lịch sử");
    let detail = ctx.db().history_detail(params.id)?.ok_or_else(gone)?;
    let mut report: SendReport = serde_json::from_value(detail.report)?;
    report.id = new_id();
    report.history = Some(params.id);
    if let Some(response) = &report.response {
        let body = ctx.db().history_body(params.id)?;
        ctx.app.responses().put(
            &report.id,
            StoredResponse {
                mime: response.mime.clone(),
                kind: response.language,
                body: body.into(),
            },
        );
    }
    Ok(OpenedHistory {
        entry: detail.entry,
        doc: serde_json::from_value(detail.request)?,
        report,
    })
}

#[derive(Deserialize, TS)]
struct RemoveHistory {
    ids: Vec<i64>,
}

async fn remove(ctx: Ctx, params: RemoveHistory) -> Result<(), ApiError> {
    ctx.db().remove_history(&params.ids)?;
    ctx.emit(AppEvent::HistoryChanged);
    Ok(())
}

/// Xóa hết, trừ những lần đã ghim.
async fn clear(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    ctx.db().clear_history(&ctx.space()?.id)?;
    ctx.emit(AppEvent::HistoryChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
struct KeepHistory {
    id: i64,
    kept: bool,
}

async fn keep(ctx: Ctx, params: KeepHistory) -> Result<(), ApiError> {
    ctx.db().keep_history(params.id, params.kept)?;
    ctx.emit(AppEvent::HistoryChanged);
    Ok(())
}
