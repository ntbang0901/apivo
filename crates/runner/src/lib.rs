//! Chạy collection: script, biến, xác thực, gửi, test, vòng lặp.
//!
//! Crate này ghép các crate khác lại và chỉ báo ra ngoài bằng [`Event`]. Dòng lệnh, báo cáo và giao
//! diện cùng nghe các sự kiện đó nên luôn cho cùng một kết quả.

mod comments;
mod content_type;
mod draft;
mod event;
mod files;
mod host;
mod item;
mod logins;
mod multipart;
mod node_error;
mod options;
mod payload;
mod plan;
mod questions;
mod random;
mod redact;
mod reminders;
mod responses;
mod run;
mod session;
mod settings;
mod variables;
mod view;

pub use content_type::content_type;
pub use event::{
    Delivery, Event, ItemOutcome, ItemReport, Listener, Reveal, ScriptCount, ScriptFailure,
    SendFailure, Source, TestReport, hops,
};
pub use files::{FileAccess, FileError, decode_base64};
pub use options::{AwsSource, Limits, Retry, RunOptions, RunnerConfig};
pub use plan::{ItemInfo, PlanError, Selection, count_requests, items};
pub use questions::questions;
pub use redact::{MASK, Redactor};
pub use responses::{Answer, Responses, plain_name, split_key};
pub use run::{RunEnd, RunOutcome, Runner, RunnerError};
pub use view::{reason_phrase, status_text};
