use serde::Serialize;
use ts_rs::TS;

use super::request::{SnippetPart, SnippetRequest};

/// Việc mà request cần nhưng thư viện không làm được, nên code sinh ra chạy khác request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Gap {
    /// Không tự đi theo chuyển hướng.
    Redirects,
    /// Luôn đi theo chuyển hướng.
    AlwaysRedirects,
    Timeout,
    Insecure,
    Http2,
    /// Trình duyệt chỉ đọc được file do người dùng chọn.
    PickFile,
    /// Không gửi được file trong form.
    FormFiles,
    /// Không đặt được tên file và kiểu nội dung của từng phần.
    PartDetails,
    /// Không đặt được kiểu nội dung cho phần chữ.
    TextPartType,
    Method,
    /// Header chỉ nhận chữ trong bảng ASCII.
    HeaderLetters,
    /// Bỏ mất header không có giá trị.
    EmptyHeader,
    /// Trình duyệt không cho trang web tự đặt vài header, như `Cookie`.
    BrowserHeader,
    /// Bỏ hoặc từ chối body của GET và HEAD.
    BodyOfGet,
}

impl SnippetRequest {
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
