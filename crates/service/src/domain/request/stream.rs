//! Response đang về: phần thân được giữ ở phía Rust và che như khi đã nhận xong. Giao diện nhận sự kiện
//! báo có thêm, rồi đọc phần mới qua `response.tail` và `response.events`.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use bytes::Bytes;
use s1post_http::{Halt, HttpError};
use s1post_inspect::sse;
use s1post_runner::{Follower, Head, Redactor, reason_phrase};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::report::{Pair, ResponseView, mime};
use crate::{
    ApiError, AppEvent, ctx::Ctx, domain::response::kind::ContentKind, route::Route, space::lock,
};

/// Cách nhau ít nhất chừng này giữa hai lần báo, để trang không phải vẽ lại theo từng đoạn.
pub(super) const EVERY: Duration = Duration::from_millis(80);
/// Mỗi lần đọc trả về nhiều nhất chừng này byte.
const PART: usize = 1024 * 1024;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("request.stop", stop),
        Route::new("response.incoming", incoming),
        Route::new("response.tail", tail),
    ]
}

/// Vì sao phần thân không trọn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CutBy {
    /// Người dùng bấm dừng.
    Stopped,
    /// Đứt kết nối hoặc server trả sai giữa chừng.
    Broken,
    Timeout,
    TooLarge,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CutView {
    pub by: CutBy,
    pub reason: String,
}

pub(crate) struct Live {
    /// Tên của response trong bộ nhớ, giữ nguyên khi đã nhận xong.
    pub id: String,
    /// Lần gửi đang chạy.
    pub send: String,
    halt: Arc<Halt>,
    state: Mutex<Incoming>,
}

#[derive(Default)]
struct Incoming {
    /// Tăng mỗi lần có lượt mới, lúc đó phần đã đọc trước phải bỏ.
    turn: u32,
    head: Option<Head>,
    head_at: Option<Instant>,
    kind: Option<ContentKind>,
    bytes: u64,
    /// Byte của một ký tự còn thiếu.
    broken: Vec<u8>,
    /// Đuôi chữ có thể là nửa đầu của một giá trị phải che, nên chưa cho ra.
    held: String,
    /// Chữ đã che, chỉ dài thêm.
    shown: String,
    events: sse::Reader,
    /// Mỗi sự kiện về sau header bao nhiêu mili giây.
    arrivals: Vec<u32>,
    cut: Option<CutView>,
    redactor: Redactor,
    vaulted: Redactor,
    /// Đã đổi từ lần báo trước.
    changed: bool,
    /// Đã nhận xong phần thân.
    done: bool,
}

/// Phần đã nhận, tới lúc hỏi.
pub(crate) struct Progress {
    pub turn: u32,
    pub status: u16,
    pub bytes: u64,
    pub events: u64,
    pub done: bool,
}

impl Live {
    pub fn new(id: String, send: String) -> Self {
        Self {
            id,
            send,
            halt: Arc::default(),
            state: Mutex::default(),
        }
    }

    /// Những gì phải che, biết trước khi có response.
    pub fn veil(&self, redactor: Redactor, vaulted: Redactor) {
        let mut state = lock(&self.state);
        (state.redactor, state.vaulted) = (redactor, vaulted);
    }

    /// `None` khi chưa có header, hoặc không có gì mới từ lần gọi trước.
    pub fn news(&self) -> Option<Progress> {
        let mut state = lock(&self.state);
        let status = state.head.as_ref()?.status;
        std::mem::take(&mut state.changed).then(|| Progress {
            turn: state.turn,
            status,
            bytes: state.bytes,
            events: state.events.events().len() as u64,
            done: state.done,
        })
    }

    /// Hết nhận: cho ra phần còn giữ lại, trả về lúc về của các sự kiện và vì sao không trọn.
    pub fn end(&self) -> (Vec<u32>, Option<CutView>) {
        let mut state = lock(&self.state);
        state.finish();
        (std::mem::take(&mut state.arrivals), state.cut.take())
    }

    pub fn events<T>(&self, read: impl FnOnce(&[sse::Event], &[u32]) -> T) -> T {
        let state = lock(&self.state);
        read(state.events.events(), &state.arrivals)
    }
}

impl Incoming {
    /// Cho ra phần còn giữ lại. Gọi lại lần nữa cũng không sao.
    fn finish(&mut self) {
        let held = std::mem::take(&mut self.held);
        self.show(&held);
        if self.kind == Some(ContentKind::Events) {
            self.events.finish();
            self.stamp();
        }
    }

    fn show(&mut self, text: &str) {
        self.shown.push_str(text);
        if self.kind == Some(ContentKind::Events) {
            self.events.push(text);
            self.stamp();
        }
    }

    fn stamp(&mut self) {
        let since = self.head_at.map_or(Duration::ZERO, |at| at.elapsed());
        let since = u32::try_from(since.as_millis()).unwrap_or(u32::MAX);
        self.arrivals.resize(self.events.events().len(), since);
    }

    fn take(&mut self, chunk: &[u8]) {
        self.broken.extend_from_slice(chunk);
        let bytes = std::mem::take(&mut self.broken);
        let mut rest = bytes.as_slice();
        let mut text = std::mem::take(&mut self.held);
        loop {
            match std::str::from_utf8(rest) {
                Ok(all) => break text.push_str(all),
                Err(error) => {
                    let (good, bad) = rest.split_at(error.valid_up_to());
                    text.push_str(&String::from_utf8_lossy(good));
                    let Some(length) = error.error_len() else {
                        self.broken = bad.to_vec();
                        break;
                    };
                    text.push(char::REPLACEMENT_CHARACTER);
                    rest = &bad[length..];
                }
            }
        }
        let text = self.vaulted.known(&text).into_owned();
        // Giá trị phải che có thể nằm vắt qua hai đoạn.
        let mut ready = text
            .len()
            .saturating_sub(self.vaulted.longest().saturating_sub(1));
        while !text.is_char_boundary(ready) {
            ready -= 1;
        }
        self.show(&text[..ready]);
        self.held = text[ready..].to_owned();
    }
}

fn is_text(kind: ContentKind) -> bool {
    use ContentKind as K;
    !matches!(
        kind,
        K::Image | K::Audio | K::Video | K::Pdf | K::Binary | K::MsgPack
    )
}

impl Follower for Live {
    fn halt(&self) -> Arc<Halt> {
        self.halt.clone()
    }

    fn head(&self, head: Head) {
        let mut state = lock(&self.state);
        *state = Incoming {
            turn: state.turn + 1,
            head: Some(head),
            head_at: Some(Instant::now()),
            redactor: std::mem::take(&mut state.redactor),
            vaulted: std::mem::take(&mut state.vaulted),
            changed: true,
            ..Incoming::default()
        };
    }

    fn chunk(&self, chunk: Bytes) {
        let mut state = lock(&self.state);
        state.bytes += chunk.len() as u64;
        state.changed = true;
        let state = &mut *state;
        let kind = *state.kind.get_or_insert_with(|| {
            let declared = state.head.as_ref().map(|head| mime(&head.headers));
            ContentKind::guess(&declared.unwrap_or_default(), &chunk)
        });
        if is_text(kind) {
            state.take(&chunk);
        }
    }

    fn cut(&self, error: &HttpError) {
        let by = match error {
            HttpError::Stopped => CutBy::Stopped,
            HttpError::Timeout { .. } => CutBy::Timeout,
            HttpError::BodyTooLarge { .. } => CutBy::TooLarge,
            _ => CutBy::Broken,
        };
        lock(&self.state).cut = Some(CutView {
            by,
            reason: error.to_string(),
        });
    }

    fn done(&self) {
        let mut state = lock(&self.state);
        state.finish();
        (state.done, state.changed) = (true, true);
    }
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
    pub(super) fn report_incoming(&self, live: &Live) {
        if let Some(progress) = live.news() {
            self.emit(AppEvent::Receiving {
                send: live.send.clone(),
                id: live.id.clone(),
                turn: progress.turn,
                status: progress.status,
                bytes: progress.bytes,
                events: progress.events,
                done: progress.done,
            });
        }
    }
}
