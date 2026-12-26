//! Giải nén theo từng đoạn: đưa vào bao nhiêu thì lấy ra ngay bấy nhiêu, để luồng SSE có nén
//! vẫn hiện dần và bom nén bị chặn trước khi chiếm bộ nhớ.

mod brotli;
mod deflate;
mod gzip;
mod zstd;

use s1post_core::Headers;

use crate::HttpError;

/// Kích thước bộ đệm đầu ra. Bom nén chỉ bung tối đa chừng này trước mỗi lần kiểm tra giới hạn.
const OUT: usize = 32 * 1024;
/// Server thật dùng một hoặc hai lớp. Mỗi lớp tốn bộ nhớ và một tầng gọi hàm, nên không chặn thì
/// một header dài đủ làm sập chương trình.
const MAX_LAYERS: usize = 8;

pub(crate) enum DecodeFail {
    Corrupt(String),
    /// Bên nhận không muốn lấy tiếp (quá giới hạn).
    Stopped(HttpError),
}

pub(crate) type Output<'a> = dyn FnMut(&[u8]) -> Result<(), DecodeFail> + 'a;

trait Layer: Send {
    fn push(&mut self, data: &[u8], out: &mut Output<'_>) -> Result<(), DecodeFail>;
    /// Đã hết dữ liệu. Báo lỗi nếu luồng nén còn dở.
    fn finish(&self) -> Result<(), String>;
}

pub(crate) struct Decoder {
    /// Lớp nén ngoài cùng đứng đầu.
    layers: Vec<Box<dyn Layer>>,
}

impl Decoder {
    /// `None` khi body không nén. `Err` khi có kiểu nén không biết cách mở.
    pub fn for_headers(headers: &Headers) -> Result<Option<Self>, String> {
        let mut layers: Vec<Box<dyn Layer>> = vec![];
        let transfer = codings(headers, "transfer-encoding").filter(|c| c != "chunked");
        let content = codings(headers, "content-encoding");
        // Header ghi theo thứ tự lúc nén, nên lớp cuối cùng phải mở trước.
        for coding in content.chain(transfer) {
            if layers.len() == MAX_LAYERS && coding != "identity" {
                return Err(format!("nén quá {MAX_LAYERS} lớp"));
            }
            layers.push(match coding.as_str() {
                "identity" => continue,
                "gzip" | "x-gzip" => Box::new(gzip::Gzip::new()),
                "deflate" => Box::new(deflate::Deflate::new()),
                "br" => Box::new(brotli::Brotli::new()),
                "zstd" => Box::new(zstd::Zstd::new()?),
                other => return Err(format!("không biết kiểu nén \"{other}\"")),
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
    format!("dữ liệu {kind} bị cắt giữa chừng")
}

#[cfg(test)]
mod tests;
