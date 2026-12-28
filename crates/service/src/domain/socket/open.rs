//! Bắt tay để mở một kết nối WebSocket. Lời xin đi đúng đường gửi của một request, nên biến, xác thực,
//! cookie, proxy, chứng chỉ và chuyển hướng đều như nhau.

use std::sync::Arc;

use s1post_core::WireUrl;
use s1post_http::{Upgrade, Upgraded};
use s1post_local::now;
use s1post_runner::{ItemOutcome, Redactor};
use s1post_socket::Handshake;
use s1post_store::new_id;
use tokio::sync::Notify;

use crate::{
    ApiError, ErrorCode,
    ctx::Ctx,
    domain::{
        asks::Replies,
        request::{
            failure::{Failure, FailureKind},
            plan::Plan,
            recorder::Recorder,
            report::{ResponseView, SendReport, SendState},
        },
    },
};

pub(crate) struct Opened {
    pub io: Upgraded,
    /// Địa chỉ của lượt cuối, để biết mục nào trong két được đi tới đó.
    pub url: WireUrl,
    /// Giao thức con server chọn.
    pub protocol: Option<String>,
    pub report: SendReport,
}

/// Kết quả của lần bắt tay không đi được tới đâu.
pub(super) fn not_sent(at: i64, error: ApiError) -> SendReport {
    SendReport {
        id: new_id(),
        at,
        state: SendState::NotSent,
        error: Some(match error.code {
            ErrorCode::Refused => Failure::certificate_file(error.message),
            _ => Failure::not_sent(&error.message),
        }),
        ..SendReport::default()
    }
}

/// Không mở được thì trả về kết quả của lần bắt tay, như của một lần gửi.
#[allow(clippy::result_large_err, clippy::too_many_arguments)]
pub(crate) async fn open(
    ctx: &Ctx,
    plan: &Plan,
    recorder: Arc<Recorder>,
    replies: &Replies,
    handshake: &Handshake,
    path: Option<String>,
    query: Vec<(String, String)>,
    stop: &Notify,
) -> Result<Opened, SendReport> {
    let at = now();
    let unsent = |error| not_sent(at, error);
    let space = ctx.space().map_err(unsent)?;
    let runner = space.runner(&ctx.app).map_err(unsent)?;
    let upgrade = Upgrade::new(handshake.headers(), path, query);
    replies.overheard.join(recorder.clone());
    let mut options = plan.options_among(ctx, replies);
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
    let request = &exchange.last().request;
    let Some(io) = upgrade.take() else {
        let typed_origin = request
            .headers
            .iter()
            .any(|header| header.name.eq_ignore_ascii_case("Origin"));
        if let Some(response) = &report.response {
            let why = refusal(response, typed_origin, &recorder.redactor());
            report.state = SendState::Failed;
            if matches!(response.status, 401 | 403) {
                report.stale = replies.vault.outside.drop_stale(&ctx.app);
            }
            report.error.get_or_insert_with(|| broken(why));
        }
        return Err(report);
    };
    let response = exchange.response();
    let headers = response.headers.iter();
    let headers = headers.map(|header| (header.name.as_str(), header.value.as_str()));
    match handshake.check(response.status, headers) {
        Ok(protocol) => {
            let sent = request.headers.iter();
            let mut asked = sent
                .filter(|header| header.name.eq_ignore_ascii_case("Sec-WebSocket-Protocol"))
                .flat_map(|header| header.value.split(','));
            if let Some(chosen) = &protocol
                && !asked.any(|one| one.trim() == chosen)
            {
                let warning =
                    format!("the server chose subprotocol “{chosen}”, which you did not request");
                report.warnings.push(warning);
            }
            Ok(Opened {
                io,
                url: request.url.clone(),
                protocol,
                report,
            })
        }
        Err(error) => {
            report.state = SendState::Failed;
            report.error = Some(broken(error.to_string()));
            Err(report)
        }
    }
}

fn broken(message: String) -> Failure {
    Failure {
        kind: FailureKind::Protocol,
        code: "ERR_WS_HANDSHAKE".into(),
        message,
        ..Failure::default()
    }
}

/// Vì sao server không chịu đổi sang WebSocket, và nên xem chỗ nào.
fn refusal(response: &ResponseView, typed_origin: bool, redactor: &Redactor) -> String {
    let status = response.status;
    let header = |name: &str| {
        let mut all = response.headers.iter();
        let found = all.find(|header| header.name.eq_ignore_ascii_case(name));
        found.map(|header| header.value.as_str())
    };
    match status {
        401 | 403 => {
            let mut why = format!(
                "the server refused the connection ({status}). Check the Authorization section"
            );
            if status == 403 && !typed_origin {
                why += ". Some servers require an Origin header";
            }
            why
        }
        426 => match header("Upgrade") {
            Some(wanted) => {
                format!("the server requires the {wanted} protocol (426), not WebSocket")
            }
            None => format!("the server returned {status} instead of opening a WebSocket"),
        },
        300..=399 => match header("Location") {
            Some(to) => format!(
                "the server returned {status}, redirecting to {}. Turn on redirects in Settings, or fix the address",
                redactor.url(to)
            ),
            None => format!("the server returned {status} instead of opening a WebSocket"),
        },
        500.. => format!("the server is failing ({status}), so no WebSocket was opened"),
        _ => format!("the server returned {status} instead of opening a WebSocket. Check the path"),
    }
}

#[cfg(test)]
mod tests;
