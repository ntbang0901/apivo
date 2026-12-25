//! Đọc và trình bày lại nội dung chữ mà không làm đổi ý nghĩa của nó.

pub mod find;
pub mod json;

/// Chỗ đầu tiên không đọc được.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    /// Tính từ 1.
    pub line: usize,
    /// Tính từ 1, theo ký tự.
    pub column: usize,
}
