//! Đọc chữ, giá trị và byte của một response theo từng phần.

use s1post_inspect::{
    json::{self, Segment},
    shape::{self, Shape},
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    kind::{ContentKind, is_svg, media},
    view::{CharsetSource, View, ViewOf},
};
use crate::{ApiError, ctx::Ctx, route::Route};

/// Mỗi lần chỉ gửi chừng này byte thô.
const MOST_BYTES: usize = 256 * 1024;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("response.view", view),
        Route::new("response.part", part),
        Route::new("response.at", at),
        Route::new("response.value", value),
        Route::new("response.shape", shape),
        Route::new("response.bytes", bytes),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ViewInfo {
    kind: ContentKind,
    /// Loại app tự nhận, dù người dùng có chọn loại khác.
    detected: ContentKind,
    /// Tên chuẩn, ví dụ `windows-1258`.
    charset: String,
    charset_source: CharsetSource,
    /// Chữ là bản đã làm đẹp.
    pretty: bool,
    problem: Option<ViewProblem>,
    /// Có byte không hợp với bộ mã, đã thay bằng `�`.
    broken: bool,
    /// Số phần của chữ, xin bằng `response.part`. 0 khi trống hoặc khi nội dung không phải là chữ.
    parts: usize,
    /// Số đơn vị UTF-16, tức `length` trong JavaScript.
    length: usize,
    lines: usize,
    /// Số kết quả lọc. `null` khi không lọc.
    results: Option<usize>,
    /// Hiện được như một ảnh SVG.
    svg: bool,
}

/// Chỗ đầu tiên không làm đẹp được.
#[derive(Serialize, TS)]
struct ViewProblem {
    message: String,
    line: usize,
    column: usize,
}

#[derive(Deserialize, TS)]
struct ReadView {
    view: ViewOf,
}

async fn view(ctx: Ctx, params: ReadView) -> Result<ViewInfo, ApiError> {
    let mime = ctx.response(&params.view.id)?.mime.clone();
    ctx.look(params.view, move |view| {
        let problem = view.problem.as_ref().map(|problem| ViewProblem {
            message: problem.message.clone(),
            line: problem.line,
            column: problem.column,
        });
        Ok(ViewInfo {
            kind: view.kind,
            detected: view.detected,
            charset: view.charset.to_owned(),
            charset_source: view.charset_source,
            pretty: view.pretty,
            problem,
            broken: view.broken,
            parts: view.parts.len(),
            length: view.text.encode_utf16().count(),
            lines: view.text.lines().count().max(1),
            results: view.results,
            svg: view.kind == ContentKind::Xml && is_svg(&mime, view.source()),
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct ReadPart {
    view: ViewOf,
    index: usize,
}

async fn part(ctx: Ctx, params: ReadPart) -> Result<String, ApiError> {
    let ReadPart { view, index } = params;
    ctx.look(view, move |view| {
        let part = view.part(index).map(str::to_owned);
        part.ok_or_else(|| ApiError::invalid(format!("nội dung này không có phần {index}")))
    })
    .await
}

/// Một chỗ trong chữ của cách nhìn, như trong khung soạn thảo.
#[derive(Deserialize, TS)]
struct ReadValue {
    view: ViewOf,
    /// Tính từ 1.
    line: usize,
    /// Số đơn vị UTF-16 đứng trước trong dòng.
    column: usize,
}

#[derive(Serialize, TS)]
#[serde(untagged)]
enum PathPart {
    Name(String),
    Index(usize),
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "lowercase")]
enum ValueKind {
    Object,
    Array,
    String,
    Number,
    Boolean,
    Null,
}

#[derive(Serialize, TS)]
struct ValuePlace {
    /// `null` khi giá trị do biểu thức lọc tạo ra, không nằm trong response.
    path: Option<Vec<PathPart>>,
    kind: ValueKind,
}

/// Giá trị JSON ở một chỗ. `null` khi chỗ đó nằm ngoài mọi giá trị.
async fn at(ctx: Ctx, params: ReadValue) -> Result<Option<ValuePlace>, ApiError> {
    let ReadValue { view, line, column } = params;
    ctx.look(view, move |view| {
        Ok(find(view, line, column).map(|(path, raw)| ValuePlace {
            path: path.map(|path| path.into_iter().map(PathPart::from).collect()),
            kind: kind_of(raw),
        }))
    })
    .await
}

/// Chữ JSON của giá trị ở một chỗ, thụt vào từ đầu dòng nếu cách nhìn đang làm đẹp.
async fn value(ctx: Ctx, params: ReadValue) -> Result<Option<String>, ApiError> {
    let ReadValue { view, line, column } = params;
    let indent = view.indent.clone();
    ctx.look(view, move |view| {
        let Some((_, raw)) = find(view, line, column) else {
            return Ok(None);
        };
        let laid_out = indent
            .filter(|_| view.pretty)
            .and_then(|indent| json::pretty(raw, &indent).ok());
        Ok(Some(laid_out.unwrap_or_else(|| raw.to_owned())))
    })
    .await
}

fn find(view: &View, line: usize, column: usize) -> Option<(Option<Vec<Segment>>, &str)> {
    let at = byte_at(&view.text, line, column)?;
    view.value_at(end_of_value(&view.text, at).unwrap_or(at))
}

/// Bấm vào khoảng trống bên phải một dòng là chỉ giá trị kết thúc ở dòng đó, chứ không phải cả phần
/// bao quanh. Trả về chữ cuối cùng của giá trị ấy.
fn end_of_value(text: &str, at: usize) -> Option<usize> {
    let rest = text[at..].split(['\n', '\r']).next()?;
    if !rest.trim_start().trim_start_matches(',').trim().is_empty() {
        return None;
    }
    let start = text[..at].rfind(['\n', '\r']).map_or(0, |end| end + 1);
    let line = text[start..at].trim_end().trim_end_matches(',').trim_end();
    let (last, _) = line.char_indices().next_back()?;
    Some(start + last)
}

/// Dòng kết thúc bằng `\r\n`, `\n` hoặc `\r`, giống khung soạn thảo.
fn byte_at(text: &str, line: usize, column: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut start = 0;
    for _ in 1..line {
        let end = bytes[start..]
            .iter()
            .position(|b| matches!(b, b'\n' | b'\r'))?
            + start;
        start = end
            + if bytes[end..].starts_with(b"\r\n") {
                2
            } else {
                1
            };
    }
    let mut left = column;
    for (at, letter) in text[start..].char_indices() {
        if left == 0 || matches!(letter, '\n' | '\r') {
            return Some(start + at);
        }
        left = left.saturating_sub(letter.len_utf16());
    }
    Some(text.len())
}

fn kind_of(raw: &str) -> ValueKind {
    match raw.as_bytes().first() {
        Some(b'{') => ValueKind::Object,
        Some(b'[') => ValueKind::Array,
        Some(b'"') => ValueKind::String,
        Some(b't' | b'f') => ValueKind::Boolean,
        Some(b'n') => ValueKind::Null,
        _ => ValueKind::Number,
    }
}

impl From<Segment> for PathPart {
    fn from(segment: Segment) -> Self {
        match segment {
            Segment::Name(name) => Self::Name(name),
            Segment::Index(index) => Self::Index(index),
        }
    }
}

/// Các khóa có thật, để gợi ý khi viết biểu thức lọc.
async fn shape(ctx: Ctx, params: ReadView) -> Result<Shape, ApiError> {
    ctx.look(params.view, |view| {
        Ok(match view.kind {
            _ if view.is_json() => shape::of_json(view.source()),
            ContentKind::Xml | ContentKind::Html => shape::of_xml(view.source()),
            _ => Shape::new(),
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct ReadBytes {
    id: String,
    from: usize,
    count: usize,
}

#[derive(Serialize, TS)]
struct SomeBytes {
    total: usize,
    /// Mỗi byte là hai chữ số hệ 16.
    hex: String,
    /// Loại nhận ra được từ các byte đầu, ví dụ `image/png`.
    mime: Option<String>,
}

async fn bytes(ctx: Ctx, params: ReadBytes) -> Result<SomeBytes, ApiError> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let body = &ctx.response(&params.id)?.body;
    let from = params.from.min(body.len());
    let to = from
        .saturating_add(params.count.min(MOST_BYTES))
        .min(body.len());
    let digit = |half: u8| char::from(DIGITS[usize::from(half)]);
    Ok(SomeBytes {
        total: body.len(),
        hex: body[from..to]
            .iter()
            .flat_map(|byte| [digit(byte >> 4), digit(byte & 15)])
            .collect(),
        mime: media(body).map(|(_, mime)| mime.to_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::byte_at;

    #[test]
    fn a_place_is_counted_the_way_the_editor_does() {
        let text = "a\r\n🦗ế\rb\n";
        assert_eq!(byte_at(text, 1, 1), Some(1));
        assert_eq!(byte_at(text, 1, 9), Some(1));
        assert_eq!(byte_at(text, 2, 0), Some(3));
        assert_eq!(byte_at(text, 2, 2), Some(7));
        assert_eq!(byte_at(text, 2, 3), Some(10));
        assert_eq!(byte_at(text, 3, 0), Some(11));
        assert_eq!(byte_at(text, 4, 0), Some(13));
        assert_eq!(byte_at(text, 5, 0), None);
    }
}
