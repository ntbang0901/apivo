//! Reads a response's text, values and bytes in parts.

use s1post_inspect::{
    json::{self, Segment},
    mp4,
    shape::{self, Shape},
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    kind::{ContentKind, is_svg},
    view::{CharsetSource, View, ViewOf},
};
use crate::{ApiError, ctx::Ctx, route::Route};

/// At most this many raw bytes per call.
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
    /// The type the app detects, whatever the user chose.
    detected: ContentKind,
    /// Standard name, such as `windows-1258`.
    charset: String,
    charset_source: CharsetSource,
    /// The text is beautified.
    pretty: bool,
    problem: Option<ViewProblem>,
    /// Some bytes did not fit the charset and were replaced with `�`.
    broken: bool,
    /// Number of text parts, asked with `response.part`. 0 when empty or not text.
    parts: usize,
    /// UTF-16 units, JavaScript's `length`.
    length: usize,
    lines: usize,
    /// Filter results. `null` without a filter.
    results: Option<usize>,
    /// Can be shown as an SVG image.
    svg: bool,
    /// Values in this text have paths in the response.
    has_paths: bool,
    /// This audio or video is only a segment and cannot play alone.
    piece: Option<MediaPiece>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum MediaPiece {
    /// Only the header part, no picture or sound yet.
    Opening,
    /// The header part is missing.
    Middle,
}

/// The first place that could not be beautified.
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
    let response = ctx.response(&params.view.id)?;
    let mime = response.mime.clone();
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
            has_paths: view.has_paths(),
            piece: match view.kind {
                ContentKind::Video | ContentKind::Audio => piece(&response.body),
                _ => None,
            },
        })
    })
    .await
}

fn piece(body: &[u8]) -> Option<MediaPiece> {
    mp4::piece(body).map(|piece| match piece {
        mp4::Piece::Opening => MediaPiece::Opening,
        mp4::Piece::Middle => MediaPiece::Middle,
    })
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
        part.ok_or_else(|| ApiError::invalid(format!("this content has no part {index}")))
    })
    .await
}

/// A position in the view's text, as in the editor.
#[derive(Deserialize, TS)]
struct ReadValue {
    view: ViewOf,
    /// From 1.
    line: usize,
    /// UTF-16 units before it on the line.
    column: usize,
}

#[derive(Serialize, TS)]
#[serde(untagged)]
enum PathPart {
    Name(String),
    Index(usize),
}

#[derive(Serialize, TS)]
struct ValuePlace {
    /// `null` when a filter expression produced the value, or the response is several concatenated
    /// values.
    path: Option<Vec<PathPart>>,
}

/// The JSON value at a position. `null` outside every value.
async fn at(ctx: Ctx, params: ReadValue) -> Result<Option<ValuePlace>, ApiError> {
    let ReadValue { view, line, column } = params;
    ctx.look(view, move |view| {
        Ok(find(view, line, column).map(|(path, _)| ValuePlace {
            path: path.map(|path| path.into_iter().map(PathPart::from).collect()),
        }))
    })
    .await
}

/// The JSON text of the value at a position, indented from the line start if the view beautifies.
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

/// Clicking the blank space right of a line means the value ending there, not the whole enclosing
/// one. Returns that value's last character.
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

/// Lines end with `\r\n`, `\n` or `\r`, like the editor.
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

impl From<Segment> for PathPart {
    fn from(segment: Segment) -> Self {
        match segment {
            Segment::Name(name) => Self::Name(name),
            Segment::Index(index) => Self::Index(index),
        }
    }
}

/// Keys that exist in the JSON, to suggest while writing a filter.
async fn shape(ctx: Ctx, params: ReadView) -> Result<Shape, ApiError> {
    ctx.look(params.view, |view| {
        Ok(if view.is_json() {
            shape::of_json(view.source())
        } else {
            Shape::new()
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

/// Each byte is two hex digits. Returns less at the end or when too much is asked.
async fn bytes(ctx: Ctx, params: ReadBytes) -> Result<String, ApiError> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let body = &ctx.response(&params.id)?.body;
    let from = params.from.min(body.len());
    let to = from
        .saturating_add(params.count.min(MOST_BYTES))
        .min(body.len());
    let digit = |half: u8| char::from(DIGITS[usize::from(half)]);
    Ok(body[from..to]
        .iter()
        .flat_map(|byte| [digit(byte >> 4), digit(byte & 15)])
        .collect())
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
