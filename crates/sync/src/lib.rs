//! Luật đồng bộ một workspace với server, và máy trạng thái chạy chúng.
//!
//! Crate này không tự gọi mạng và không tự mở file: [`Engine`] đưa ra lời gọi cần gửi rồi nhận câu
//! trả lời, còn mọi việc với đĩa đi qua [`Disk`]. App, dòng lệnh và bài mô phỏng nhờ vậy chạy đúng
//! một bản luật.
//!
//! Mỗi chú thích "vì sao" ở đây là một lần đã mất chữ trong mô phỏng. Đừng gọn chúng lại.

mod beside;
mod engine;
mod files;
mod ops;
mod plan;
mod rules;
mod state;

pub use beside::{Beside, FILE, file_id};
pub use engine::{Call, Change, ChangeKind, Engine, Heard, Report, Step, Why};
pub use files::Tracked;
pub use ops::operations;
pub use plan::{Plan, reconcile, top_down};
pub use rules::Notes;
#[cfg(feature = "broken-rules")]
pub use rules::break_rule;
pub use state::{
    Applying, Asking, Base, Delta, Disk, GLOBALS, Head, Held, MANIFEST, Node, Reason, Refusal,
    Refused, Snapshot, State, Trouble,
};
