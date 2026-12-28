use brotli_decompressor::{BrotliDecompressStream, BrotliResult, BrotliState, StandardAlloc};

use super::{DecodeFail, Layer, OUT, Output, corrupt, truncated};

type State = BrotliState<StandardAlloc, StandardAlloc, StandardAlloc>;

pub(super) struct Brotli {
    state: Box<State>,
    started: bool,
    ended: bool,
}

impl Brotli {
    pub fn new() -> Self {
        let alloc = StandardAlloc::default;
        Self {
            state: Box::new(BrotliState::new_strict(alloc(), alloc(), alloc())),
            started: false,
            ended: false,
        }
    }
}

impl Layer for Brotli {
    fn push(&mut self, data: &[u8], out: &mut Output<'_>) -> Result<(), DecodeFail> {
        if self.ended {
            return Ok(());
        }
        self.started |= !data.is_empty();
        let mut buffer = vec![0; OUT];
        let (mut left, mut at, mut total) = (data.len(), 0, 0);
        loop {
            let (mut room, mut filled) = (OUT, 0);
            let result = BrotliDecompressStream::<StandardAlloc, StandardAlloc, StandardAlloc>(
                &mut left,
                &mut at,
                data,
                &mut room,
                &mut filled,
                &mut buffer,
                &mut total,
                &mut self.state,
            );
            if filled > 0 {
                out(&buffer[..filled])?;
            }
            match result {
                BrotliResult::NeedsMoreOutput => {}
                BrotliResult::NeedsMoreInput => return Ok(()),
                BrotliResult::ResultSuccess => {
                    self.ended = true;
                    return Ok(());
                }
                BrotliResult::ResultFailure => return Err(corrupt("the br data is corrupt")),
            }
        }
    }

    fn finish(&self) -> Result<(), String> {
        if self.ended || !self.started {
            Ok(())
        } else {
            Err(truncated("br"))
        }
    }
}
