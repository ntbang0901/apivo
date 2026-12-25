//! Đổi dữ liệu của app khác sang hình dạng của s1post, và ngược lại.
//!
//! Crate này không mở file và không gọi mạng: nơi gọi đưa nội dung vào và tự đặt kết quả vào
//! workspace.

mod bundle;
mod dotenv;
mod format;
mod option;
mod own;
mod postman;
#[cfg(test)]
mod testing;
mod text;
mod yaml;

pub use bundle::{Bundle, ENVIRONMENT_ID, Note};
pub use dotenv::{DOTENV, looks_secret};
pub use format::{Alone, Beside, Format, Source, Unreadable};
pub use option::{Chosen, OptionKind, OptionSpec};

/// Các định dạng đọc được, cái cụ thể đứng trước cái chung chung.
pub fn formats() -> &'static [&'static dyn Format] {
    &[
        &own::Own,
        &postman::DataDump,
        &postman::FolderCollection,
        &postman::PostmanCollection,
        &postman::PostmanScope,
        &dotenv::Dotenv,
    ]
}
