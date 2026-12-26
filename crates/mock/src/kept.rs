//! Phần của một body được giữ lại trong nhật ký.

use std::borrow::Cow;

use base64::{Engine, engine::general_purpose::STANDARD};

use crate::log::{KEPT_BODY, Mask};

/// Đọc thừa chừng này rồi bỏ đi sau khi che, để không sót nửa giá trị bí mật ở chỗ cắt.
const EDGE: usize = 64 * 1024;
/// Mỗi byte không phải chữ được đổi thành một chữ từ đây trở đi trong lúc che, rồi đổi lại.
const FIRST_BYTE: u32 = 0xF_0000;

/// Không che gì, cho bản chỉ nằm trong bộ nhớ.
pub(crate) struct Bare;

impl Mask for Bare {
    fn field(&self, _: &str, value: &str) -> String {
        value.to_owned()
    }

    fn url(&self, url: &str) -> String {
        url.to_owned()
    }

    fn body(&self, text: &str) -> String {
        text.to_owned()
    }
}

pub(crate) struct Kept {
    pub text: String,
    /// `text` là base64 vì body không phải chữ.
    pub base64: bool,
    pub cut: bool,
}

/// Người gọi đợi việc này xong mới nhận được câu trả lời, nên chỉ đọc phần đầu của body dài.
pub(crate) fn kept(mask: &dyn Mask, body: &[u8]) -> Kept {
    let whole = std::str::from_utf8(body);
    let (text, is_all_read) = match whole {
        Ok(text) => {
            let part = first_part(text, KEPT_BODY + EDGE);
            (Cow::Borrowed(part), part.len() == text.len())
        }
        Err(_) => {
            let part = &body[..body.len().min(KEPT_BODY + EDGE)];
            (Cow::Owned(readable(part)), part.len() == body.len())
        }
    };
    let masked = mask.body(&text);
    let sure = match is_all_read {
        true => masked.as_str(),
        false => first_part(&masked, masked.len().saturating_sub(EDGE)),
    };
    if whole.is_ok() {
        let text = first_part(sure, KEPT_BODY);
        return Kept {
            text: text.to_owned(),
            base64: false,
            cut: !is_all_read || text.len() < sure.len(),
        };
    }
    let mut bytes = unreadable(sure);
    let cut = !is_all_read || bytes.len() > KEPT_BODY;
    bytes.truncate(KEPT_BODY);
    Kept {
        text: STANDARD.encode(bytes),
        base64: true,
        cut,
    }
}

/// Phần đầu vừa giới hạn, không cắt giữa một chữ.
fn first_part(text: &str, limit: usize) -> &str {
    let mut end = limit.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn readable(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        text.push_str(chunk.valid());
        let others = chunk.invalid().iter();
        text.extend(others.filter_map(|byte| char::from_u32(FIRST_BYTE + u32::from(*byte))));
    }
    text
}

fn unreadable(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    for letter in text.chars() {
        match u8::try_from(u32::from(letter).wrapping_sub(FIRST_BYTE)) {
            Ok(byte) => bytes.push(byte),
            Err(_) => bytes.extend_from_slice(letter.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    bytes
}
