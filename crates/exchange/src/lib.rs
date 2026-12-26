//! Đổi dữ liệu của app khác sang hình dạng của s1post, và ngược lại.
//!
//! Crate này không mở file và không gọi mạng: nơi gọi đưa nội dung vào và tự đặt kết quả vào
//! workspace.

mod bruno;
mod bundle;
mod curl;
mod dotenv;
mod foreign;
mod format;
mod har;
mod hoppscotch;
mod http_file;
mod insomnia;
mod option;
mod own;
mod own_syntax;
mod postman;
mod script;
pub mod snippet;
#[cfg(test)]
mod testing;
mod text;
mod thunder;
pub mod write;
mod yaml;

pub use bundle::{Bundle, ENVIRONMENT_ID, Note};
pub use curl::{CurlRequests, read_curl};
pub use dotenv::{DOTENV, looks_secret};
pub use format::{Alone, Beside, Format, Source, Unreadable};
pub use option::{Chosen, OptionKind, OptionSpec};
pub use own_syntax::own_syntax;
pub use text::{decode, top_keys};

/// Các định dạng đọc được, cái cụ thể đứng trước cái chung chung.
pub fn formats() -> &'static [&'static dyn Format] {
    &[
        &own::Own,
        &postman::DataDump,
        &har::Har,
        &insomnia::Insomnia,
        &bruno::Bruno,
        &thunder::ThunderClient,
        &hoppscotch::Hoppscotch,
        &http_file::HttpFile,
        &postman::FolderCollection,
        &postman::PostmanCollection,
        &postman::PostmanScope,
        // Lệnh curl có thể bắt đầu bằng `TOKEN=…` như một file .env.
        &curl::Curl,
        &dotenv::Dotenv,
    ]
}
