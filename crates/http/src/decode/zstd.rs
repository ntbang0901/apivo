use zstd_safe::{DCtx, InBuffer, OutBuffer, get_error_name};

use super::{DecodeFail, Layer, OUT, Output, corrupt, truncated};

pub(super) struct Zstd {
    engine: DCtx<'static>,
    /// At a boundary between two frames, where stopping is valid.
    between_frames: bool,
    frames: usize,
    ignore: bool,
}

impl Zstd {
    pub fn new() -> Result<Self, String> {
        let engine = DCtx::try_create().ok_or("not enough memory to decompress zstd")?;
        Ok(Self {
            engine,
            between_frames: true,
            frames: 0,
            ignore: false,
        })
    }
}

impl Layer for Zstd {
    fn push(&mut self, data: &[u8], out: &mut Output<'_>) -> Result<(), DecodeFail> {
        let mut buffer = vec![0; OUT];
        let mut input = InBuffer::around(data);
        while !self.ignore {
            if self.between_frames && input.pos() == data.len() {
                break;
            }
            let mut output = OutBuffer::around(&mut buffer[..]);
            let hint = match self.engine.decompress_stream(&mut output, &mut input) {
                Ok(hint) => hint,
                Err(_) if self.between_frames && self.frames > 0 => {
                    self.ignore = true;
                    break;
                }
                Err(code) => {
                    let name = get_error_name(code);
                    return Err(corrupt(format!("the zstd data is corrupt: {name}")));
                }
            };
            let filled = output.pos();
            if filled > 0 {
                out(&buffer[..filled])?;
            }
            self.between_frames = hint == 0;
            self.frames += usize::from(hint == 0);
            if input.pos() == data.len() && filled < OUT {
                break;
            }
        }
        Ok(())
    }

    fn finish(&self) -> Result<(), String> {
        if self.between_frames || self.ignore {
            Ok(())
        } else {
            Err(truncated("zstd"))
        }
    }
}
