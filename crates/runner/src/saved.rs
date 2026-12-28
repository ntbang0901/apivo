use std::{fmt, sync::Arc};

use async_trait::async_trait;
use s1post_script::Clock;

use crate::{event::ItemReport, responses::Answer};

/// Saved requests outside the running collection and responses of earlier sends. The CLI has only one
/// collection, so it needs none.
#[async_trait]
pub trait SavedRequests: Send + Sync + fmt::Debug {
    /// The latest response of a request, including one in the running collection. `request` is an ID, a
    /// name, or `name #start-of-ID`.
    async fn latest(&self, request: &str) -> Result<Option<Answer>, String>;

    /// Sends a request outside the running collection and waits for the result.
    async fn send(&self, request: &str, errand: Errand) -> Result<Arc<ItemReport>, String>;
}

/// The longest chain of requests waiting for each other. Each level costs stack, and overflowing it takes down the app.
const MAX_WAITING: usize = 10;

/// Why an extra request has to be sent.
#[derive(Clone, Debug, Default)]
pub struct Errand {
    /// IDs of the requests waiting for it, outermost first. If it needs one of them, none can ever
    /// finish.
    pub waiting: Vec<String>,
    /// Sent to get a token rather than to see the response.
    pub for_token: bool,
    /// Keys of the tokens this chain is currently logging in to get.
    pub(crate) logins: Vec<String>,
    /// The clock of the script waiting for this send. Stop it while asking the user.
    pub clock: Option<Clock>,
}

impl Errand {
    pub(crate) fn with(mut self, waiting: &str) -> Self {
        self.waiting.push(waiting.to_owned());
        self
    }

    /// The error is why no more requests may be sent for this waiting chain.
    pub(crate) fn may_grow(&self) -> Result<(), String> {
        if self.waiting.len() < MAX_WAITING {
            return Ok(());
        }
        Err(format!(
            "requests are waiting on each other more than {MAX_WAITING} levels deep"
        ))
    }
}
