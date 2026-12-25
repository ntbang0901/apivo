//! Đọc và trình bày lại nội dung chữ mà không làm đổi ý nghĩa của nó.

pub mod charset;
pub mod csv;
pub mod json;
pub mod msgpack;
pub mod shape;
pub mod sse;
pub mod table;
pub mod xml;

/// Chỗ đầu tiên không đọc được.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    /// Tính từ 1.
    pub line: usize,
    /// Tính từ 1, theo ký tự.
    pub column: usize,
}

impl Problem {
    fn at(text: &str, at: usize, message: impl Into<String>) -> Self {
        let (line, column) = position(text, at);
        Self {
            message: message.into(),
            line,
            column,
        }
    }
}

/// Dòng và cột của một vị trí, tính từ 1.
fn position(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or(before).chars().count() + 1;
    (line, column)
}
