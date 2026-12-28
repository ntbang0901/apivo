//! A response still arriving: the body stays in Rust, masked as when complete. The UI gets events
//! that there is more and reads new parts with `response.tail` and `response.events`.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use bytes::Bytes;
use s1post_http::{Halt, HttpError};
use s1post_inspect::{charset, sse};
use s1post_runner::{Follower, Head, Redactor, Step};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::report::mime;
use crate::{domain::response::kind::ContentKind, route::Route, space::lock};

/// Minimum gap between two notifications, so the page does not redraw per chunk.
pub(super) const EVERY: Duration = Duration::from_millis(80);

mod routes;

pub(super) fn routes() -> Vec<Route> {
    routes::routes()
}

/// Why the body is incomplete.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CutBy {
    /// The user pressed stop.
    Stopped,
    /// Connection lost or the server answered wrongly midway.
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
    /// Name of the response in memory, kept once complete.
    pub id: String,
    /// The running send.
    pub send: String,
    halt: Arc<Halt>,
    state: Mutex<Incoming>,
}

#[derive(Default)]
struct Incoming {
    /// Bumped on each new attempt; what was read before must be dropped.
    turn: u32,
    /// A step moved to but not reported yet.
    step: Option<Step>,
    head: Option<Head>,
    head_at: Option<Instant>,
    kind: Option<ContentKind>,
    bytes: u64,
    /// Set from the first chunk, since charset detection uses all content.
    reader: Option<charset::Reader>,
    /// The text tail may start a value to mask, so it is held back.
    held: String,
    /// Masked text, only grows.
    shown: String,
    events: sse::Reader,
    /// Milliseconds after headers for each event.
    arrivals: Vec<u32>,
    cut: Option<CutView>,
    redactor: Redactor,
    vaulted: Redactor,
    /// Changed since the last notification.
    changed: bool,
    /// The body is complete.
    done: bool,
}

/// What has arrived, as of asking.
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

    /// What must be masked, known before the response.
    pub fn veil(&self, redactor: Redactor, vaulted: Redactor) {
        let mut state = lock(&self.state);
        (state.redactor, state.vaulted) = (redactor, vaulted);
    }

    /// A step moved to since last asked, while no header yet.
    pub fn step(&self) -> Option<Step> {
        let mut state = lock(&self.state);
        let step = state.step.take()?;
        Some(match step {
            Step::Connecting { to } => Step::Connecting {
                to: state.vaulted.known(&state.redactor.text(&to)).into_owned(),
            },
            Step::Waiting => Step::Waiting,
        })
    }

    /// `None` when no header yet, or nothing new since the last call.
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

    /// Receiving is over: release what is held, return event times and why it was incomplete.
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
    /// Releases what is held. Calling again is harmless.
    fn finish(&mut self) {
        let rest = self.reader.take().map(charset::Reader::finish);
        self.held.push_str(&rest.unwrap_or_default());
        let last = std::mem::take(&mut self.held);
        let last = self.vaulted.known(&last).into_owned();
        self.show(&last);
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
        let Self { reader, head, .. } = self;
        let reader = reader.get_or_insert_with(|| {
            let declared = head
                .as_ref()
                .and_then(|head| head.headers.get("content-type"));
            charset::Reader::new(charset::detect(declared.unwrap_or_default(), chunk).0)
        });
        self.held.push_str(&reader.push(chunk));
        let mut text = self.vaulted.known(&self.held).into_owned();
        let mut ready = text.len() - self.vaulted.unfinished(&text);
        while !text.is_char_boundary(ready) {
            ready -= 1;
        }
        self.held = text.split_off(ready);
        self.show(&text);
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

    fn step(&self, step: Step) {
        let mut state = lock(&self.state);
        if state.head.is_none() {
            state.step = Some(step);
        }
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
