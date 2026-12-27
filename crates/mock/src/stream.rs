//! Câu trả lời chảy dần: code ghi vào một đầu, kết nối gửi đi ở đầu kia.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};

use bytes::Bytes;
use tokio::sync::mpsc;

/// Bên gọi đọc chậm mà phần đang chờ gửi vượt chừng này thì kết nối bị cắt, để mock không phình bộ nhớ.
const MOST_WAITING: usize = 64 << 20;

/// Kết nối bị đóng mà không trả lời.
#[derive(Debug, thiserror::Error)]
#[error("đóng kết nối")]
pub struct Closed;

#[derive(Debug)]
pub(crate) enum Refused {
    /// Bên gọi đã đi.
    Gone,
    /// Bên gọi đọc quá chậm nên kết nối bị cắt.
    TooSlow,
}

pub(crate) struct Sending {
    parts: mpsc::UnboundedSender<Option<Bytes>>,
    waiting: Arc<AtomicUsize>,
}

/// Đầu nhận của một câu trả lời chảy dần.
#[derive(Debug)]
pub struct Parts {
    /// `None` là bị cắt giữa chừng.
    parts: mpsc::UnboundedReceiver<Option<Bytes>>,
    waiting: Arc<AtomicUsize>,
}

pub(crate) fn stream() -> (Sending, Parts) {
    let (sender, parts) = mpsc::unbounded_channel();
    let waiting = Arc::<AtomicUsize>::default();
    let sending = Sending {
        parts: sender,
        waiting: waiting.clone(),
    };
    (sending, Parts { parts, waiting })
}

impl Sending {
    pub fn send(&self, part: Bytes) -> Result<(), Refused> {
        let waiting = self.waiting.fetch_add(part.len(), Ordering::Relaxed) + part.len();
        if waiting > MOST_WAITING {
            let _ = self.parts.send(None);
            return Err(Refused::TooSlow);
        }
        self.parts.send(Some(part)).map_err(|_| Refused::Gone)
    }

    pub fn is_closed(&self) -> bool {
        self.parts.is_closed()
    }
}

impl Parts {
    pub(crate) fn poll(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Bytes, Closed>>> {
        self.parts.poll_recv(context).map(|part| match part? {
            Some(part) => {
                self.waiting.fetch_sub(part.len(), Ordering::Relaxed);
                Some(Ok(part))
            }
            None => Some(Err(Closed)),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::future::poll_fn;

    use super::{MOST_WAITING, Refused, stream};

    #[tokio::test]
    async fn only_what_still_waits_counts_and_a_slow_reader_is_told() {
        let part = bytes::Bytes::from(vec![0; MOST_WAITING / 2]);
        let (sending, mut parts) = stream();
        for _ in 0..5 {
            sending.send(part.clone()).unwrap();
            assert!(poll_fn(|at| parts.poll(at)).await.unwrap().is_ok());
        }
        sending.send(part.clone()).unwrap();
        sending.send(part.clone()).unwrap();
        assert!(matches!(sending.send(part), Err(Refused::TooSlow)));
        for is_whole in [true, true, false] {
            let next = poll_fn(|at| parts.poll(at)).await.unwrap();
            assert_eq!(next.is_ok(), is_whole);
        }
        drop(parts);
        assert!(sending.is_closed());
    }
}
