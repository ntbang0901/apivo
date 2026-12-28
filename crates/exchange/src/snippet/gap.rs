use serde::Serialize;
use ts_rs::TS;

use super::request::{SnippetPart, SnippetRequest};

/// Something the request needs that the library cannot do, so the generated code behaves differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Gap {
    /// Does not follow redirects by itself.
    Redirects,
    /// Always follows redirects.
    AlwaysRedirects,
    Timeout,
    Insecure,
    Http2,
    /// A browser can only read files the user picks.
    PickFile,
    /// Cannot send files in a form.
    FormFiles,
    /// Cannot set the file name and content type of each part.
    PartDetails,
    /// Cannot set the content type of a text part.
    TextPartType,
    Method,
    /// Headers only accept ASCII text.
    HeaderLetters,
    /// Drops headers without a value.
    EmptyHeader,
    /// Browsers do not let a web page set some headers, such as `Cookie`.
    BrowserHeader,
    /// Drops or rejects the body of GET and HEAD.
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

/// Remove `{{name}}`s, since the user will put other values there.
fn outside_names(text: &str) -> String {
    let pieces = text.split("{{").enumerate();
    pieces
        .map(|(at, piece)| match piece.split_once("}}") {
            Some((_, after)) if at > 0 => after,
            _ => piece,
        })
        .collect()
}

/// Headers the Fetch standard reserves for the browser.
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

/// Methods every library knows.
const STANDARD: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
