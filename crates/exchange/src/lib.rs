//! Đổi dữ liệu của app khác sang hình dạng của s1post, và ngược lại.
//!
//! Crate này không mở file và không gọi mạng: nơi gọi đưa nội dung vào và tự đặt kết quả vào
//! workspace.

mod bundle;
mod curl;
mod format;
mod option;

pub use bundle::{Bundle, Note};
pub use curl::{CurlRequests, read_curl};
pub use format::{Alone, Beside, Format, Source, Unreadable};
pub use option::{Chosen, OptionKind, OptionSpec};

/// Các định dạng đọc được, cái cụ thể đứng trước cái chung chung.
pub fn formats() -> &'static [&'static dyn Format] {
    &[&curl::Curl]
}
