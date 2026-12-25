use flate2::{Crc, Decompress};

use super::{DecodeFail, Layer, Output, corrupt, deflate::inflate, truncated};

/// Tên file và ghi chú trong phần đầu gzip không có giới hạn, nên phải tự đặt.
const MAX_HEADER: usize = 64 * 1024;

enum State {
    Header(Vec<u8>),
    Body,
    Trailer(Vec<u8>),
    /// Sau phần nén là dữ liệu lạ. Các công cụ gzip khác cũng bỏ qua phần này.
    Ignore,
}

pub(super) struct Gzip {
    state: State,
    engine: Decompress,
    crc: Crc,
    /// Một file gzip có thể gồm nhiều phần nối nhau.
    members: usize,
}

impl Gzip {
    pub fn new() -> Self {
        Self {
            state: State::Header(vec![]),
            engine: Decompress::new(false),
            crc: Crc::new(),
            members: 0,
        }
    }
}

impl Layer for Gzip {
    fn push(&mut self, mut data: &[u8], out: &mut Output<'_>) -> Result<(), DecodeFail> {
        while !data.is_empty() {
            match &mut self.state {
                State::Ignore => return Ok(()),
                State::Header(seen) => {
                    let before = seen.len();
                    seen.extend_from_slice(data);
                    match header_len(seen) {
                        Ok(Some(len)) => {
                            data = &data[len - before..];
                            self.engine = Decompress::new(false);
                            self.crc = Crc::new();
                            self.state = State::Body;
                        }
                        Ok(None) if seen.len() <= MAX_HEADER => return Ok(()),
                        Ok(None) => return Err(corrupt("phần đầu gzip quá dài")),
                        Err(_) if self.members > 0 => self.state = State::Ignore,
                        Err(reason) => return Err(corrupt(reason)),
                    }
                }
                State::Body => {
                    let crc = &mut self.crc;
                    let (used, ended) = inflate(&mut self.engine, data, "gzip", &mut |piece| {
                        crc.update(piece);
                        out(piece)
                    })?;
                    data = &data[used..];
                    if ended {
                        self.state = State::Trailer(vec![]);
                    }
                }
                State::Trailer(seen) => {
                    let take = (8 - seen.len()).min(data.len());
                    seen.extend_from_slice(&data[..take]);
                    data = &data[take..];
                    if let [a, b, c, d, e, f, g, h] = seen[..] {
                        let sum = u32::from_le_bytes([a, b, c, d]);
                        let len = u32::from_le_bytes([e, f, g, h]);
                        if sum != self.crc.sum() || len != self.crc.amount() {
                            return Err(corrupt("dữ liệu gzip sai mã kiểm tra"));
                        }
                        self.members += 1;
                        self.state = State::Header(vec![]);
                    }
                }
            }
        }
        Ok(())
    }

    fn finish(&self) -> Result<(), String> {
        match &self.state {
            State::Ignore => Ok(()),
            State::Header(seen) if seen.is_empty() || self.members > 0 => Ok(()),
            _ => Err(truncated("gzip")),
        }
    }
}

/// Độ dài phần đầu gzip (RFC 1952 mục 2.3), hoặc `None` khi chưa đủ byte.
fn header_len(data: &[u8]) -> Result<Option<usize>, &'static str> {
    if data
        .iter()
        .zip([0x1f, 0x8b, 8])
        .any(|(got, want)| *got != want)
    {
        return Err("nội dung không phải gzip");
    }
    let Some(flags) = data.get(3) else {
        return Ok(None);
    };
    let mut at = 10;
    if flags & 4 != 0 {
        let Some(len) = data.get(at..at + 2) else {
            return Ok(None);
        };
        at += 2 + u16::from_le_bytes([len[0], len[1]]) as usize;
    }
    for text in [8, 16] {
        if flags & text != 0 {
            let rest = data.get(at..).unwrap_or_default();
            let Some(end) = rest.iter().position(|b| *b == 0) else {
                return Ok(None);
            };
            at += end + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    Ok((data.len() >= at).then_some(at))
}
