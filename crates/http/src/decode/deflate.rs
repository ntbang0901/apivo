use flate2::{Decompress, FlushDecompress, Status};

use super::{DecodeFail, Layer, OUT, Output, corrupt, truncated};

/// Inflates `data`; returns the number of bytes used and whether the compressed stream has ended.
pub(super) fn inflate(
    engine: &mut Decompress,
    data: &[u8],
    kind: &str,
    out: &mut Output<'_>,
) -> Result<(usize, bool), DecodeFail> {
    let mut buffer = vec![0; OUT];
    let mut used = 0;
    loop {
        let (before_in, before_out) = (engine.total_in(), engine.total_out());
        let status = engine
            .decompress(&data[used..], &mut buffer, FlushDecompress::None)
            .map_err(|_| corrupt(format!("the {kind} data is corrupt")))?;
        used += (engine.total_in() - before_in) as usize;
        let produced = (engine.total_out() - before_out) as usize;
        if produced > 0 {
            out(&buffer[..produced])?;
        }
        if status == Status::StreamEnd {
            return Ok((used, true));
        }
        // Some turns only flush what is left in the window without reading a byte, so check both.
        if produced == 0 && engine.total_in() == before_in {
            return Ok((used, false));
        }
    }
}

/// `deflate` in HTTP means zlib, but many servers send raw deflate.
pub(super) struct Deflate {
    engine: Option<Decompress>,
    /// Holds the first byte until there are two to tell the two forms apart.
    start: Vec<u8>,
    ended: bool,
}

impl Deflate {
    pub fn new() -> Self {
        Self {
            engine: None,
            start: vec![],
            ended: false,
        }
    }
}

impl Layer for Deflate {
    fn push(&mut self, data: &[u8], out: &mut Output<'_>) -> Result<(), DecodeFail> {
        if self.ended {
            return Ok(());
        }
        let held;
        let (engine, data) = match &mut self.engine {
            Some(engine) => (engine, data),
            None => {
                self.start.extend_from_slice(data);
                let [first, second, ..] = self.start[..] else {
                    return Ok(());
                };
                let zlib = first & 0x0f == 8 && u16::from_be_bytes([first, second]) % 31 == 0;
                held = std::mem::take(&mut self.start);
                (self.engine.insert(Decompress::new(zlib)), &held[..])
            }
        };
        self.ended = inflate(engine, data, "deflate", out)?.1;
        Ok(())
    }

    fn finish(&self) -> Result<(), String> {
        if self.ended || (self.engine.is_none() && self.start.is_empty()) {
            Ok(())
        } else {
            Err(truncated("deflate"))
        }
    }
}
