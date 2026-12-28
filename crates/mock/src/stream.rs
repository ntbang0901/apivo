//! A streamed answer: code writes into one end, the connection sends from the other.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};

use bytes::Bytes;
use tokio::sync::mpsc;

/// When the caller reads slowly and the pending part exceeds this, the connection is cut so the mock's memory does not swell.
const MOST_WAITING: usize = 64 << 20;

/// The connection was closed without an answer.
#[derive(Debug, thiserror::Error)]
#[error("close the connection")]
pub struct Closed;

#[derive(Debug)]
pub(crate) enum Refused {
    /// The caller has left.
    Gone,
    /// The caller read too slowly, so the connection was cut.
    TooSlow,
}

pub(crate) struct Sending {
    parts: mpsc::UnboundedSender<Option<Bytes>>,
    waiting: Arc<AtomicUsize>,
}

/// The receiving end of a streamed answer.
#[derive(Debug)]
pub struct Parts {
    /// `None` means cut off midway.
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
