//! Cửa để giao diện đọc phần đang về và bảo ngừng nhận.

use s1post_runner::{Step, reason_phrase};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Live, is_text};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::{
        request::report::{Pair, ResponseView, mime},
        response::kind::ContentKind,
    },
    route::Route,
    space::lock,
};

/// Mỗi lần đọc trả về nhiều nhất chừng này byte.
const PART: usize = 1024 * 1024;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("request.stop", stop),
        Route::new("response.incoming", incoming),
        Route::new("response.tail", tail),
    ]
}

#[derive(Deserialize, TS)]
struct Stop {
    send: String,
}

/// Ngừng nhận và giữ phần đã có. `false` khi lần gửi đó đã xong.
async fn stop(ctx: Ctx, params: Stop) -> Result<bool, ApiError> {
    let live = ctx.app.responses().sending(&params.send);
    Ok(live.map(|live| live.halt.stop()).is_some())
}

#[derive(Deserialize, TS)]
struct ReadIncoming {
    id: String,
}

#[derive(Serialize, TS)]
struct IncomingView {
    turn: u32,
    /// Mili giây từ lúc gửi tới lúc có header.
    waited: f64,
    events: u64,
    /// Phần thân là chữ, đọc được bằng `response.tail`.
    textual: bool,
    response: ResponseView,
}

/// `null` khi đã nhận xong hoặc chưa có header.
async fn incoming(ctx: Ctx, params: ReadIncoming) -> Result<Option<IncomingView>, ApiError> {
    let Some(live) = ctx.app.responses().live(&params.id) else {
        return Ok(None);
    };
    let state = lock(&live.state);
    let Some(head) = &state.head else {
        return Ok(None);
    };
    let mime = mime(&head.headers);
    let kind = state.kind.unwrap_or_else(|| ContentKind::guess(&mime, b""));
    let headers = Pair::received(&head.headers, &state.redactor);
    let headers = headers
        .into_iter()
        .map(|pair| pair.without(&state.vaulted))
        .collect();
    Ok(Some(IncomingView {
        turn: state.turn,
        waited: head.elapsed.as_secs_f64() * 1000.0,
        events: state.events.events().len() as u64,
        textual: is_text(kind),
        response: ResponseView {
            status: head.status,
            reason: reason_phrase(head.status).to_owned(),
            headers,
            language: kind,
            mime,
            size: state.bytes,
            body_bytes: state.bytes,
            ..ResponseView::default()
        },
    }))
}

#[derive(Deserialize, TS)]
struct ReadTail {
    id: String,
    /// Byte đầu tiên muốn đọc, lấy từ `next` của lần trước.
    from: usize,
}

#[derive(Serialize, TS)]
struct Tail {
    turn: u32,
    text: String,
    next: usize,
    /// Còn chữ chưa đọc.
    more: bool,
}

/// `null` khi đã nhận xong, lúc đó đọc như response thường.
async fn tail(ctx: Ctx, params: ReadTail) -> Result<Option<Tail>, ApiError> {
    let Some(live) = ctx.app.responses().live(&params.id) else {
        return Ok(None);
    };
    let state = lock(&live.state);
    let mut from = params.from.min(state.shown.len());
    while !state.shown.is_char_boundary(from) {
        from -= 1;
    }
    let mut to = from.saturating_add(PART).min(state.shown.len());
    while !state.shown.is_char_boundary(to) {
        to -= 1;
    }
    Ok(Some(Tail {
        turn: state.turn,
        text: state.shown[from..to].to_owned(),
        next: to,
        more: to < state.shown.len(),
    }))
}

impl Ctx {
    pub(in crate::domain::request) fn report_incoming(&self, live: &Live) {
        if let Some(step) = live.step() {
            let connecting = match step {
                Step::Connecting { to } => Some(to),
                Step::Waiting => None,
            };
            let send = live.send.clone();
            self.app.emit(None, AppEvent::Sending { send, connecting });
        }
        if let Some(progress) = live.news() {
            let event = AppEvent::Receiving {
                send: live.send.clone(),
                id: live.id.clone(),
                turn: progress.turn,
                status: progress.status,
                bytes: progress.bytes,
                events: progress.events,
                done: progress.done,
            };
            // Cửa sổ gửi có thể đang mở workspace khác. Nó nhận ra lần gửi của mình nhờ `send`.
            self.app.emit(None, event);
        }
    }
}
