use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use s1post_core::Headers;

use crate::{
    HttpError, Observer, Progress,
    decode::{DecodeFail, Decoder},
};

/// Phần thừa cho dữ liệu nén lớn hơn dữ liệu gốc, chuyện thường gặp với body nhỏ.
const RAW_SLACK: u64 = 64 * 1024;

/// Nơi nhận body: giải nén, kiểm tra giới hạn, báo cho observer, rồi giữ lại.
pub(crate) struct BodySink {
    decoder: Option<Decoder>,
    /// Byte trên dây, giữ lại phòng khi giải nén hỏng. Rỗng khi body không nén.
    raw: BytesMut,
    body: BytesMut,
    received: u64,
    limit: Option<u64>,
    observer: Option<Arc<dyn Observer>>,
    decode_error: Option<String>,
    warning: Option<String>,
}

pub(crate) struct Outcome {
    pub body: Bytes,
    pub received: u64,
    pub decode_error: Option<String>,
    pub warning: Option<String>,
}

/// Dữ liệu nén gần như không bao giờ là chữ đọc được. Body thế này là server khai nén mà quên nén,
/// và vài kiểu nén vẫn bung được nó ra rác.
fn is_text(raw: &[u8]) -> bool {
    std::str::from_utf8(raw).is_ok_and(|text| {
        let mut characters = text.chars();
        characters.all(|c| !c.is_control() || matches!(c, '\t' | '\r' | '\n'))
    })
}

impl BodySink {
    pub fn new(headers: &Headers, limit: Option<u64>, observer: Option<Arc<dyn Observer>>) -> Self {
        let (decoder, decode_error) = match Decoder::for_headers(headers) {
            Ok(decoder) => (decoder, None),
            Err(reason) => (None, Some(reason)),
        };
        Self {
            decoder,
            raw: BytesMut::new(),
            body: BytesMut::new(),
            received: 0,
            limit,
            observer,
            decode_error,
            warning: None,
        }
    }

    pub fn push(&mut self, data: &[u8]) -> Result<(), HttpError> {
        self.received += data.len() as u64;
        let Some(mut decoder) = self.decoder.take() else {
            return self.accept(data);
        };
        self.raw.extend_from_slice(data);
        if let Some(limit) = self.limit
            && self.raw.len() as u64 > limit.saturating_add(RAW_SLACK)
        {
            return Err(HttpError::BodyTooLarge { limit });
        }
        match decoder.push(data, &mut |piece| self.accept(piece)) {
            Ok(()) => {
                self.decoder = Some(decoder);
                Ok(())
            }
            Err(DecodeFail::Stopped(error)) => Err(error),
            Err(DecodeFail::Corrupt(reason)) => self.fall_back_to_raw(reason),
        }
    }

    /// Hết body: kiểm tra dữ liệu nén có trọn vẹn không.
    ///
    /// Có server chỉ đẩy dữ liệu ra mà không ghi phần đuôi. Chữ đã giải nén được vẫn đúng nên
    /// giữ lại, như trình duyệt và Postman.
    pub fn end(&mut self) -> Result<(), HttpError> {
        match self.decoder.take().map(|decoder| decoder.finish()) {
            Some(Err(reason)) if self.body.is_empty() || is_text(&self.raw) => {
                self.fall_back_to_raw(reason)
            }
            Some(Err(reason)) => {
                self.warning = Some(format!("{reason}, chỉ giữ phần giải nén được"));
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Số byte trên dây đã nhận.
    pub fn received(&self) -> u64 {
        self.received
    }

    pub fn finish(self) -> Outcome {
        Outcome {
            body: self.body.freeze(),
            received: self.received,
            decode_error: self.decode_error,
            warning: self.warning,
        }
    }

    fn accept(&mut self, data: &[u8]) -> Result<(), HttpError> {
        if let Some(limit) = self.limit
            && self.body.len() as u64 + data.len() as u64 > limit
        {
            return Err(HttpError::BodyTooLarge { limit });
        }
        self.body.extend_from_slice(data);
        if let Some(observer) = &self.observer {
            observer.on_progress(Progress::Chunk(Bytes::copy_from_slice(data)));
        }
        Ok(())
    }

    fn fall_back_to_raw(&mut self, reason: String) -> Result<(), HttpError> {
        self.decode_error = Some(reason);
        let seen = !std::mem::take(&mut self.body).is_empty();
        let raw = std::mem::take(&mut self.raw);
        if seen {
            // Observer đã hiện một phần bản giải nén; trộn thêm byte thô vào chỉ làm rối.
            self.observer = None;
        }
        self.accept(&raw)
    }
}
