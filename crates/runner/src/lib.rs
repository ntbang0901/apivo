//! Runs collections: scripts, variables, auth, sending, tests, iterations.
//!
//! This crate ties the others together and reports only through [`Event`]. CLI, reports and UI listen
//! to the same events, so they always agree.

pub mod call;
mod called;
mod comments;
mod content_type;
mod cookie_gate;
mod datasets;
mod draft;
mod event;
mod files;
mod fill;
mod follow;
mod host;
mod item;
mod lanes;
mod logins;
mod multipart;
mod node_error;
mod options;
mod ordered;
mod payload;
mod plan;
mod questions;
mod random;
mod redact;
mod reminders;
mod responses;
mod rows;
mod run;
mod saved;
mod seal;
mod session;
mod settings;
mod tokens;
mod variables;
mod vault;
mod view;

pub use apivo_dynamic::expression::Resend;
pub use apivo_http::Detour;
/// So a [`RunOptions::guard`] can be written without another dependency.
pub use apivo_http::{Barred, Guard};
pub use apivo_script::{DatasetAsked, DatasetQuery};
/// So [`SavedRequests`] can be implemented without another dependency.
pub use async_trait::async_trait;
pub use content_type::content_type;
pub use cookie_gate::CookieGate;
pub use datasets::{Batch, Cursor, Datasets, Opened};
pub use event::{
    Delivery, Event, ItemOutcome, ItemReport, Lane, Listener, QueryReport, Reveal, ScriptCount,
    ScriptFailure, SendFailure, Source, TestReport, hops,
};
pub use files::{FileAccess, FileError, decode_base64};
pub use fill::{FilledDoc, Items};
pub use follow::{Follower, Head, Step};
pub use item::{Replay, Retested};
pub use options::{AwsSource, Limits, Parallel, Pick, Retry, RunOptions, RunnerConfig};
pub use ordered::Ordered;
pub use plan::{ItemInfo, PlanError, Selection, items, places};
pub use questions::{Ahead, Outside, ahead, questions};
pub use redact::{MASK, Redactor};
pub use responses::{Answer, plain_name, split_key};
pub use rows::{Beyond, DataRows, Rows};
pub use run::{RunEnd, RunOutcome, Runner, RunnerError};
pub use saved::{Errand, SavedRequests};
pub use seal::Seal;
pub use tokens::{
    AWS_V4, CliSession, Desk, LOGIN_NEEDED, LOGIN_REQUEST, MemoryTokens, NO_KEYS, NO_TOKEN,
    TokenError, TokenInfo, TokenOrigin, TokenStore, Tokens, Want, aws_profile_of,
};
pub use vault::{HostRule, LoginSecrets, ScriptAsker, VAULT_PREFIX, Vault, VaultSecret, allows};
pub use view::{reason_phrase, status_text};
