use flate2::{Compress, Compression, Crc, FlushCompress, Status};

use super::{CHUNK, Format};

pub struct Deflater {
    format: Format,
    state: Compress,
    pending: Vec<u8>,
    crc: Crc,
    started: bool,
    ended: bool,
}

impl Deflater {
    pub fn new(format: Format) -> Self {
        let state = Compress::new(Compression::default(), format == Format::Zlib);
        Self {
            format,
            state,
            pending: vec![],
            crc: Crc::new(),
            started: false,
            ended: false,
        }
    }

    pub fn step(&mut self, input: &[u8], finish: bool) -> Vec<u8> {
        if self.format == Format::Gzip {
            self.crc.update(input);
        }
        self.pending.extend_from_slice(input);
        let mut out = Vec::with_capacity(CHUNK);
        if !self.started && self.format == Format::Gzip {
            // No file name or time is written; the last byte is the "Unix" operating system.
            out.extend([0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3]);
        }
        self.started = true;
        while !self.ended && out.len() < out.capacity() {
            let (before_in, before_out) = (self.state.total_in(), out.len());
            let flush = if finish {
                FlushCompress::Finish
            } else {
                FlushCompress::None
            };
            // Only fails when called out of order, and the order here is fixed.
            let status = self
                .state
                .compress_vec(&self.pending, &mut out, flush)
                .unwrap_or(Status::StreamEnd);
            let used = (self.state.total_in() - before_in) as usize;
            self.pending.drain(..used);
            if status == Status::StreamEnd {
                self.ended = true;
                if self.format == Format::Gzip {
                    out.extend(self.crc.sum().to_le_bytes());
                    out.extend(self.crc.amount().to_le_bytes());
                }
            } else if used == 0 && out.len() == before_out {
                break;
            }
        }
        out
    }
}
