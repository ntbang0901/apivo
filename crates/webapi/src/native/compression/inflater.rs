use flate2::{Crc, Decompress, FlushDecompress, Status};

use super::{CHUNK, Format};

#[derive(PartialEq)]
enum Stage {
    Header,
    Body,
    Trailer,
    Done,
}

pub struct Inflater {
    stage: Stage,
    gzip: bool,
    state: Decompress,
    pending: Vec<u8>,
    crc: Crc,
}

impl Inflater {
    pub fn new(format: Format) -> Self {
        let gzip = format == Format::Gzip;
        Self {
            stage: if gzip { Stage::Header } else { Stage::Body },
            gzip,
            state: Decompress::new(format == Format::Zlib),
            pending: vec![],
            crc: Crc::new(),
        }
    }

    pub fn step(
        &mut self,
        input: &[u8],
        finish: bool,
    ) -> std::result::Result<Vec<u8>, &'static str> {
        self.pending.extend_from_slice(input);
        let mut out = vec![];
        if self.stage == Stage::Header
            && let Some(size) = gzip_header(&self.pending)?
        {
            self.pending.drain(..size);
            self.stage = Stage::Body;
        }
        if self.stage == Stage::Body {
            out.reserve_exact(CHUNK);
            let before = self.state.total_in();
            let status = self
                .state
                .decompress_vec(&self.pending, &mut out, FlushDecompress::None)
                .map_err(|_| "The compressed data is corrupted")?;
            self.pending
                .drain(..(self.state.total_in() - before) as usize);
            self.crc.update(&out);
            if status == Status::StreamEnd {
                self.stage = if self.gzip {
                    Stage::Trailer
                } else {
                    Stage::Done
                };
            }
        }
        if self.stage == Stage::Trailer && self.pending.len() >= 8 {
            let expected = [
                self.crc.sum().to_le_bytes(),
                self.crc.amount().to_le_bytes(),
            ]
            .concat();
            if self.pending[..8] != expected[..] {
                return Err("The compressed data is corrupted: checksum mismatch");
            }
            self.pending.drain(..8);
            self.stage = Stage::Done;
        }
        if self.stage == Stage::Done && !self.pending.is_empty() {
            return Err("There is extra data after the compressed part");
        }
        if finish && out.is_empty() && self.stage != Stage::Done {
            return Err("The compressed data is cut off");
        }
        Ok(out)
    }
}

/// Length of the gzip header (RFC 1952), or `None` when not all of it has arrived.
pub fn gzip_header(data: &[u8]) -> std::result::Result<Option<usize>, &'static str> {
    const BAD: &str = "The data is not gzip";
    if !b"\x1f\x8b\x08".starts_with(&data[..data.len().min(3)]) {
        return Err(BAD);
    }
    let Some(&flags) = data.get(3) else {
        return Ok(None);
    };
    if flags & 0xe0 != 0 {
        return Err(BAD);
    }
    let mut size = 10;
    if flags & 4 != 0 {
        let Some(length) = data.get(size..size + 2) else {
            return Ok(None);
        };
        size += 2 + usize::from(u16::from_le_bytes([length[0], length[1]]));
    }
    // File name then comment, each ending with a 0 byte.
    for bit in [8, 16] {
        if flags & bit != 0 {
            let rest = data.get(size..).unwrap_or_default();
            let Some(end) = rest.iter().position(|&b| b == 0) else {
                return Ok(None);
            };
            size += end + 1;
        }
    }
    if flags & 2 != 0 {
        size += 2;
    }
    Ok((data.len() >= size).then_some(size))
}
