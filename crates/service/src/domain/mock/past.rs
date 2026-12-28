//! The log of one run.

use percent_encoding::percent_decode_str;
use s1post_local::{MockCallFilter, MockCallRow, MockRunRecord};
use s1post_mock::{CallDetail, CallRecord, Message};
use s1post_model::UrlDef;
use s1post_runner::MASK;
use s1post_store::{BodyDoc, BodyKind, Field, RequestDoc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx};

/// Most lines read at once.
const PAGE: u32 = 200;

#[derive(Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub(super) struct CallFilter {
    /// A piece of the path.
    path: Option<String>,
    method: Option<String>,
    /// `call` or `system`.
    kind: Option<String>,
    /// First digit of the status, e.g. 4 for any 4xx, 0 for no answer.
    status: Option<u16>,
    #[ts(type = "number | null")]
    since: Option<i64>,
    #[ts(type = "number | null")]
    until: Option<i64>,
    /// A request header name and a piece of its value.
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
    /// Only calls older than this number.
    #[ts(type = "number | null")]
    before: Option<u64>,
    limit: Option<u32>,
}

#[derive(Serialize, TS)]
pub(super) struct CallPage {
    /// Newest first, without details.
    rows: Vec<CallRecord>,
    /// There are older lines.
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

/// The searcher types `đơn hàng` while the call carries `/%C4%91%C6%A1n%20h%C3%A0ng`.
fn has_path(path: &str, wanted: &str) -> bool {
    let decoded = percent_decode_str(path).decode_utf8_lossy();
    [path, &decoded]
        .iter()
        .any(|path| path.to_lowercase().contains(wanted))
}

/// The run must belong to the open workspace.
fn owned(ctx: &Ctx, run: i64) -> Result<MockRunRecord, ApiError> {
    ctx.db()
        .mock_run(&ctx.space()?.id, run)?
        .ok_or_else(|| ApiError::not_found("this mock run no longer exists"))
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
    /// The user just asked to reveal masked values.
    open: Option<bool>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct CallView {
    call: CallRecord,
    /// Values are masked and the mock still runs, so they can be viewed.
    hides: bool,
    /// The call rebuilt as a request to send from the app. Masked headers are dropped.
    request: RequestDoc,
    mock: String,
}

/// Headers the calling library adds, wrong or redundant when resent.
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
            // Masked values become placeholders for any value.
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

/// A call with its details.
pub(super) fn found(
    ctx: &Ctx,
    run: i64,
    seq: u64,
) -> Result<(CallRecord, MockRunRecord), ApiError> {
    let record_of_run = owned(ctx, run)?;
    let row = ctx
        .db()
        .mock_call(run, seq)?
        .ok_or_else(|| ApiError::not_found("this call is no longer in the log"))?;
    Ok((record(&row)?, record_of_run))
}

pub(super) async fn call(ctx: Ctx, params: OneCall) -> Result<CallView, ApiError> {
    ctx.blocking(move |ctx| {
        let (mut call, run) = found(ctx, params.run, params.seq)?;
        let request = request_of(&call, run.port);
        let raw = ctx.app.mocks().raw(params.run, params.seq);
        let raw = raw.zip(call.detail.as_mut()).filter(|(raw, detail)| {
            raw.path != call.path
                || raw.request != detail.request
                || raw.response != detail.response
        });
        let hides = raw.is_some();
        if let Some((raw, detail)) = raw.filter(|_| params.open == Some(true)) {
            detail.request = raw.request;
            detail.response = raw.response;
            call.path = raw.path;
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
