//! Cửa vào: mỗi đường là một [`Endpoint`] khai khóa ngay lúc dựng, và không có cách nào khác gắn đường
//! vào router. Từ cùng danh sách đó ra router, lệnh `doors` và OpenAPI.

mod body;
mod call;
mod dispatch;
mod endpoint;
pub mod error;
mod gate;
pub mod limit;
pub mod openapi;

pub use body::{drain, json, params};
pub use call::{Call, Spot};
pub use dispatch::{Peer, router};
pub use endpoint::{Door, Endpoint, Shape};

/// Chỗ hỏi quyền, lấy từ `{ws}` và `{id}` trong đường dẫn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Server,
    /// Team trong query `team`, không có thì team của người gọi.
    Team,
    Workspace,
    /// Workspace đã xóa mà chưa dọn.
    Removed,
    /// Vào được workspace: xem cả workspace, hoặc có quyền trên vài phần tử trong đó.
    Inside,
    /// Phần tử ở `{id}`, hoặc ở query `item`.
    Item,
}
