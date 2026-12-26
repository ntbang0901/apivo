use std::io;

use crate::{Bundle, Chosen, OptionSpec};

/// Nội dung người dùng đưa vào: một file, hoặc chữ dán vào.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    /// Tên file, trống khi là chữ dán vào.
    pub name: &'a str,
    pub bytes: &'a [u8],
}

impl<'a> Source<'a> {
    /// Phần đầu của nội dung, đủ để đoán định dạng mà không phải đọc hết một file lớn.
    pub fn head(&self) -> std::borrow::Cow<'a, str> {
        let bytes = self
            .bytes
            .strip_prefix(b"\xef\xbb\xbf")
            .unwrap_or(self.bytes);
        String::from_utf8_lossy(&bytes[..bytes.len().min(HEAD)])
    }
}

const HEAD: usize = 4096;

/// Nơi đọc những file đi kèm nguồn, ví dụ `$ref: ./common.yaml`, hoặc cả thư mục collection của Bruno.
/// File đã đọc qua đây là một phần của nguồn, nên không hiện thành dòng riêng khi nhập.
pub trait Beside {
    /// `reference` là đường dẫn tương đối ghi trong nguồn. Chỉ đọc được những gì nằm trong phạm vi
    /// người dùng đã chọn.
    fn read(&self, reference: &str) -> io::Result<Vec<u8>>;

    /// File `.env` nằm cạnh nguồn. Tách khỏi `read` vì một tham chiếu viết trong tài liệu của người lạ thì
    /// không được chỉ tới file ẩn.
    fn dotenv(&self) -> io::Result<Vec<u8>> {
        self.read(".env")
    }

    /// Đường dẫn tương đối của mọi file nằm cùng thư mục với nguồn hoặc sâu hơn, theo thứ tự tên.
    fn list(&self) -> Vec<String> {
        vec![]
    }

    /// Tên các biến môi trường đang có ở nơi sẽ nhập vào. Môi trường thắng collection, nên biến mà phần nhập
    /// tự đặt cho một bí mật không được trùng các tên này.
    fn environment_variables(&self) -> Vec<String> {
        vec![]
    }

    /// Địa chỉ web mà nguồn được tải về từ đó, để hiểu những địa chỉ tương đối ghi bên trong.
    fn address(&self) -> Option<&str> {
        None
    }
}

/// Nguồn đứng một mình, như chữ dán vào.
pub struct Alone;

impl Beside for Alone {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let message = format!("không có file {reference} đi kèm");
        Err(io::Error::new(io::ErrorKind::NotFound, message))
    }
}

/// Một định dạng nhập được.
pub trait Format: Send + Sync {
    /// Tên ngắn không đổi, ví dụ `openapi`.
    fn id(&self) -> &'static str;

    /// Tên riêng để hiện cho người dùng, ví dụ `OpenAPI`.
    fn name(&self) -> &'static str;

    fn options(&self) -> &'static [OptionSpec] {
        &[]
    }

    /// Đoán nhanh xem nội dung có thuộc định dạng này không.
    fn recognizes(&self, source: &Source) -> bool;

    fn read(
        &self,
        source: &Source,
        options: &Chosen,
        beside: &dyn Beside,
    ) -> Result<Bundle, Unreadable>;
}

/// Nội dung không đọc được, kèm lý do cho người dùng.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct Unreadable {
    pub message: String,
    /// Dòng và cột tính từ 1, khi biết chỗ hỏng.
    pub at: Option<(usize, usize)>,
}

impl Unreadable {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            at: None,
        }
    }
}
