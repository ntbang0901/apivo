//! Decompresses chunk by chunk: what goes in comes out at once, so compressed SSE streams still show
//! as they arrive and decompression bombs are stopped before they take up memory.

mod brotli;
mod deflate;
mod gzip;
mod zstd;

use s1post_core::Headers;

use crate::HttpError;

/// Output buffer size. A bomb expands at most this much before each limit check.
const OUT: usize = 32 * 1024;
/// Real servers use one or two layers. Each costs memory and a level of calls, so without a cap one long
/// header is enough to crash the program.
const MAX_LAYERS: usize = 8;

pub(crate) enum DecodeFail {
    Corrupt(String),
    /// The receiver wants no more (over the limit).
    Stopped(HttpError),
}

pub(crate) type Output<'a> = dyn FnMut(&[u8]) -> Result<(), DecodeFail> + 'a;

trait Layer: Send {
    fn push(&mut self, data: &[u8], out: &mut Output<'_>) -> Result<(), DecodeFail>;
    /// No more data. Fails when the compressed stream is incomplete.
    fn finish(&self) -> Result<(), String>;
}

pub(crate) struct Decoder {
    /// The outermost layer comes first.
    layers: Vec<Box<dyn Layer>>,
}

impl Decoder {
    /// `None` when the body is not compressed. `Err` for an encoding that cannot be decoded.
    pub fn for_headers(headers: &Headers) -> Result<Option<Self>, String> {
        let mut layers: Vec<Box<dyn Layer>> = vec![];
        let transfer = codings(headers, "transfer-encoding").filter(|c| c != "chunked");
        let content = codings(headers, "content-encoding");
        // The header lists them in the order applied, so the last one is removed first.
        for coding in content.chain(transfer) {
            if layers.len() == MAX_LAYERS && coding != "identity" {
                return Err(format!("compressed with more than {MAX_LAYERS} layers"));
            }
            layers.push(match coding.as_str() {
                "identity" => continue,
                "gzip" | "x-gzip" => Box::new(gzip::Gzip::new()),
                "deflate" => Box::new(deflate::Deflate::new()),
                "br" => Box::new(brotli::Brotli::new()),
                "zstd" => Box::new(zstd::Zstd::new()?),
                other => return Err(format!("unknown content encoding \"{other}\"")),
            });
        }
        layers.reverse();
        Ok((!layers.is_empty()).then_some(Self { layers }))
    }

    pub fn push(
        &mut self,
        data: &[u8],
        out: &mut dyn FnMut(&[u8]) -> Result<(), HttpError>,
    ) -> Result<(), DecodeFail> {
        feed(&mut self.layers, data, &mut |piece| {
            out(piece).map_err(DecodeFail::Stopped)
        })
    }

    pub fn finish(&self) -> Result<(), String> {
        self.layers.iter().try_for_each(|layer| layer.finish())
    }
}

fn feed(
    layers: &mut [Box<dyn Layer>],
    data: &[u8],
    out: &mut Output<'_>,
) -> Result<(), DecodeFail> {
    match layers.split_first_mut() {
        None => out(data),
        Some((first, rest)) => first.push(data, &mut |piece| feed(rest, piece, out)),
    }
}

fn codings<'a>(headers: &'a Headers, name: &'a str) -> impl Iterator<Item = String> + 'a {
    headers
        .get_all(name)
        .flat_map(|value| value.split(','))
        .map(|coding| coding.trim().to_ascii_lowercase())
        .filter(|coding| !coding.is_empty())
}

fn corrupt(reason: impl Into<String>) -> DecodeFail {
    DecodeFail::Corrupt(reason.into())
}

fn truncated(kind: &str) -> String {
    format!("the {kind} data is cut off")
}

#[cfg(test)]
mod tests;
