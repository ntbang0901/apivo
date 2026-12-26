//! Ghi dữ liệu của workspace ra file cho app khác đọc, hoặc để sao lưu.
//!
//! Nơi gọi đã quyết định giá trị nào được ghi: biến bí mật không được phép ra file thì đã bỏ giá trị
//! trước khi tới đây.

mod environments;
mod http;
mod names;
mod native;
mod note;
mod postman;
#[cfg(test)]
mod testing;
mod zip;

use s1post_store::{BodyDoc, BodyKind, Doc, EnvironmentDoc, PartKind, Tree};

use crate::{Chosen, OptionSpec};

pub use names::file_stem;
pub use note::OmissionNote;
pub use zip::archive;

/// Những gì người dùng chọn xuất.
#[derive(Clone, Debug, Default)]
pub struct Export {
    /// Tên workspace, đặt cho những file không thuộc riêng phần tử nào.
    pub workspace: String,
    pub collections: Vec<Tree>,
    pub environments: Vec<Environment>,
    pub globals: Option<EnvironmentDoc>,
}

#[derive(Clone, Debug)]
pub struct Environment {
    pub id: String,
    pub doc: EnvironmentDoc,
    /// `false` khi chỉ đi kèm vì một môi trường được chọn lấy biến từ nó.
    pub chosen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutFile {
    /// Đường dẫn tương đối, ngăn bằng `/`.
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Một thứ mà định dạng đích không chứa được, hoặc chứa theo cách khác.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Omission {
    /// ID của phần tử.
    pub item: String,
    pub note: OmissionNote,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub files: Vec<OutFile>,
    pub omissions: Vec<Omission>,
}

/// Một định dạng ghi ra được.
pub trait Writer: Send + Sync {
    /// Tên ngắn không đổi, ví dụ `postman`.
    fn id(&self) -> &'static str;

    fn options(&self) -> &'static [OptionSpec] {
        &[]
    }

    /// Định dạng này luôn là một file ZIP gồm nhiều file.
    fn is_archive(&self) -> bool {
        false
    }

    /// Ô ở `pointer` của phần tử này có đi vào file không, để khỏi cảnh báo về thứ ở lại máy.
    fn holds(&self, _doc: &Doc, _pointer: &str) -> bool {
        true
    }

    /// Lỗi là câu nói cho người dùng.
    fn write(&self, export: &Export, options: &Chosen) -> Result<Output, String>;
}

/// Cái đứng đầu là mặc định.
pub fn writers() -> &'static [&'static dyn Writer] {
    &[
        &postman::Collections,
        &postman::DataDump,
        &native::Native,
        &http::Http,
    ]
}

/// Đường dẫn những file trên máy mà body sẽ gửi.
fn attached(body: &BodyDoc) -> Vec<&str> {
    let mut paths = vec![];
    match body.kind {
        BodyKind::File if !body.file.is_empty() => paths.push(body.file.as_str()),
        BodyKind::Multipart => {
            let files = body.parts.iter().filter(|part| part.kind == PartKind::File);
            for path in files.flat_map(|part| &part.files) {
                if !paths.contains(&path.as_str()) {
                    paths.push(path);
                }
            }
        }
        _ => {}
    }
    paths
}
