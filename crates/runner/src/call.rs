//! Non-HTTP calls such as gRPC. The engine handles variables, the vault, questions, auth and limits as
//! for any request; speaking the protocol is up to a [`Caller`] registered by the host.

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use bytes::Bytes;
use s1post_core::{Auth, Connection, Headers, Scopes, WireUrl};
use s1post_http::{Client, HttpError, SendOptions};
use s1post_model::{Param, RequestDef};
use serde_json::Value;
use tokio::sync::{Notify, mpsc};

use crate::{Items, item::Turn, session::Session};

#[async_trait]
pub trait Caller: Send + Sync + fmt::Debug {
    /// Matches [`s1post_model::CallDef::kind`] of the items it can call.
    fn kind(&self) -> &'static str;

    async fn call(&self, call: Call) -> Result<Answer, CallError>;
}

pub struct Call {
    /// The item's document with every string substituted except `raw`.
    pub doc: Value,
    /// Text with variables still in it. Substitute with [`Call::fill`] right when it is used.
    pub raw: Vec<String>,
    pub url: String,
    /// The item's headers, substituted.
    pub headers: Vec<(String, String)>,
    /// Substituted, with the token already obtained when the type needs one.
    pub auth: Option<Auth>,
    pub client: Client,
    pub options: SendOptions,
    /// Vault items that went into the address, headers or auth.
    pub gate: Items,
    pub fill: Fill,
    /// `None` when nobody watches and controls, as in a collection run.
    pub viewer: Option<Viewer>,
}

/// Substitutes a piece of text at any point of a call, the same way a request does.
#[derive(Clone)]
pub struct Fill {
    pub(crate) session: Arc<Session>,
    pub(crate) step: usize,
    pub(crate) turn: Turn,
    pub(crate) scopes: Scopes,
}

pub struct Filled {
    pub text: String,
    /// Vault items that put a value into this text.
    pub items: Items,
}

impl Fill {
    pub async fn text(&self, text: &str) -> Result<Filled, String> {
        let def = RequestDef {
            method: "POST".into(),
            headers: vec![Param {
                key: "x".into(),
                value: Some(text.to_owned()),
                ..Param::default()
            }],
            ..RequestDef::default()
        };
        let step = &self.session.steps[self.step];
        let (filled, items) = self
            .session
            .substitute(step, self.turn.clone(), self.scopes.clone(), &def)
            .await?;
        if !filled.failed.is_empty() {
            return Err(filled.failed.join("\n"));
        }
        // A message written after Invoke can carry new questions; sending `{{?…}}` as is would be wrong.
        if let Some(name) = filled.unanswered.first() {
            return Err(format!(
                "question {name} has no answer yet; invoke again to answer it"
            ));
        }
        let value = filled.def.headers.into_iter().next();
        Ok(Filled {
            text: value.and_then(|header| header.value).unwrap_or_default(),
            items: Items::new(items),
        })
    }
}

/// Whoever watches and controls one call.
#[derive(Clone)]
pub struct Viewer {
    live: Arc<dyn Live>,
    stop: Arc<Notify>,
    /// Taken by the call when it starts.
    inbox: Arc<Mutex<Option<mpsc::UnboundedReceiver<Say>>>>,
}

impl Viewer {
    /// Also returns the sender of commands into the call.
    pub fn new(live: Arc<dyn Live>, stop: Arc<Notify>) -> (Self, mpsc::UnboundedSender<Say>) {
        let (say, inbox) = mpsc::unbounded_channel();
        let viewer = Self {
            live,
            stop,
            inbox: Arc::new(Mutex::new(Some(inbox))),
        };
        (viewer, say)
    }

    pub fn tell(&self, signal: Signal<'_>) {
        self.live.on(signal);
    }

    /// Waits until the user presses Cancel.
    pub async fn stopped(&self) {
        self.stop.notified().await;
    }

    pub fn take_inbox(&self) -> Option<mpsc::UnboundedReceiver<Say>> {
        self.inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl fmt::Debug for Viewer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Viewer")
    }
}

/// What the user does while a stream is open.
#[derive(Debug, PartialEq, Eq)]
pub enum Say {
    /// The text of a message, variables not yet replaced.
    Message(String),
    Finish,
}

pub trait Live: Send + Sync {
    fn on(&self, signal: Signal<'_>);
}

/// Events during a call, reported to the viewer as they happen.
#[derive(Debug)]
pub enum Signal<'a> {
    Opened {
        url: &'a WireUrl,
        /// The headers that were sent.
        sent: &'a Headers,
        connection: &'a Connection,
    },
    /// The server's headers.
    Answered { headers: &'a Headers },
    Message {
        outgoing: bool,
        text: &'a str,
        /// Bytes on the wire.
        size: u64,
    },
    /// Stream events: end of sending, close.
    Notice(&'a str),
}

/// The result of a call that reached the server.
#[derive(Clone, Debug)]
pub struct Answer {
    /// The protocol's own part, for the UI and reports.
    pub view: Value,
    /// What was received, viewable like a response body.
    pub body: Bytes,
    pub url: WireUrl,
    pub sent: Headers,
    pub headers: Headers,
    pub trailers: Headers,
    pub connection: Option<Connection>,
    pub dns: Option<Duration>,
    pub tcp: Option<Duration>,
    pub tls: Option<Duration>,
    pub first_byte: Option<Duration>,
    pub total: Duration,
    pub notes: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CallError {
    /// The call is still invalid, so it did not go out.
    #[error("{0}")]
    NotSent(String),
    #[error(transparent)]
    Failed(#[from] HttpError),
}
