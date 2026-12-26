//! Phần nằm giữa hai cặp ngoặc nhọn mà Postman không có: `{{khóa | sha256 | hex}}`, `{{?Mã OTP}}`,
//! `{{$file('./khoa.txt')}}`, `{{$response('Đăng nhập', '$.token')}}`.
//!
//! Ở đây chỉ đọc và tính, không mở file, không gửi gì: việc đó đi qua [`Context`].

mod date;
mod functions;
mod parse;
mod question;

use std::ops::Range;

pub use functions::{FUNCTIONS, Function};
pub use question::Question;

/// Một biểu thức đã đọc được: lấy giá trị ở đâu rồi đưa qua những hàm nào.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expression {
    pub source: Source,
    pub calls: Vec<Call>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Tên một biến khác, kể cả `$guid` và `env:TÊN`.
    Variable(String),
    Question(Question),
    /// Đường dẫn của file.
    File(String),
    Response(ResponseRef),
}

/// Chỉ tới một phần trong response của một request khác.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ResponseRef {
    /// Tên hoặc ID của request. Bộ chọn trong app ghi `Tên #đầu-của-ID`.
    pub request: String,
    /// JSONPath, `header:Tên`, hoặc trống để lấy cả body.
    pub path: String,
    pub resend: Resend,
}

/// Khi nào thì tự gửi request kia để có response.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Resend {
    #[default]
    Never,
    /// Khi chưa có response nào.
    Missing,
    /// Khi chưa có, hoặc cái đang có đã cũ hơn ngần này giây.
    Older(u64),
    Always,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub function: &'static Function,
    pub args: Vec<Argument>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Argument {
    Text(String),
    /// Tên một biến.
    Variable(String),
}

/// Nơi biểu thức lấy giá trị.
pub trait Context {
    /// Giá trị của một biến sau khi đã thay hết biến lồng bên trong. `None` khi thiếu.
    fn variable(&self, name: &str) -> Option<String>;
    fn answer(&self, question: &Question) -> Option<String>;
    fn file(&self, path: &str) -> Result<Vec<u8>, String>;
    /// `Ok(None)` khi response còn đang được lấy về.
    fn response(&self, wanted: &ResponseRef) -> Result<Option<String>, String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Value(String),
    /// Thiếu một biến hoặc một câu trả lời, nên chưa tính được gì.
    Missing,
    Failed(String),
}

impl Expression {
    /// `None` khi đây là một tên biến bình thường. `Err` khi rõ ràng là biểu thức nhưng viết sai.
    pub fn parse(text: &str) -> Option<Result<Self, String>> {
        parse::expression(text)
    }

    pub fn evaluate(&self, context: &dyn Context) -> Outcome {
        match self.compute(context) {
            Ok(Some(value)) => Outcome::Value(value),
            Ok(None) => Outcome::Missing,
            Err(reason) => Outcome::Failed(reason),
        }
    }

    fn compute(&self, context: &dyn Context) -> Result<Option<String>, String> {
        let value = match &self.source {
            Source::Variable(name) => context.variable(name).map(Data::text),
            Source::Question(question) => context.answer(question).map(Data::text),
            Source::File(path) => Some(Data::bytes(context.file(path)?)),
            Source::Response(wanted) => context.response(wanted)?.map(Data::text),
        };
        let Some(mut value) = value else {
            return Ok(None);
        };
        for call in &self.calls {
            let mut args = vec![];
            for arg in &call.args {
                match arg {
                    Argument::Text(text) => args.push(text.clone()),
                    Argument::Variable(name) => match context.variable(name) {
                        Some(value) => args.push(value),
                        None => return Ok(None),
                    },
                }
            }
            value = (call.function.run)(value, &args).map_err(|reason| {
                format!("hàm {} không dùng được: {reason}", call.function.name)
            })?;
        }
        value.into_text().map(Some)
    }

    /// Tên các biến mà biểu thức đọc.
    pub fn variables(&self) -> impl Iterator<Item = &str> {
        let source = match &self.source {
            Source::Variable(name) => Some(name.as_str()),
            _ => None,
        };
        let args = self.calls.iter().flat_map(|call| &call.args);
        source.into_iter().chain(args.filter_map(|arg| match arg {
            Argument::Variable(name) => Some(name.as_str()),
            Argument::Text(_) => None,
        }))
    }
}

/// Những chỗ trong phần giữa hai cặp ngoặc đang gọi biến `name`, tính bằng byte: cả đoạn khi đó là tên
/// thường, hoặc từng tên bên trong một biểu thức.
pub fn uses_of(text: &str, name: &str) -> Vec<Range<usize>> {
    if text == name {
        let whole = 0..text.len();
        return vec![whole];
    }
    match Expression::parse(text) {
        Some(Ok(expression)) if expression.variables().any(|used| used == name) => {
            parse::names(text, name)
        }
        _ => vec![],
    }
}

/// Phần giữa hai cặp ngoặc có dùng cú pháp chỉ app này hiểu không.
pub fn is_extended(name: &str) -> bool {
    matches!(Expression::parse(name), Some(Ok(_)))
}

/// Giá trị đi qua các hàm. Băm ra byte thô, để `| hex` và `| base64` cho đúng kết quả quen thuộc.
#[derive(Clone, Debug)]
pub struct Data {
    bytes: Vec<u8>,
    /// Là kết quả băm: hiện ra dạng hex khi không có hàm nào đổi nó thành chữ.
    digest: bool,
}

impl Data {
    fn text(text: String) -> Self {
        Self::bytes(text.into_bytes())
    }

    fn bytes(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            digest: false,
        }
    }

    fn digest(bytes: &[u8]) -> Self {
        Self {
            bytes: bytes.to_vec(),
            digest: true,
        }
    }

    fn into_text(self) -> Result<String, String> {
        if self.digest {
            return Ok(functions::hex(&self.bytes));
        }
        String::from_utf8(self.bytes).map_err(|_| {
            "dữ liệu không phải là chữ, thêm | base64 hoặc | hex để viết nó ra được".to_owned()
        })
    }
}
