//! Đọc và trình bày lại nội dung chữ mà không làm đổi ý nghĩa của nó.

pub mod charset;
pub mod csv;
pub mod diff;
pub mod find;
mod guard;
pub mod jq;
pub mod json;
pub mod jsonpath;
pub mod mp4;
pub mod msgpack;
pub mod payload;
pub mod shape;
pub mod sse;
pub mod table;
pub mod xml;

/// Từ độ sâu này trở đi thì thôi thụt thêm: vài trăm KB toàn dấu mở ngoặc hay thẻ mở sẽ phình thành hàng
/// GB khoảng trắng.
const DEEPEST_INDENT: usize = 100;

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

/// Kết quả lọc JSON bằng một biểu thức.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filtered {
    pub text: String,
    pub count: usize,
    /// Mỗi kết quả nằm ở đâu trong bản gốc, tính bằng byte. `None` khi kết quả không phải là một
    /// phần lấy nguyên từ bản gốc.
    pub origins: Option<Origins>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origins {
    /// Cả kết quả là một giá trị của bản gốc.
    One(usize),
    /// Kết quả là danh sách, mỗi phần tử là một giá trị của bản gốc.
    List(Vec<usize>),
}

/// Vì sao một biểu thức lọc không dùng được.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadExpression {
    pub message: String,
    /// Chỗ sai trong biểu thức, theo ký tự, tính từ 0.
    pub at: Option<usize>,
}

impl BadExpression {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            at: None,
        }
    }

    fn too_deep() -> Self {
        Self::new("nội dung này lồng nhau quá sâu nên không lọc được")
    }

    fn at(expression: &str, byte: usize, message: impl Into<String>) -> Self {
        Self {
            at: Some(expression[..byte].chars().count()),
            ..Self::new(message)
        }
    }
}

impl From<guard::Stopped> for BadExpression {
    fn from(why: guard::Stopped) -> Self {
        use guard::Stopped;
        Self::new(match why {
            Stopped::TooLong => "biểu thức này chạy quá lâu nên đã bị dừng; có thể nó lặp mãi",
            Stopped::TooDeep => "biểu thức này gọi lại chính nó quá nhiều lần nên đã bị dừng",
            Stopped::TooBig => "kết quả quá lớn nên đã bị dừng; hãy lọc hẹp hơn",
            Stopped::Broken => "app gặp lỗi khi chạy biểu thức này",
        })
    }
}
