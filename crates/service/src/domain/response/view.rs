//! One view of a body: which charset, which filter, beautified or not. The UI repeats the whole
//! view on each call, so nothing needs opening and closing.

use std::{
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use s1post_inspect::{
    BadExpression, Filtered, Origins, Problem,
    charset::{self, Source},
    jq, json, jsonpath, msgpack,
    sse::{self, Event},
    table::Table,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use super::kind::{ContentKind, is_json};
use crate::{ApiError, ctx::Ctx, domain::text::pretty};

/// An expression running longer is almost surely an endless loop.
const PATIENCE: Duration = Duration::from_secs(10);
/// Text goes to the UI this many bytes at a time, so it can draw in between.
const PART: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub(crate) struct ViewOf {
    /// Name of the response in memory.
    pub id: String,
    /// The `Content-Type` header value as is.
    pub content_type: String,
    /// The type the user chose. Missing lets the app detect.
    pub kind: Option<ContentKind>,
    /// The charset the user chose. Missing lets the app detect.
    pub charset: Option<String>,
    /// Indent per level. When set, the text is beautified if the app can for this type.
    pub indent: Option<String>,
    pub filter: Option<Filter>,
    /// Try reading as JSON first, whatever the server declares.
    #[serde(default)]
    pub json_first: bool,
    /// The text is the body bytes in base64, neither decoded nor beautified.
    pub base64: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub(crate) struct Filter {
    pub language: FilterLanguage,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum FilterLanguage {
    JsonPath,
    Jq,
}

/// Why this charset was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CharsetSource {
    Chosen,
    Header,
    /// A mark at the start of the content.
    Mark,
    /// A declaration inside HTML or XML.
    Content,
    Default,
}

pub(crate) struct View {
    pub kind: ContentKind,
    /// The type the app detects, whatever the user chose.
    pub detected: ContentKind,
    pub charset: &'static str,
    pub charset_source: CharsetSource,
    /// `text` is beautified.
    pub pretty: bool,
    /// Why it could not be beautified.
    pub problem: Option<Problem>,
    /// Some bytes did not fit the charset.
    pub broken: bool,
    pub text: Arc<str>,
    /// End of each part, in bytes.
    pub parts: Vec<usize>,
    pub results: Option<usize>,
    /// The unfiltered version.
    source: Arc<str>,
    origins: Option<Origins>,
    /// The original is exactly one JSON value.
    single: OnceLock<bool>,
    table: OnceLock<Option<Table>>,
    events: OnceLock<Vec<Event>>,
    pub order: Mutex<Option<(Order, Arc<[u32]>)>>,
}

/// Text of the head of a body, beautified if JSON. `None` when not text.
pub(crate) fn head_text(
    mime: &str,
    content_type: &str,
    head: &[u8],
    is_cut: bool,
    indent: &str,
) -> Option<String> {
    let kind = ContentKind::guess(mime, head);
    if !kind.is_text() || kind == ContentKind::MsgPack {
        return None;
    }
    let (charset, _) = charset::detect(content_type, head);
    let text = charset::decode(head, charset)?.text;
    Some(match kind {
        ContentKind::Json if is_cut => json::pretty_head(&text, indent),
        ContentKind::Json => json::pretty(&text, indent).unwrap_or_else(|_| text.to_string()),
        _ => text.to_string(),
    })
}

/// Wraps at 76 characters like MIME, so any length still scrolls.
fn base64_lines(body: &[u8]) -> String {
    // 57 bytes make exactly 76 characters.
    let lines: Vec<_> = body
        .chunks(57)
        .map(|chunk| STANDARD.encode(chunk))
        .collect();
    lines.join("\n")
}

/// Table sorting and filtering: column, descending, required text.
pub(crate) type Order = (Option<(usize, bool)>, String);

impl Ctx {
    /// Reading a body may take long, so run on a separate thread.
    pub(crate) async fn look<T, F>(&self, of: ViewOf, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&View) -> Result<T, ApiError> + Send + 'static,
    {
        let ctx = self.clone();
        tokio::task::spawn_blocking(move || work(&*ctx.view(of)?)).await?
    }

    pub(super) fn view(&self, of: ViewOf) -> Result<Arc<View>, ApiError> {
        let response = self.response(&of.id)?;
        let build = || View::new(&of, &response.mime, &response.body);
        self.app
            .responses()
            .views
            .get(of.clone(), View::weight, build)
    }
}

impl View {
    fn new(of: &ViewOf, mime: &str, body: &[u8]) -> Result<Self, ApiError> {
        let detected = if of.json_first && is_json(body) {
            ContentKind::Json
        } else {
            ContentKind::guess(mime, body)
        };
        let kind = of.kind.unwrap_or(detected);
        let (charset, charset_source) = charset_of(of, body)?;
        let mut view = Self {
            kind,
            detected,
            charset,
            charset_source,
            pretty: false,
            problem: None,
            broken: false,
            text: "".into(),
            parts: vec![],
            results: None,
            source: "".into(),
            origins: None,
            single: OnceLock::new(),
            table: OnceLock::new(),
            events: OnceLock::new(),
            order: Mutex::default(),
        };
        if of.base64 == Some(true) {
            view.kind = ContentKind::Text;
            view.text = base64_lines(body).into();
            view.source = view.text.clone();
            view.parts = parts(&view.text);
            return Ok(view);
        }
        if !kind.is_text() {
            return Ok(view);
        }
        if kind == ContentKind::MsgPack {
            match msgpack::to_json(body) {
                Ok(text) => view.source = text.into(),
                Err(message) => {
                    view.problem = Some(Problem {
                        message,
                        line: 1,
                        column: 1,
                    });
                    return Ok(view);
                }
            }
        } else {
            let decoded = charset::decode(body, charset).ok_or_else(|| unknown(charset))?;
            view.broken = decoded.broken;
            view.source = decoded.text.into();
        }
        view.text = match &of.filter {
            None => view.source.clone(),
            Some(filter) => {
                let found = run(&view.source, kind, filter)?;
                view.results = Some(found.count);
                view.origins = found.origins;
                found.text.into()
            }
        };
        if let Some(indent) = &of.indent {
            match pretty(&view.text, view.layout(), indent) {
                Some(Ok(text)) => {
                    view.text = text.into();
                    view.pretty = true;
                }
                Some(Err(problem)) => view.problem = Some(problem),
                None => {}
            }
        }
        view.parts = parts(&view.text);
        Ok(view)
    }

    fn weight(&self) -> usize {
        self.text.len() + self.source.len()
    }

    /// Decoded MsgPack text is JSON.
    fn layout(&self) -> ContentKind {
        match self.kind {
            ContentKind::MsgPack => ContentKind::Json,
            kind => kind,
        }
    }

    pub fn is_json(&self) -> bool {
        self.layout() == ContentKind::Json
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// jq results are computed by the program, and several concatenated values share no root.
    pub fn has_paths(&self) -> bool {
        let is_one = || !json::has_many(&self.source);
        let is_made = self.results.is_some() && self.origins.is_none();
        self.is_json() && !is_made && *self.single.get_or_init(is_one)
    }

    pub fn part(&self, index: usize) -> Option<&str> {
        let end = *self.parts.get(index)?;
        let start = index.checked_sub(1).map_or(0, |last| self.parts[last]);
        Some(&self.text[start..end])
    }

    pub fn table(&self) -> Option<&Table> {
        let read = || match self.kind {
            ContentKind::Csv => Table::from_csv(self.text.clone()),
            _ if self.is_json() => Table::from_json(self.text.clone()),
            _ => None,
        };
        self.table.get_or_init(read).as_ref()
    }

    pub fn events(&self) -> &[Event] {
        self.events.get_or_init(|| sse::parse(&self.text))
    }

    /// The JSON value at byte `at` of `text`, with its path in the unfiltered version if any.
    pub fn value_at(&self, at: usize) -> Option<(Option<Vec<json::Segment>>, &str)> {
        if !self.is_json() {
            return None;
        }
        let found = json::locate(&self.text, at)?;
        let raw = &self.text[found.from..found.to];
        if !self.has_paths() {
            return Some((None, raw));
        }
        if self.results.is_none() {
            return Some((Some(found.path), raw));
        }
        let origin = |at: usize| json::locate(&self.source, at).map(|place| place.path);
        let path = match (&self.origins, found.path.split_first()) {
            (Some(Origins::One(at)), _) => origin(*at).map(|start| [start, found.path].concat()),
            (Some(Origins::List(all)), Some((json::Segment::Index(index), rest))) => all
                .get(*index)
                .and_then(|at| origin(*at))
                .map(|start| [start, rest.to_vec()].concat()),
            _ => None,
        };
        Some((path, raw))
    }
}

fn unknown(charset: &str) -> ApiError {
    ApiError::invalid(format!("the app does not know the charset {charset}"))
}

fn charset_of(of: &ViewOf, body: &[u8]) -> Result<(&'static str, CharsetSource), ApiError> {
    if let Some(chosen) = &of.charset {
        let name = charset::name(chosen).ok_or_else(|| unknown(chosen))?;
        return Ok((name, CharsetSource::Chosen));
    }
    let (name, source) = charset::detect(&of.content_type, body);
    let source = match source {
        Source::Header => CharsetSource::Header,
        Source::Mark => CharsetSource::Mark,
        Source::Content => CharsetSource::Content,
        Source::Default => CharsetSource::Default,
    };
    Ok((name, source))
}

fn run(text: &str, kind: ContentKind, filter: &Filter) -> Result<Filtered, ApiError> {
    if !matches!(kind, ContentKind::Json | ContentKind::MsgPack) {
        return Err(ApiError::invalid("JSONPath and jq can only filter JSON"));
    }
    let run = match filter.language {
        FilterLanguage::JsonPath => jsonpath::filter,
        FilterLanguage::Jq => jq::filter,
    };
    run(text, &filter.text, PATIENCE).map_err(|BadExpression { message, at }| ApiError {
        detail: Some(json!({ "at": at })),
        ..ApiError::refused(message)
    })
}

/// Never cut inside a character, nor split `\r\n`, since each half would become a line break.
fn parts(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut ends = vec![];
    let mut at = 0;
    while at < bytes.len() {
        at = (at + PART).min(bytes.len());
        while !text.is_char_boundary(at)
            || (bytes[at - 1] == b'\r' && bytes.get(at) == Some(&b'\n'))
        {
            at += 1;
        }
        ends.push(at);
    }
    ends
}

#[cfg(test)]
mod tests {
    use super::{PART, parts};

    #[test]
    fn parts_never_split_a_letter_or_a_line_break() {
        assert!(parts("").is_empty());
        assert_eq!(parts("ngắn"), ["ngắn".len()]);
        let letter = "a".repeat(PART - 1) + "ế" + "b";
        assert_eq!(parts(&letter), [PART + 2, letter.len()]);
        let line = "a".repeat(PART - 1) + "\r\nb";
        assert_eq!(parts(&line), [PART + 1, line.len()]);
    }
}
