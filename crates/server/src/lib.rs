//! Server tự dựng của s1post: giữ bản chung của cả nhóm.
//!
//! Đi từ ngoài vào: `listen` nhận kết nối, `door` hỏi khóa và quyền, `sync` và `account` làm việc, `data`
//! ghi xuống đĩa. Quyền hỏi ở đúng một chỗ, crate `s1post-access`.

pub mod account;
pub mod audit;
pub mod clock;
pub mod data;
pub mod door {
    pub mod error;
}
pub mod log;
mod random;
pub mod sync;
