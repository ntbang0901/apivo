//! Bắt tay để mở một kết nối WebSocket. Lời xin đi đúng đường gửi của một request, nên biến, xác thực,
//! cookie, proxy, chứng chỉ và chuyển hướng đều như nhau.

// TODO: bỏ khi có route nối gọi tới.
#![allow(dead_code)]

use std::sync::Arc;

use s1post_core::WireUrl;
use s1post_http::{Upgrade, Upgraded};
use s1post_local::now;
use s1post_runner::ItemOutcome;
use s1post_socket::{Handshake, HandshakeError};
use s1post_store::new_id;
use tokio::sync::Notify;

use crate::{
    ApiError, ErrorCode,
    ctx::Ctx,
    domain::request::{
        failure::{Failure, FailureKind},
        plan::Plan,
        recorder::Recorder,
        report::{SendReport, SendState},
    },
};

pub(crate) struct Opened {
    pub io: Upgraded,
    /// Địa chỉ của lượt cuối, để biết mục nào trong két được đi tới đó.
    pub url: WireUrl,
    /// Địa chỉ đã thay biến, trước khi app đổi đường dẫn và tham số.
    pub asked: WireUrl,
    /// Giao thức con server chọn.
    pub protocol: Option<String>,
    pub report: SendReport,
}

/// Không mở được thì trả về kết quả của lần bắt tay, như của một lần gửi.
#[allow(clippy::result_large_err)]
pub(crate) async fn open(
    ctx: &Ctx,
    plan: &Plan,
    handshake: &Handshake,
    path: Option<String>,
    query: Vec<(String, String)>,
    stop: &Notify,
) -> Result<Opened, SendReport> {
    let at = now();
    let unsent = |error: ApiError| SendReport {
        id: new_id(),
        at,
        state: SendState::NotSent,
        error: Some(match error.code {
            ErrorCode::Refused => Failure::certificate_file(error.message),
            _ => Failure::not_sent(&error.message),
        }),
        ..SendReport::default()
    };
    let space = ctx.space().map_err(unsent)?;
    let runner = space.runner(&ctx.app).map_err(unsent)?;
    let upgrade = Upgrade::new(handshake.headers(), path, query);
    let recorder = Arc::new(Recorder::new(ctx.clone(), None, plan));
    let mut options = plan.options(ctx);
    options.upgrade = Some(upgrade.clone());
    let outcome = tokio::select! {
        outcome = runner.run(&plan.collection, options, recorder.clone()) => Some(outcome),
        () = stop.notified() => None,
    };
    let mut report = recorder.finish(at);
    let Some(outcome) = outcome else {
        report.state = SendState::Cancelled;
        return Err(report);
    };
    let kept = outcome
        .map_err(ApiError::from)
        .and_then(|outcome| plan.absorb(ctx, &outcome));
    if let Err(error) = kept {
        report.warnings.push(error.message);
    }
    let Some(item) = recorder.answer() else {
        return Err(report);
    };
    ctx.app.responses().add(&report.id, &item, &[]);
    if let Err(error) = space.save_cookies(&ctx.app) {
        report.warnings.push(error.message);
    }
    let ItemOutcome::Answered(exchange) = &item.outcome else {
        return Err(report);
    };
    // Server trả lời khác 101 thì `report` đã có nguyên câu trả lời đó.
    let (Some(io), Some(asked)) = (upgrade.take(), upgrade.asked()) else {
        return Err(report);
    };
    let response = exchange.response();
    let headers = response.headers.iter();
    let headers = headers.map(|header| (header.name.as_str(), header.value.as_str()));
    match handshake.check(response.status, headers) {
        Ok(protocol) => Ok(Opened {
            io,
            url: exchange.last().request.url.clone(),
            asked,
            protocol,
            report,
        }),
        Err(error) => {
            report.state = SendState::Failed;
            report.error = Some(broken(&error));
            Err(report)
        }
    }
}

fn broken(error: &HandshakeError) -> Failure {
    Failure {
        kind: FailureKind::Protocol,
        code: "ERR_WS_HANDSHAKE".into(),
        message: error.to_string(),
        ..Failure::default()
    }
}

#[cfg(test)]
mod tests;
