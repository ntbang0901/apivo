use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use s1post_core::{Headers, Request, WireUrl};
use s1post_model::{RequestDef, UrlError};

use crate::{
    files::{FileAccess, FileError},
    payload::{Payload, Place},
    settings::RequestSettings,
};

const CONTENT_TYPE: &str = "Content-Type";

/// Các method thường không có body. Postman bỏ body của chúng, trừ khi người dùng bật giữ lại.
const WITHOUT_BODY: [&str; 5] = ["GET", "HEAD", "COPY", "PURGE", "UNLOCK"];

#[derive(Debug, thiserror::Error)]
pub enum DraftError {
    #[error(transparent)]
    Url(#[from] UrlError),
    #[error(transparent)]
    File(#[from] FileError),
}

/// Request đã thay biến, còn chờ ký và thêm các header tự sinh.
pub(crate) struct Draft {
    request: Request,
    place: Option<Place>,
    hidden: Vec<String>,
    /// Lời nhắc phát sinh lúc dựng body.
    pub notes: Vec<String>,
}

/// Phần header tự sinh lấy từ cấu hình của app.
#[derive(Clone, Debug)]
pub(crate) struct Identity {
    pub user_agent: String,
    /// Tên header nhận một mã ngẫu nhiên cho mỗi request, ví dụ `X-Request-Id`.
    pub request_id_header: Option<String>,
}

impl Draft {
    pub fn new(
        def: &RequestDef,
        settings: &RequestSettings,
        files: &FileAccess,
    ) -> Result<Self, DraftError> {
        let method = match def.method.trim() {
            "" => "GET".to_owned(),
            method => method.to_ascii_uppercase(),
        };
        let mut headers = typed_headers(def);
        let payload = match &def.body {
            Some(body) if sends_body(&method, settings) => {
                Payload::build(body, headers.get(CONTENT_TYPE), files)?
            }
            _ => Payload::default(),
        };
        let hidden = settings.send.hidden_headers.clone();
        let mut place = None;
        // Người dùng tắt header tự thêm chính là để gửi đúng giá trị mình gõ.
        let wanted = !hidden.iter().any(|name| name == "content-type");
        if let Some(kind) = payload.content_type.filter(|_| wanted) {
            let typed = headers
                .iter()
                .find(|h| h.name.eq_ignore_ascii_case(CONTENT_TYPE));
            if let Some(name) = typed.map(|header| header.name.clone()) {
                // Chỉ thay giá trị: tên header vẫn viết như người dùng đã gõ.
                headers.set(name, kind.value);
            } else {
                // Luôn thêm trước khi ký, vì vài kiểu ký cần biết loại body.
                headers.push(CONTENT_TYPE, kind.value);
                place = Some(kind.place);
            }
        }
        Ok(Self {
            request: Request {
                method,
                url: def.url.to_wire(settings.encode_url)?,
                headers,
                body: payload.body,
            },
            place,
            hidden,
            notes: payload.notes,
        })
    }

    /// Bản sao mới để ký. Digest và NTLM ký nhiều lần, lần nào cũng từ request gốc.
    pub fn unsigned(&self) -> Request {
        self.request.clone()
    }

    /// Thêm các header tự sinh sau khi ký, theo đúng thứ tự Postman gửi.
    pub fn finish(&self, request: &mut Request, identity: &Identity) {
        let late_type = self.take_late_type(&mut request.headers);
        let type_at = |place| late_type.clone().filter(|_| self.place == Some(place));
        let length = (self.place == Some(Place::AfterLength)).then(|| request.body.len());
        let host = request.url.host_header();
        let from_url = basic_from_url(&request.url);
        let mut add = |name: &str, value: Option<String>| {
            let hidden = self.hidden.iter().any(|h| h.eq_ignore_ascii_case(name));
            if let Some(value) = value.filter(|_| !hidden && !request.headers.contains(name)) {
                request.headers.push(name, value);
            }
        };
        add(CONTENT_TYPE, type_at(Place::AfterSignature));
        add("User-Agent", Some(identity.user_agent.clone()));
        add("Accept", Some("*/*".to_owned()));
        add("Cache-Control", Some("no-cache".to_owned()));
        if let Some(name) = &identity.request_id_header {
            add(name, s1post_dynamic::generate("$guid"));
        }
        add("Host", Some(host));
        add("Accept-Encoding", Some("gzip, deflate, br".to_owned()));
        add("Connection", Some("keep-alive".to_owned()));
        add(CONTENT_TYPE, type_at(Place::Last));
        add("Authorization", from_url);
        add("Content-Length", length.map(|length| length.to_string()));
        add(CONTENT_TYPE, type_at(Place::AfterLength));
    }

    /// Thứ tự header cho lần gửi lại sau khi ký, tính từ những gì đã gửi. Postman giữ thứ tự cũ,
    /// chỉ đặt chữ ký mới và `Content-Type` của form xuống cuối.
    pub fn order_after(&self, sent: &Headers) -> Vec<String> {
        let moves = |name: &str| {
            name.eq_ignore_ascii_case("Authorization")
                || self.place == Some(Place::Last) && name.eq_ignore_ascii_case(CONTENT_TYPE)
        };
        let names = sent.iter().map(|header| header.name.clone());
        names.filter(|name| !moves(name)).collect()
    }

    fn take_late_type(&self, headers: &mut Headers) -> Option<String> {
        if matches!(self.place, None | Some(Place::BeforeSignature)) {
            return None;
        }
        let value = headers.get(CONTENT_TYPE)?.to_owned();
        headers.remove(CONTENT_TYPE);
        Some(value)
    }
}

pub(crate) fn sends_body(method: &str, settings: &RequestSettings) -> bool {
    settings.keep_body || !WITHOUT_BODY.contains(&method)
}

fn typed_headers(def: &RequestDef) -> Headers {
    def.headers
        .iter()
        .filter(|header| !header.disabled && !header.key.trim().is_empty())
        .map(|header| {
            let value = header.value.clone().unwrap_or_default();
            (header.key.trim().to_owned(), value)
        })
        .collect()
}

/// `http://ten:matkhau@host` nghĩa là đăng nhập kiểu Basic.
fn basic_from_url(url: &WireUrl) -> Option<String> {
    let decode = |text: &str| percent_decode_str(text).collect::<Vec<u8>>();
    let mut pair = decode(url.username.as_deref()?);
    pair.push(b':');
    pair.extend(decode(url.password.as_deref().unwrap_or_default()));
    Some(format!("Basic {}", STANDARD.encode(pair)))
}

#[cfg(test)]
mod tests;
