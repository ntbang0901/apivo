//! Nhật ký và các lần chạy đã qua.

use percent_encoding::percent_decode_str;
use s1post_local::{MockCallFilter, MockCallRow, MockRunRecord};
use s1post_mock::{CallDetail, CallRecord, Message, running};
use s1post_model::UrlDef;
use s1post_runner::MASK;
use s1post_store::{BodyDoc, BodyKind, Field, RequestDoc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, AppEvent, ctx::Ctx};
use s1post_mock::MockCounts;

/// Một lượt đọc nhiều nhất chừng này dòng.
const PAGE: u32 = 200;

#[derive(Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub(super) struct CallFilter {
    /// Một đoạn chữ trong đường dẫn.
    path: Option<String>,
    method: Option<String>,
    /// `call` hoặc `system`.
    kind: Option<String>,
    /// Chữ số đầu của status, ví dụ 4 là mọi status 4xx, 0 là không trả lời.
    status: Option<u16>,
    #[ts(type = "number | null")]
    since: Option<i64>,
    #[ts(type = "number | null")]
    until: Option<i64>,
    /// Tên một header của request, và đoạn chữ trong giá trị của nó.
    header: Option<String>,
    header_value: Option<String>,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct Calls {
    #[ts(type = "number")]
    run: i64,
    #[serde(default)]
    filter: CallFilter,
    /// Chỉ các lời gọi cũ hơn số này.
    #[ts(type = "number | null")]
    before: Option<u64>,
    limit: Option<u32>,
}

#[derive(Serialize, TS)]
pub(super) struct CallPage {
    /// Mới nhất đứng trước, không kèm phần chi tiết.
    rows: Vec<CallRecord>,
    /// Còn dòng cũ hơn.
    more: bool,
}

fn record(row: &MockCallRow) -> Result<CallRecord, ApiError> {
    let mut call: CallRecord = serde_json::from_str(&row.row)?;
    call.detail = row
        .detail
        .as_deref()
        .map(serde_json::from_slice::<CallDetail>)
        .transpose()?;
    Ok(call)
}

fn has_header(call: &CallRecord, name: &str, value: &str) -> bool {
    let value = value.to_lowercase();
    call.detail.as_ref().is_some_and(|detail| {
        detail.request.headers.iter().any(|(one, text)| {
            one.eq_ignore_ascii_case(name) && text.to_lowercase().contains(&value)
        })
    })
}

/// Người tìm gõ `đơn hàng`, còn lời gọi mang `/%C4%91%C6%A1n%20h%C3%A0ng`.
fn has_path(path: &str, wanted: &str) -> bool {
    let decoded = percent_decode_str(path).decode_utf8_lossy();
    [path, &decoded]
        .iter()
        .any(|path| path.to_lowercase().contains(wanted))
}

/// Lần chạy phải thuộc workspace đang mở.
fn owned(ctx: &Ctx, run: i64) -> Result<MockRunRecord, ApiError> {
    ctx.db()
        .mock_run(&ctx.space()?.id, run)?
        .ok_or_else(|| ApiError::not_found("lần chạy mock này không còn"))
}

pub(super) async fn calls(ctx: Ctx, params: Calls) -> Result<CallPage, ApiError> {
    ctx.blocking(move |ctx| {
        owned(ctx, params.run)?;
        let limit = params.limit.unwrap_or(PAGE).clamp(1, PAGE);
        let wanted = params.filter;
        let header = wanted.header.filter(|name| !name.trim().is_empty());
        let value = wanted.header_value.unwrap_or_default();
        let path = wanted.path.unwrap_or_default().to_lowercase();
        let mut filter = MockCallFilter {
            method: wanted.method.unwrap_or_default(),
            kind: wanted.kind.unwrap_or_default(),
            status: match wanted.status {
                Some(0) => Some((0, 0)),
                class => class.map(|class| (class.min(9) * 100, class.min(9) * 100 + 99)),
            },
            since: wanted.since,
            until: wanted.until,
            before: params.before,
            with_detail: header.is_some(),
        };
        let mut rows = vec![];
        loop {
            let found = ctx.db().mock_calls(params.run, &filter, PAGE)?;
            let exhausted = found.len() < PAGE as usize;
            for row in found {
                filter.before = Some(row.seq);
                let mut call = record(&row)?;
                let has_header = header
                    .as_ref()
                    .is_none_or(|name| has_header(&call, name.trim(), &value));
                if has_header && has_path(&call.path, &path) {
                    call.detail = None;
                    rows.push(call);
                    if rows.len() > limit as usize {
                        rows.pop();
                        return Ok(CallPage { rows, more: true });
                    }
                }
            }
            if exhausted {
                return Ok(CallPage { rows, more: false });
            }
        }
    })
    .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct OneCall {
    #[ts(type = "number")]
    run: i64,
    #[ts(type = "number")]
    seq: u64,
    /// Người dùng vừa bấm xem giá trị đã che.
    open: Option<bool>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct CallView {
    call: CallRecord,
    /// Có giá trị bị che, và mock còn chạy nên vẫn xem được.
    hides: bool,
    /// Lời gọi dựng lại thành request để gửi từ app. Header bị che đã được bỏ.
    request: RequestDoc,
    mock: String,
}

/// Header do thư viện gọi tự thêm, gửi lại thì sai hoặc thừa.
const AUTOMATIC: [&str; 7] = [
    "host",
    "content-length",
    "connection",
    "accept-encoding",
    "user-agent",
    "transfer-encoding",
    "expect",
];

fn body(sent: &Message, kind: &str) -> BodyDoc {
    if sent.base64 || sent.body.is_empty() {
        return BodyDoc::default();
    }
    let kind = if kind.contains("json") {
        BodyKind::Json
    } else if kind.contains("xml") {
        BodyKind::Xml
    } else {
        BodyKind::Text
    };
    BodyDoc {
        kind,
        text: sent.body.clone(),
        ..BodyDoc::default()
    }
}

pub(super) fn request_of(call: &CallRecord, port: u16) -> RequestDoc {
    let sent = call
        .detail
        .as_ref()
        .map(|detail| detail.request.clone())
        .unwrap_or_default();
    let parsed = UrlDef::parse(&call.path);
    let path = call.path.split('?').next().unwrap_or("/");
    let params = parsed
        .query
        .iter()
        .map(|param| Field {
            // Giá trị đã che thì để trống chỗ cho mọi giá trị.
            value: match &param.value {
                Some(value) if value.contains(MASK) => Some(format!("{{{{{}}}}}", param.key)),
                value => value.clone(),
            },
            ..Field::new(&param.key, "")
        })
        .collect();
    let headers = sent
        .headers
        .iter()
        .filter(|(name, value)| {
            !AUTOMATIC.contains(&name.to_ascii_lowercase().as_str()) && !value.contains(MASK)
        })
        .map(|(name, value)| Field::new(name, value))
        .collect();
    let kind = sent
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map_or("", |(_, value)| value.as_str());
    RequestDoc {
        name: format!("{} {path}", call.method),
        method: call.method.clone(),
        url: format!("http://localhost:{port}{path}"),
        params,
        headers,
        body: body(&sent, kind),
        ..RequestDoc::default()
    }
}

/// Lời gọi cùng phần chi tiết.
pub(super) fn found(
    ctx: &Ctx,
    run: i64,
    seq: u64,
) -> Result<(CallRecord, MockRunRecord), ApiError> {
    let record_of_run = owned(ctx, run)?;
    let row = ctx
        .db()
        .mock_call(run, seq)?
        .ok_or_else(|| ApiError::not_found("lời gọi này không còn trong nhật ký"))?;
    Ok((record(&row)?, record_of_run))
}

pub(super) async fn call(ctx: Ctx, params: OneCall) -> Result<CallView, ApiError> {
    ctx.blocking(move |ctx| {
        let (mut call, run) = found(ctx, params.run, params.seq)?;
        let request = request_of(&call, run.port);
        let raw = ctx.app.mocks().raw(params.run, params.seq);
        let detail = call.detail.as_mut();
        let raw = raw.zip(detail).filter(|(raw, detail)| {
            raw.request != detail.request || raw.response != detail.response
        });
        let hides = raw.is_some();
        if let Some((raw, detail)) = raw.filter(|_| params.open == Some(true)) {
            detail.request = raw.request;
            detail.response = raw.response;
        }
        Ok(CallView {
            hides,
            request,
            call,
            mock: run.owner,
        })
    })
    .await
}

#[derive(Deserialize, TS)]
pub(super) struct MockRunId {
    #[ts(type = "number")]
    run: i64,
}

pub(super) async fn clear(ctx: Ctx, params: MockRunId) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| Ok(ctx.db().clear_mock_calls(&ctx.space()?.id, params.run)?))
        .await?;
    ctx.emit(AppEvent::MocksChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct MockRuns {
    /// Bỏ trống là của mọi mock.
    mock: Option<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct MockRunView {
    #[ts(type = "number")]
    id: i64,
    mock: String,
    name: String,
    /// `app`, `cli` hoặc `run`.
    source: String,
    #[ts(type = "number")]
    at: i64,
    #[ts(type = "number | null")]
    ended_at: Option<i64>,
    /// `running`, `stopped` hoặc `interrupted`.
    state: String,
    port: u16,
    counts: MockCounts,
}

impl From<MockRunRecord> for MockRunView {
    fn from(run: MockRunRecord) -> Self {
        Self {
            id: run.id,
            mock: run.owner,
            name: run.name,
            source: run.source,
            at: run.at,
            ended_at: run.ended_at,
            state: run.state,
            port: run.port,
            counts: serde_json::from_value(run.counts).unwrap_or_default(),
        }
    }
}

/// Dòng lệnh bị giết thì không ai ghi là nó đã dừng, và lần chạy đó nằm "đang chạy" mãi.
async fn settle_dead(ctx: &Ctx, runs: &mut [MockRunRecord]) -> Result<(), ApiError> {
    let is_open = |run: &&mut MockRunRecord| run.source == "cli" && run.state == "running";
    if !runs.iter_mut().any(|run| is_open(&run)) {
        return Ok(());
    }
    let data = ctx.app.data_dir();
    running::all(data).await;
    let listed = running::listed(data);
    for run in runs.iter_mut().filter(is_open) {
        let is_alive = listed
            .iter()
            .any(|one| one.mock == run.owner && one.port == run.port);
        if !is_alive {
            ctx.db().finish_mock_run(run.id, "interrupted")?;
            run.state = "interrupted".into();
        }
    }
    Ok(())
}

pub(super) async fn runs(ctx: Ctx, params: MockRuns) -> Result<Vec<MockRunView>, ApiError> {
    let mut runs = ctx
        .blocking(move |ctx| {
            let space = &ctx.space()?.id;
            Ok(ctx.db().mock_runs(space, params.mock.as_deref())?)
        })
        .await?;
    settle_dead(&ctx, &mut runs).await?;
    Ok(runs.into_iter().map(MockRunView::from).collect())
}

#[derive(Deserialize, TS)]
pub(super) struct MockRunIds {
    #[ts(type = "number[]")]
    ids: Vec<i64>,
}

pub(super) async fn remove_runs(ctx: Ctx, params: MockRunIds) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| {
        ctx.db().remove_mock_runs(&ctx.space()?.id, &params.ids)?;
        Ok(())
    })
    .await?;
    ctx.emit(AppEvent::MocksChanged);
    Ok(())
}

pub(super) async fn restore_runs(ctx: Ctx, params: MockRunIds) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| {
        ctx.db().restore_mock_runs(&ctx.space()?.id, &params.ids)?;
        Ok(())
    })
    .await?;
    ctx.emit(AppEvent::MocksChanged);
    Ok(())
}
