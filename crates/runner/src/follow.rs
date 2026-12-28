//! Hands the response of the request being sent to whoever wants to see it before it completes.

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

/// Headers of the response that just arrived.
#[derive(Clone, Debug)]
pub struct Head {
    pub status: u16,
    pub headers: Headers,
    /// Since this exchange started sending.
    pub elapsed: Duration,
}

/// Where a send is while there is nothing to receive yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Connecting to this `host:port`.
    Connecting { to: String },
    /// Connected and sending, or sent and waiting for an answer.
    Waiting,
}

/// The progressive viewer. Called in the middle of receiving, so it must be fast.
pub trait Follower: Send + Sync {
    /// Pressing it stops receiving; what arrived is still the response.
    fn halt(&self) -> Arc<Halt>;
    /// Moved to another step before any header.
    fn step(&self, _: Step) {}
    /// Called again for a new exchange, such as a Digest resend: drop what arrived before.
    fn head(&self, head: Head);
    /// A piece of decompressed body.
    fn chunk(&self, chunk: Bytes);
    /// The body is incomplete: stopped by the user, connection lost, timeout or a limit.
    fn cut(&self, error: &HttpError);
    /// Nothing left to receive, though the send may still be running scripts.
    fn done(&self);
}

pub(crate) struct Relay {
    follower: Arc<dyn Follower>,
    started: Instant,
    follows_redirects: bool,
    /// Receiving the body of a redirect that will be followed.
    skipping: AtomicBool,
    /// The final response headers were given to the viewer.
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

    /// After an error while the body was arriving, what was received is the response, not a failed send.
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

/// Errors that only truncate the body without corrupting what is there.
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
