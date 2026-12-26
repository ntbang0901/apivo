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
mod lanes;
mod logins;
mod multipart;
mod node_error;
mod options;
mod ordered;
mod payload;
mod plan;
mod random;
mod redact;
mod reminders;
mod run;
mod session;
mod settings;
mod variables;
mod view;

pub use content_type::content_type;
pub use event::{
    Delivery, Event, ItemOutcome, ItemReport, Lane, Listener, Reveal, ScriptCount, ScriptFailure,
    SendFailure, Source, TestReport, hops,
};
pub use files::{FileAccess, FileError, decode_base64};
pub use item::{Answer, Retested};
pub use options::{AwsSource, Limits, Parallel, Pick, Retry, RunOptions, RunnerConfig};
pub use ordered::Ordered;
pub use plan::{ItemInfo, PlanError, Selection, count_requests, items};
pub use redact::{MASK, Redactor};
pub use run::{RunEnd, RunOutcome, Runner, RunnerError};
pub use view::{reason_phrase, status_text};
