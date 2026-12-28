//! Compares the path of an example with the called path, and scores each way of differing.

use percent_encoding::percent_decode_str;
use similar::TextDiff;

use super::body::same_text;

/// A segment mistyped by at most this much still counts as equal in loose mode.
const CLOSE_ENOUGH: f32 = 0.8;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Segment {
    Exact(String),
    /// `:name`, with the value written in the example.
    Param {
        name: String,
        value: Option<String>,
    },
    /// Holds a `{{variable}}` of unknown value. Named when the whole segment is one variable.
    Open {
        text: String,
        name: Option<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Path {
    pub segments: Vec<Segment>,
    pub trailing: bool,
}

/// The called path, percent-decoded.
#[derive(Clone, Debug, Default)]
pub(crate) struct Called {
    pub segments: Vec<String>,
    pub trailing: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Fit {
    pub score: i32,
    /// The values of the `:name` and `{{name}}` segments taken from the called path.
    pub captured: Vec<(String, String)>,
}

fn decode(text: &str) -> String {
    percent_decode_str(text).decode_utf8_lossy().into_owned()
}

/// A trailing empty segment is a surplus `/`; on its own it is the root.
fn split<'a>(segments: impl IntoIterator<Item = &'a str>) -> (Vec<&'a str>, bool) {
    let mut list: Vec<&str> = segments.into_iter().collect();
    let trailing = list.last() == Some(&"");
    if trailing {
        list.pop();
    }
    let trailing = trailing && !list.is_empty();
    (list, trailing)
}

impl Called {
    pub fn new(path: &str) -> Self {
        let (list, trailing) = split(path.strip_prefix('/').unwrap_or(path).split('/'));
        Self {
            segments: list.into_iter().map(decode).collect(),
            trailing,
        }
    }
}

impl Path {
    pub fn new(segments: &[String], param: impl Fn(&str) -> Option<String>) -> Self {
        let (list, trailing) = split(segments.iter().map(String::as_str));
        let segments = list
            .into_iter()
            .map(|text| {
                if let Some(name) = text.strip_prefix(':').filter(|name| !name.is_empty()) {
                    Segment::Param {
                        name: name.to_owned(),
                        value: param(name),
                    }
                } else if text.contains("{{") {
                    let name = text
                        .strip_prefix("{{")
                        .and_then(|rest| rest.strip_suffix("}}"));
                    let name = name.filter(|name| !name.contains(['{', '}']));
                    Segment::Open {
                        text: decode(text),
                        name: name.map(str::to_owned),
                    }
                } else {
                    Segment::Exact(decode(text))
                }
            })
            .collect();
        Self { segments, trailing }
    }

    /// Text by which people recognise the path.
    pub fn shown(&self) -> String {
        let mut out = String::new();
        for segment in &self.segments {
            out.push('/');
            match segment {
                Segment::Exact(text) => out.push_str(text),
                Segment::Param { name, .. } => {
                    out.push(':');
                    out.push_str(name);
                }
                Segment::Open { text, .. } => out.push_str(text),
            }
        }
        if self.trailing || out.is_empty() {
            out.push('/');
        }
        out
    }

    /// `Err` says where the paths differ.
    pub fn fit(&self, called: &Called, loose: bool) -> Result<Fit, String> {
        if self.segments.len() != called.segments.len() {
            return Err(format!(
                "the segment counts differ: {} in the path, {} in the call",
                self.segments.len(),
                called.segments.len()
            ));
        }
        let mut fit = Fit::default();
        let mut penalty = 0;
        let mut other_case = false;
        let mut dropped_ids = 0;
        let mut mistyped = 0;
        for (mine, theirs) in self.segments.iter().zip(&called.segments) {
            match mine {
                Segment::Exact(mine) if mine == theirs => {}
                Segment::Exact(mine) if mine.to_lowercase() == theirs.to_lowercase() => {
                    other_case = true;
                }
                // Two different identifiers in the same place are two records of one kind.
                Segment::Exact(mine) if is_id(mine) && is_id(theirs) => dropped_ids += 1,
                Segment::Exact(mine) if loose && mistyped == 0 && is_close(mine, theirs) => {
                    mistyped += 1;
                }
                Segment::Exact(mine) => {
                    return Err(format!("the segment \"{theirs}\" is not \"{mine}\""));
                }
                Segment::Param { name, value } => {
                    if value.as_deref() != Some(theirs.as_str()) {
                        penalty += 20;
                    }
                    fit.captured.push((name.clone(), theirs.clone()));
                }
                Segment::Open { text, .. } if !same_text(text, theirs) => {
                    return Err(format!("the segment \"{theirs}\" is not \"{text}\""));
                }
                Segment::Open { name, .. } => {
                    penalty += 20;
                    if let Some(name) = name {
                        fit.captured.push((name.clone(), theirs.clone()));
                    }
                }
            }
        }
        if other_case {
            penalty += 10;
        }
        penalty += mistyped * 30;
        penalty += dropped_ids * 21;
        if self.trailing != called.trailing {
            // With the identifier segment left out there is still a `/` mismatch, so take off 25 in total instead of adding 5.
            penalty += if dropped_ids > 0 { 4 } else { 5 };
        }
        fit.score = 100 - penalty;
        Ok(fit)
    }
}

/// All digits, a UUID, or 8 or more characters with both letters and digits.
fn is_id(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let is_number = !text.is_empty() && digits == text.len();
    let is_uuid = text.len() == 36
        && text.char_indices().all(|(at, c)| match at {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        });
    let is_mixed = text.len() >= 8
        && digits > 0
        && text.chars().any(|c| c.is_ascii_alphabetic())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    is_number || is_uuid || is_mixed
}

fn is_close(mine: &str, theirs: &str) -> bool {
    TextDiff::from_chars(mine, theirs).ratio() >= CLOSE_ENOUGH
}
