/// Câu hỏi phải trả lời trước khi gửi: `{{?Mã OTP}}`, `{{?Kho|HN|SG}}`, `{{?*Mật khẩu}}`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Question {
    pub name: String,
    /// Giá trị điền sẵn, viết sau dấu `=`.
    pub default: Option<String>,
    /// Chỉ được chọn một trong những giá trị này. Trống là gõ gì cũng được.
    pub options: Vec<String>,
    /// Không hiện chữ đang gõ, không nhớ, và che ở mọi nơi.
    pub masked: bool,
}

impl Question {
    /// `text` là phần đứng sau dấu `?`, chưa gồm hàm nào. `None` khi không có tên.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (masked, text) = match text.trim_start().strip_prefix('*') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let mut parts = text.split('|').map(str::trim);
        let head = parts.next()?;
        let (name, default) = match head.split_once('=') {
            Some((name, value)) => (name.trim_end(), Some(value.trim_start().to_owned())),
            None => (head, None),
        };
        (!name.is_empty()).then(|| Self {
            name: name.to_owned(),
            default,
            options: parts
                .filter(|option| !option.is_empty())
                .map(str::to_owned)
                .collect(),
            masked,
        })
    }
}
