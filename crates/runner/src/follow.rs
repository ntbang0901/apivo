//! Đưa dần response của chính request đang gửi cho bên muốn xem trước khi nhận xong.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use bytes::Bytes;
use s1post_core::{Exchange, Headers};
use s1post_http::{Halt, HttpError, Observer, Progress, SendError};

/// Header của response vừa về.
#[derive(Clone, Debug)]
pub struct Head {
    pub status: u16,
    pub headers: Headers,
    /// Tính từ lúc bắt đầu gửi lượt này.
    pub elapsed: Duration,
}

/// Lần gửi đang ở đâu khi chưa có gì để nhận.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Đang mở kết nối tới `máy:cổng` này.
    Connecting { to: String },
    /// Đã nối được và đang gửi, hoặc gửi xong và đợi trả lời.
    Waiting,
}

/// Bên xem dần. Các hàm chạy ngay giữa lúc nhận nên phải nhanh.
pub trait Follower: Send + Sync {
    /// Bấm thì ngừng nhận, phần đã nhận vẫn là response.
    fn halt(&self) -> Arc<Halt>;
    /// Vừa sang bước khác trước khi có header.
    fn step(&self, _: Step) {}
    /// Gọi lại khi có lượt mới, ví dụ gửi lại vì Digest: phần nhận trước đó bỏ đi.
    fn head(&self, head: Head);
    /// Một đoạn body đã giải nén.
    fn chunk(&self, chunk: Bytes);
    /// Body không trọn: người dùng dừng, đứt kết nối, hết giờ hay chạm giới hạn.
    fn cut(&self, error: &HttpError);
    /// Không còn gì để nhận, nhưng lần gửi có thể còn chạy script.
    fn done(&self);
}

pub(crate) struct Relay {
    follower: Arc<dyn Follower>,
    started: Instant,
    follows_redirects: bool,
    /// Đang nhận body của một lượt redirect sẽ được đi tiếp.
    skipping: AtomicBool,
    /// Đã đưa header của response cuối cho bên xem.
    heard: AtomicBool,
}

impl Relay {
    pub fn new(follower: Arc<dyn Follower>, follows_redirects: bool) -> Self {
        Self {
            follower,
            started: Instant::now(),
            follows_redirects,
            skipping: AtomicBool::new(false),
            heard: AtomicBool::new(false),
        }
    }

    /// Lỗi giữa chừng khi body đang về thì phần đã nhận là response, không phải một lần gửi hỏng.
    pub fn salvage(&self, error: Box<SendError>) -> Result<Exchange, Box<SendError>> {
        let partial = self.heard.load(Ordering::Relaxed)
            && is_cut(&error.error)
            && error.hops.last().is_some_and(|hop| hop.response.is_some());
        if !partial {
            return Err(error);
        }
        self.follower.cut(&error.error);
        let SendError { error, hops } = *error;
        Exchange::new(hops).ok_or_else(|| {
            Box::new(SendError {
                error,
                hops: vec![],
            })
        })
    }
}

/// Lỗi chỉ làm body thiếu phần sau, không làm phần đã có sai.
fn is_cut(error: &HttpError) -> bool {
    use HttpError as E;
    matches!(
        error,
        E::Stopped
            | E::Closed
            | E::Io(_)
            | E::Protocol(_)
            | E::Timeout { .. }
            | E::BodyTooLarge { .. }
    )
}

impl Observer for Relay {
    fn on_progress(&self, progress: Progress) {
        match progress {
            Progress::Connecting { to } => self.follower.step(Step::Connecting { to }),
            Progress::Sending => self.follower.step(Step::Waiting),
            Progress::Started { status, headers } => {
                let goes_on = self.follows_redirects
                    && (300..400).contains(&status)
                    && headers.get("Location").is_some();
                self.skipping.store(goes_on, Ordering::Relaxed);
                self.heard.store(!goes_on, Ordering::Relaxed);
                if !goes_on {
                    self.follower.head(Head {
                        status,
                        headers,
                        elapsed: self.started.elapsed(),
                    });
                }
            }
            Progress::Chunk(chunk) => {
                if !self.skipping.load(Ordering::Relaxed) {
                    self.follower.chunk(chunk);
                }
            }
        }
    }
}
