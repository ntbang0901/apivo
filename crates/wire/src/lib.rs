//! Phần app, dòng lệnh và server cùng hiểu: hình dạng gói tin, dạng lỗi, và luật nhận hay từ chối
//! một thay đổi. Không đụng đĩa hay mạng, nên server thật và bài mô phỏng chạy đúng một bản luật.
//!
//! Mọi khóa JSON là camelCase.

mod account;
mod error;
mod exchange;
mod history;
mod item;
mod judge;

pub use account::{
    AccountInfo, AccountKind, AuditLine, ClientKind, CurrentKey, Hello, KeyInfo, KeyLimits, Login,
    Me, NewKey, RoleInfo, SessionInfo, SignedIn, TeamInfo, WorkspaceInfo,
};
pub use error::{ErrorBody, ErrorCode, ErrorInfo};
pub use exchange::{Answer, At, News, Page, Pull, Push, Recalled, Remote};
pub use history::{Epoch, Feed, Head, Version, shared_until};
pub use item::{Asked, Content, Op, Outcome, Place, Question, digest, fault, holds_secret};
pub use judge::{Rights, Row, Tree, Verdict, Want, judge};

/// Trần của một gói đẩy và một trang kéo.
pub const MAX_OPS: usize = 500;
pub const MAX_PACK_BYTES: usize = 8 * 1024 * 1024;
