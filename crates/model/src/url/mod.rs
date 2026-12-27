mod json;
mod parse;
mod wire;

pub use wire::Encoding;

use s1post_core::{Variable, value_to_text};

use crate::{
    Extra, Lookup, Param, substitute,
    substitute::{outside_tokens, split_once_outside},
};

/// URL như người dùng soạn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UrlDef {
    pub protocol: Option<String>,
    /// Tên và mật khẩu viết trước `@`, nguyên văn.
    pub auth: Option<String>,
    pub host: Option<String>,
    pub port: Option<String>,
    /// `None` khi URL không có path; mỗi phần tử là một đoạn giữa hai dấu `/`.
    pub path: Option<Vec<String>>,
    pub query: Vec<Param>,
    pub hash: Option<String>,
    /// Giá trị cho các đoạn `:ten` trong path.
    pub variables: Vec<Variable>,
    pub extra: Extra,
}

/// Thông báo không nhắc lại nguyên phần host hay cổng: khi mật khẩu có ký tự `/` mà chưa mã hóa,
/// một mẩu mật khẩu sẽ rơi vào đó.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum UrlError {
    #[error("URL trống")]
    Empty,
    #[error("URL không hợp lệ: {0}")]
    Invalid(String),
    #[error("giao thức không hỗ trợ: {0}")]
    Scheme(String),
}

impl UrlDef {
    /// Ghép lại thành chuỗi: bỏ query bị tắt, chưa thay `:ten`, chưa mã hóa.
    pub fn text(&self) -> String {
        self.compose(self.auth.as_deref(), self.path.as_deref())
    }

    fn compose(&self, auth: Option<&str>, path: Option<&[String]>) -> String {
        let mut text = String::new();
        if let Some(protocol) = self.protocol.as_deref().filter(|name| !name.is_empty()) {
            // Có file ghi sẵn dấu `://` trong `protocol`.
            let name = ["://", ":/", ":"]
                .iter()
                .find_map(|end| protocol.strip_suffix(end));
            text.push_str(name.unwrap_or(protocol));
            text.push_str("://");
        }
        if let Some(auth) = auth {
            text.push_str(auth);
            text.push('@');
        }
        text.push_str(self.host.as_deref().unwrap_or(""));
        if let Some(port) = &self.port {
            text.push(':');
            text.push_str(port);
        }
        if let Some(path) = path {
            text.push('/');
            text.push_str(&path.join("/"));
        }
        if let Some(query) = self.query_text() {
            text.push('?');
            text.push_str(&query);
        }
        if let Some(hash) = &self.hash {
            text.push('#');
            text.push_str(hash);
        }
        text
    }

    /// `None` khi không có dòng query nào đang bật.
    fn query_text(&self) -> Option<String> {
        let mut text: Option<String> = None;
        for param in self.query.iter().filter(|param| !param.disabled) {
            let text = match &mut text {
                Some(text) => {
                    text.push('&');
                    text
                }
                None => text.insert(String::new()),
            };
            text.push_str(&escape_outside(&param.key, &['&', '#', '=']));
            if let Some(value) = &param.value {
                text.push('=');
                text.push_str(&escape_outside(value, &['&', '#']));
            }
        }
        text
    }

    /// Các đoạn path, đã thay `:ten` bằng giá trị trong `variables`.
    ///
    /// Tên kéo dài tới dấu chấm đầu tiên, nên `:id.json` dùng biến `id`. Giá trị trống thì giữ
    /// nguyên `:ten`. Cả hai đều giống Postman, kể cả việc bỏ qua dấu tắt của biến.
    fn filled_path(&self) -> Option<Vec<String>> {
        let fill = |segment: &String| {
            let Some(name) = path_variable(segment) else {
                return segment.clone();
            };
            let variable = self.variables.iter().rfind(|variable| variable.key == name);
            match variable.map(|variable| value_to_text(&variable.value)) {
                Some(value) if !value.is_empty() => value + &segment[1 + name.len()..],
                _ => segment.clone(),
            }
        };
        Some(self.path.as_ref()?.iter().map(fill).collect())
    }

    /// Thay biến trên cả chuỗi rồi mới tách lại, vì một biến có thể chứa cả đoạn URL,
    /// như `{{base}}` là `https://h.com/v1` hay `{{params}}` là `a=1&b=2`.
    ///
    /// Riêng tên và mật khẩu được thay tách riêng: mật khẩu có `/`, `?` hay `#` mà ghép vào chuỗi
    /// thì phần sau của nó sẽ thành tên máy chủ.
    pub(crate) fn resolve(&self, lookup: &dyn Lookup, missing: &mut Vec<String>) -> UrlDef {
        let text = self.compose(None, self.filled_path().as_deref());
        let mut url = UrlDef::parse(&substitute(&text, lookup, missing));
        if let Some(auth) = &self.auth {
            url.auth = Some(match split_once_outside(auth, ':') {
                Some((user, password)) => {
                    let user = substitute(user, lookup, missing).replace(':', "%3A");
                    format!("{user}:{}", substitute(password, lookup, missing))
                }
                None => substitute(auth, lookup, missing),
            });
        }
        url.extra = self.extra.clone();
        url
    }
}

/// Tên biến của đoạn path `:ten`, hoặc `None` khi đoạn đó là chữ thường.
fn path_variable(segment: &str) -> Option<&str> {
    let name = segment.strip_prefix(':')?.split('.').next()?;
    (!name.is_empty()).then_some(name)
}

/// Mã hóa `special` để dấu phân cách nằm trong giá trị không bị hiểu là dấu tách.
/// Chữ trong `{{…}}` để nguyên, vì đó là tên biến.
fn escape_outside(text: &str, special: &[char]) -> String {
    let mut out = String::new();
    let mut copied = 0;
    for (at, c) in outside_tokens(text).filter(|(_, c)| special.contains(c)) {
        out.push_str(&text[copied..at]);
        out.push_str(&format!("%{:02X}", c as u32));
        copied = at + 1;
    }
    out + &text[copied..]
}
