//! The 5 byte frame before every message: one compression flag byte and four length bytes.

use std::io::Read;

use bytes::{Buf, BufMut, Bytes, BytesMut};
use flate2::read::GzDecoder;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("a message of {size} bytes is larger than the limit of {max} bytes set in Settings")]
    TooLarge { size: u64, max: u64 },
    #[error("the server compressed the message in a way that cannot be read yet")]
    Encoding,
    #[error("the compressed message is corrupt")]
    Broken,
    #[error("the server sent a frame that is not valid gRPC")]
    Flag,
}

/// One uncompressed message with its frame.
pub fn encode(message: &[u8]) -> Bytes {
    let mut out = BytesMut::with_capacity(message.len() + 5);
    out.put_u8(0);
    out.put_u32(u32::try_from(message.len()).unwrap_or(u32::MAX));
    out.extend_from_slice(message);
    out.freeze()
}

/// Assembles received chunks, cut anywhere, into messages.
#[derive(Debug, Default)]
pub struct Frames {
    held: BytesMut,
    /// `None` means no limit.
    max: Option<u64>,
    gzip: bool,
}

impl Frames {
    /// `encoding` is the server's `grpc-encoding` header.
    pub fn new(max: Option<u64>, encoding: Option<&str>) -> Self {
        Self {
            held: BytesMut::new(),
            max,
            gzip: encoding.is_some_and(|encoding| encoding.eq_ignore_ascii_case("gzip")),
        }
    }

    pub fn push(&mut self, data: &[u8]) {
        self.held.extend_from_slice(data);
    }

    /// The next message whose bytes are complete. The size is checked as soon as the length is known, before allocating.
    pub fn next_message(&mut self) -> Result<Option<Bytes>, FrameError> {
        let Some(head) = self.held.get(..5) else {
            return Ok(None);
        };
        let flag = head[0];
        if flag > 1 {
            return Err(FrameError::Flag);
        }
        let size = u32::from_be_bytes([head[1], head[2], head[3], head[4]]);
        self.check(u64::from(size))?;
        let size = size as usize;
        if self.held.len() < 5 + size {
            self.held.reserve(5 + size - self.held.len());
            return Ok(None);
        }
        self.held.advance(5);
        let data = self.held.split_to(size).freeze();
        if flag == 0 {
            return Ok(Some(data));
        }
        if !self.gzip {
            return Err(FrameError::Encoding);
        }
        self.unzip(&data).map(Some)
    }

    /// Bytes of an incomplete message remain.
    pub fn is_partial(&self) -> bool {
        !self.held.is_empty()
    }

    fn check(&self, size: u64) -> Result<(), FrameError> {
        match self.max {
            Some(max) if size > max => Err(FrameError::TooLarge { size, max }),
            _ => Ok(()),
        }
    }

    fn unzip(&self, data: &[u8]) -> Result<Bytes, FrameError> {
        let mut out = vec![];
        // Read one byte extra to know it is too large without decompressing all of it.
        let limit = self.max.map_or(u64::MAX, |max| max.saturating_add(1));
        GzDecoder::new(data)
            .take(limit)
            .read_to_end(&mut out)
            .map_err(|_| FrameError::Broken)?;
        self.check(out.len() as u64)?;
        Ok(out.into())
    }
}
