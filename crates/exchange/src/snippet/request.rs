use std::path::Path;

use percent_encoding::percent_decode_str;

use super::Gap;

pub(super) const FORM: &str = "application/x-www-form-urlencoded";

/// Request ở dạng mà mọi ngôn ngữ đều viết ra được, đã bỏ những header thư viện nào cũng tự lo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnippetRequest {
    pub method: String,
    /// Đã mã hóa, không kèm tên và mật khẩu.
    pub url: String,
    /// Đúng thứ tự gửi, có thể trùng tên. Body kiểu multipart không kèm `Content-Type`, vì phần
    /// boundary do thư viện đặt.
    pub headers: Vec<(String, String)>,
    pub body: SnippetBody,
    /// Chỉ có khi thư viện của đích tự làm được kiểu này.
    pub login: Option<Login>,
    pub follow_redirects: bool,
    /// Mili giây, 0 là không giới hạn.
    pub timeout_ms: u32,
    pub verify_tls: bool,
    pub http2: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum SnippetBody {
    #[default]
    None,
    Text(String),
    /// Tên và giá trị chưa mã hóa.
    Form(Vec<(String, String)>),
    Multipart(Vec<SnippetPart>),
    /// Đường dẫn của file được gửi nguyên vẹn.
    File(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnippetPart {
    pub name: String,
    pub content: PartContent,
    pub content_type: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PartContent {
    Text(String),
    File {
        path: String,
        name: String,
        /// Kiểu nội dung đoán theo đuôi file chứ không phải người dùng đặt.
        guessed: bool,
    },
}

/// Tên và mật khẩu để thư viện tự xác thực. `params` mang tên giống trong file collection.
#[derive(Clone, Debug, PartialEq)]
pub struct Login {
    pub kind: String,
    pub params: Vec<(String, String)>,
}

impl Login {
    /// Đọc phần `tên:mật khẩu` đứng trước `@` của URL, vốn đang mã hóa phần trăm.
    pub fn from_url(auth: &str) -> Self {
        let (user, password) = auth.split_once(':').unwrap_or((auth, ""));
        let decode = |text| percent_decode_str(text).decode_utf8_lossy().into_owned();
        Self {
            kind: "basic".into(),
            params: vec![
                ("username".into(), decode(user)),
                ("password".into(), decode(password)),
            ],
        }
    }

    /// Trống khi không có.
    pub fn get(&self, name: &str) -> &str {
        let mut params = self.params.iter();
        params
            .find(|(own, _)| own == name)
            .map_or("", |(_, value)| value)
    }

    pub(super) fn is(&self, kind: &str) -> bool {
        self.kind == kind
    }

    /// Dạng `tên:mật khẩu` của curl. Với AWS là access key và secret key.
    pub(super) fn pair(&self) -> String {
        match self.kind.as_str() {
            "awsv4" => format!("{}:{}", self.get("accessKey"), self.get("secretKey")),
            _ => format!("{}:{}", self.user(), self.get("password")),
        }
    }

    /// Tên người dùng, kèm miền với NTLM.
    pub(super) fn user(&self) -> String {
        match self.get("domain") {
            "" => self.get("username").to_owned(),
            domain => format!("{domain}\\{}", self.get("username")),
        }
    }

    pub(super) fn password(&self) -> &str {
        self.get("password")
    }

    /// Tham số `nhà cung cấp:chủ dịch vụ:vùng:dịch vụ` của curl.
    pub(super) fn aws_scope(&self) -> String {
        let or = |name, default: &str| match self.get(name) {
            "" => default.to_owned(),
            value => value.to_owned(),
        };
        let region = or("region", "us-east-1");
        let service = or("service", "execute-api");
        format!("aws:amz:{region}:{service}")
    }
}

impl SnippetPart {
    fn is_custom(&self) -> bool {
        match &self.content {
            PartContent::Text(_) => self.content_type.is_some(),
            PartContent::File {
                path,
                name,
                guessed,
            } => !guessed || name != file_name(path),
        }
    }

    pub(super) fn is_file(&self) -> bool {
        matches!(self.content, PartContent::File { .. })
    }

    /// Tên ô, và tên file khi có.
    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        let file = match &self.content {
            PartContent::File { name, .. } => Some(name.as_str()),
            PartContent::Text(_) => None,
        };
        std::iter::once(self.name.as_str()).chain(file)
    }

    pub(super) fn has_ascii_names(&self) -> bool {
        self.names().all(str::is_ascii)
    }
}

pub(super) fn file_name(path: &str) -> &str {
    let name = Path::new(path).file_name();
    name.and_then(|name| name.to_str()).unwrap_or(path)
}

impl SnippetRequest {
    pub(super) fn is(&self, method: &str) -> bool {
        self.method == method
    }

    pub(super) fn has_body(&self) -> bool {
        self.body != SnippetBody::None
    }

    pub(super) fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        headers
            .find(|(own, _)| own.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Các header trừ `Content-Type`, cho thư viện bắt đặt kiểu nội dung ở chỗ của body.
    pub(super) fn headers_but_type(&self) -> impl Iterator<Item = &(String, String)> {
        let headers = self.headers.iter();
        headers.filter(|(name, _)| !name.eq_ignore_ascii_case("content-type"))
    }

    pub(super) fn login(&self, kind: &str) -> Option<&Login> {
        self.login.as_ref().filter(|login| login.is(kind))
    }

    pub(super) fn parts(&self) -> &[SnippetPart] {
        match &self.body {
            SnippetBody::Multipart(parts) => parts,
            _ => &[],
        }
    }

    pub(super) fn has_files(&self) -> bool {
        matches!(self.body, SnippetBody::File(_)) || self.parts().iter().any(SnippetPart::is_file)
    }

    pub(super) fn needs(&self, gap: Gap) -> bool {
        match gap {
            Gap::Redirects => self.follow_redirects,
            Gap::AlwaysRedirects => !self.follow_redirects,
            Gap::Timeout => self.timeout_ms > 0,
            Gap::Insecure => !self.verify_tls,
            Gap::Http2 => self.http2,
            Gap::PickFile => self.has_files(),
            Gap::FormFiles => self.parts().iter().any(SnippetPart::is_file),
            Gap::PartDetails => self.parts().iter().any(SnippetPart::is_custom),
            Gap::TextPartType => {
                let mut texts = self.parts().iter().filter(|part| !part.is_file());
                texts.any(|part| part.content_type.is_some())
            }
            Gap::Method => !STANDARD.contains(&self.method.as_str()),
            Gap::HeaderLetters => self.headers.iter().any(|(name, value)| {
                let is_plain = |text: &str| outside_names(text).is_ascii();
                !is_plain(name) || !is_plain(value)
            }),
            Gap::EmptyHeader => self.headers.iter().any(|(_, value)| value.is_empty()),
            Gap::BrowserHeader => self.headers.iter().any(|(name, _)| {
                let name = name.to_ascii_lowercase();
                let is_family = |family| name.starts_with(family);
                KEPT_BY_BROWSERS.contains(&name.as_str())
                    || ["proxy-", "sec-"].iter().any(is_family)
            }),
            Gap::BodyOfGet => self.has_body() && matches!(self.method.as_str(), "GET" | "HEAD"),
        }
    }

    /// Các thư viện ký được kiểu AWS nhưng không có chỗ riêng cho token tạm, và ký luôn header này.
    pub(super) fn add_session_token(&mut self) {
        let token = self
            .login("awsv4")
            .map(|login| login.get("sessionToken").to_owned());
        if let Some(token) = token.filter(|token| !token.is_empty()) {
            self.headers.push(("X-Amz-Security-Token".into(), token));
        }
    }

    pub(super) fn drop_plain_form_type(&mut self) {
        if matches!(self.body, SnippetBody::Form(_)) {
            self.headers.retain(|(name, value)| {
                !name.eq_ignore_ascii_case("content-type") || value != FORM
            });
        }
    }

    /// Theo RFC 9110 hai header trùng tên có nghĩa như một header nối bằng dấu phẩy. `Cookie` thì nối
    /// bằng dấu chấm phẩy.
    pub(super) fn join_headers(&mut self) {
        let mut joined: Vec<(String, String)> = vec![];
        for (name, value) in std::mem::take(&mut self.headers) {
            let known = joined
                .iter_mut()
                .find(|(own, _)| own.eq_ignore_ascii_case(&name));
            match known {
                Some((own, values)) => {
                    let cookies = own.eq_ignore_ascii_case("cookie");
                    *values += if cookies { "; " } else { ", " };
                    *values += &value;
                }
                None => joined.push((name, value)),
            }
        }
        self.headers = joined;
    }
}

/// Bỏ các `{{tên}}`, vì đó là chỗ người dùng sẽ điền giá trị khác vào.
fn outside_names(text: &str) -> String {
    let pieces = text.split("{{").enumerate();
    pieces
        .map(|(at, piece)| match piece.split_once("}}") {
            Some((_, after)) if at > 0 => after,
            _ => piece,
        })
        .collect()
}

/// Các header chuẩn Fetch giữ cho riêng trình duyệt.
const KEPT_BY_BROWSERS: [&str; 18] = [
    "accept-charset",
    "accept-encoding",
    "connection",
    "content-length",
    "cookie",
    "cookie2",
    "date",
    "dnt",
    "expect",
    "host",
    "keep-alive",
    "origin",
    "referer",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "via",
];

/// Những method thư viện nào cũng biết.
const STANDARD: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
