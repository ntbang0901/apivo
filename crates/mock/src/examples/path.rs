//! Đường dẫn của ví dụ so với đường dẫn gọi tới, và điểm của từng cách lệch.

use percent_encoding::percent_decode_str;
use similar::TextDiff;

use super::body::same_text;

/// Đoạn gõ sai tối đa chừng này thì chế độ chấp nhận lệch nhỏ vẫn coi là trùng.
const CLOSE_ENOUGH: f32 = 0.8;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Segment {
    Exact(String),
    /// `:ten`, kèm giá trị ghi trong ví dụ.
    Param {
        name: String,
        value: Option<String>,
    },
    /// Còn `{{biến}}` chưa biết giá trị. Có tên khi cả đoạn là một biến.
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

/// Đường dẫn gọi tới, đã giải mã phần trăm.
#[derive(Clone, Debug, Default)]
pub(crate) struct Called {
    pub segments: Vec<String>,
    pub trailing: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Fit {
    pub score: i32,
    /// Giá trị của các đoạn `:ten` và `{{ten}}` lấy từ đường dẫn gọi tới.
    pub captured: Vec<(String, String)>,
}

fn decode(text: &str) -> String {
    percent_decode_str(text).decode_utf8_lossy().into_owned()
}

/// Đoạn rỗng cuối là dấu `/` thừa; một mình nó là gốc.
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

    /// Chữ để người đọc nhận ra đường dẫn.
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

    /// `Err` nói đường dẫn khác ở đâu.
    pub fn fit(&self, called: &Called, loose: bool) -> Result<Fit, String> {
        if self.segments.len() != called.segments.len() {
            return Err(format!(
                "đường dẫn có {} đoạn, lời gọi có {} đoạn",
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
                // Hai mã định danh khác nhau ở cùng chỗ là hai bản ghi của cùng một loại.
                Segment::Exact(mine) if is_id(mine) && is_id(theirs) => dropped_ids += 1,
                Segment::Exact(mine) if loose && mistyped == 0 && is_close(mine, theirs) => {
                    mistyped += 1;
                }
                Segment::Exact(mine) => {
                    return Err(format!("đoạn \"{theirs}\" không phải \"{mine}\""));
                }
                Segment::Param { name, value } => {
                    if value.as_deref() != Some(theirs.as_str()) {
                        penalty += 20;
                    }
                    fit.captured.push((name.clone(), theirs.clone()));
                }
                Segment::Open { text, .. } if !same_text(text, theirs) => {
                    return Err(format!("đoạn \"{theirs}\" không phải \"{text}\""));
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
            // Bỏ đoạn mã định danh rồi còn lệch dấu `/` thì tổng trừ 25 chứ không cộng đủ 5.
            penalty += if dropped_ids > 0 { 4 } else { 5 };
        }
        fit.score = 100 - penalty;
        Ok(fit)
    }
}

/// Toàn chữ số, UUID, hoặc từ 8 ký tự trở lên có cả chữ lẫn số.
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
