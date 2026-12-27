use s1post_store::{Doc, EnvironmentDoc, HeaderPreset, RequestDoc, Tree, VariableDoc};

/// Khóa trong `extra` của môi trường giữ ID cũ của nó. Nơi đặt vào workspace lấy ra để nối lại những
/// chỗ nhắc tới môi trường, rồi bỏ đi.
pub const ENVIRONMENT_ID: &str = "id";

/// Những gì đọc được từ một nguồn, chưa đặt vào workspace nào.
///
/// Biến có `secret` mang giá trị thật trong `value`. Nơi đặt vào workspace phải cất giá trị đó vào
/// kho mã hóa, vì file của workspace không được chứa nó.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bundle {
    pub collections: Vec<Tree>,
    /// Request đứng một mình, ví dụ từ một lệnh cURL.
    pub requests: Vec<RequestDoc>,
    /// Mục không phải HTTP đứng một mình, ví dụ một file WebSocket của s1post.
    pub others: Vec<Doc>,
    /// `extends` nhắc tới môi trường khác bằng tên, hoặc bằng ID cũ của nó.
    pub environments: Vec<EnvironmentDoc>,
    pub globals: Vec<VariableDoc>,
    pub header_presets: Vec<HeaderPreset>,
    pub notes: Vec<Note>,
    /// Chỗ đứng ghi trong file của s1post, để những file nhập cùng lúc giữ thứ tự cũ.
    pub order: Option<i64>,
    /// Số lời chú không kể ra vì đã quá nhiều.
    pub unlisted: usize,
    /// File đi kèm, ví dụ dữ liệu để chạy nhiều vòng.
    pub files: Vec<DataFile>,
}

/// Một file được ghi vào workspace cùng với collection dùng nó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataFile {
    /// Đường dẫn tính từ thư mục workspace, đúng như `RunConfig::data` của collection ghi.
    pub path: String,
    pub text: String,
}

/// Điều người dùng nên biết: chỗ không chuyển được, hoặc được hiểu khác với app cũ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// Chỗ trong nguồn, ví dụ tên request. Trống là nói về cả nguồn.
    pub place: String,
    pub text: String,
}

impl Bundle {
    pub fn note(&mut self, place: impl Into<String>, text: impl Into<String>) {
        self.notes.push(Note {
            place: place.into(),
            text: text.into(),
        });
    }
}
