//! Đọc body của lời gọi tới, và so nó với body của ví dụ.

use percent_encoding::percent_decode_str;
use s1post_store::{BodyDoc, BodyKind, PartKind};
use serde_json::Value;

use crate::{answer::Incoming, json_text::each_variable, plan::Variables};

/// Giống nhau tới đâu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Likeness {
    Equal,
    /// GraphQL cùng câu truy vấn nhưng khác biến.
    SameQuery,
    Different,
}

/// Một tên hay giá trị trong query hoặc form, dấu `+` là khoảng trắng.
pub(crate) fn decoded(part: &str) -> String {
    let part = part.replace('+', " ");
    percent_decode_str(&part).decode_utf8_lossy().into_owned()
}

/// Các cặp của `a=1&b=2`.
pub(crate) fn pairs(text: &str) -> Vec<(String, String)> {
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decoded(name), decoded(value))
        })
        .collect()
}

/// Các trường của body form hoặc multipart. Với phần là file thì giá trị là tên file.
pub(crate) fn fields(call: &Incoming) -> Option<Vec<(String, String)>> {
    let kind = call.header("content-type")?;
    let lower = kind.to_ascii_lowercase();
    if lower.starts_with("application/x-www-form-urlencoded") {
        return Some(pairs(&String::from_utf8_lossy(&call.body)));
    }
    if !lower.starts_with("multipart/") {
        return None;
    }
    let boundary = kind.split(';').find_map(|part| {
        let (name, value) = part.trim().split_once('=')?;
        name.eq_ignore_ascii_case("boundary")
            .then(|| value.trim_matches('"').to_owned())
    })?;
    let text = String::from_utf8_lossy(&call.body);
    let marker = format!("--{boundary}");
    let parts = text.split(marker.as_str());
    Some(parts.filter_map(part).collect())
}

fn part(text: &str) -> Option<(String, String)> {
    let (head, content) = text.split_once("\r\n\r\n")?;
    let disposition = head.lines().find(|line| {
        line.to_ascii_lowercase()
            .starts_with("content-disposition:")
    })?;
    let attribute = |wanted: &str| {
        disposition.split(';').find_map(|piece| {
            let (name, value) = piece.trim().split_once('=')?;
            (name == wanted).then(|| value.trim_matches('"').to_owned())
        })
    };
    let name = attribute("name")?;
    let content = content.strip_suffix("\r\n").unwrap_or(content);
    Some((
        name,
        attribute("filename").unwrap_or_else(|| content.to_owned()),
    ))
}

pub(crate) fn compare(example: &BodyDoc, call: &Incoming, variables: &Variables) -> Likeness {
    let text = String::from_utf8_lossy(&call.body);
    let same = |is_same: bool| {
        if is_same {
            Likeness::Equal
        } else {
            Likeness::Different
        }
    };
    match example.kind {
        BodyKind::None => same(call.body.is_empty()),
        BodyKind::Json | BodyKind::JavaScript | BodyKind::Xml | BodyKind::Html | BodyKind::Text => {
            let mine = variables.fill(&example.text);
            same(match (parse_open(&mine), parse(&text)) {
                (Some(mine), Some(theirs)) => json_matches(&mine, &theirs),
                _ => same_text(mine.trim(), text.trim()),
            })
        }
        BodyKind::Form => {
            let mine = example.form.iter().filter(|row| row.enabled);
            let mine = mine.map(|row| (&row.name, row.value.as_deref().unwrap_or_default()));
            same(fields(call).is_some_and(|theirs| same_pairs(mine, theirs, variables)))
        }
        BodyKind::Multipart => {
            let mine = example.parts.iter().filter(|part| part.enabled);
            let mine = mine.map(|part| {
                let value = match part.kind {
                    PartKind::Text => part.value.as_str(),
                    // Tên file trên máy này không nói gì về file được gửi tới.
                    PartKind::File => "{{file}}",
                };
                (&part.name, value)
            });
            same(fields(call).is_some_and(|theirs| same_pairs(mine, theirs, variables)))
        }
        BodyKind::File => Likeness::Different,
        BodyKind::GraphQl => graphql(example, &text, variables),
    }
}

fn graphql(example: &BodyDoc, text: &str, variables: &Variables) -> Likeness {
    let Some(sent) = parse(text) else {
        return Likeness::Different;
    };
    let query = sent["query"].as_str().unwrap_or_default();
    let operation = sent["operationName"].as_str().unwrap_or_default();
    if tokens(&variables.fill(&example.query)) != tokens(query) {
        return Likeness::Different;
    }
    let empty = || Value::Object(serde_json::Map::new());
    let mine = variables.fill(&example.variables);
    let mine = parse_open(&mine)
        .filter(|value| !value.is_null())
        .unwrap_or_else(empty);
    let theirs = Some(sent["variables"].clone())
        .filter(|value| !value.is_null())
        .unwrap_or_else(empty);
    if json_matches(&mine, &theirs) && variables.fill(&example.operation_name) == operation {
        Likeness::Equal
    } else {
        Likeness::SameQuery
    }
}

/// Các từ và dấu của một câu GraphQL, nên khoảng trắng, xuống dòng và dấu phẩy không tính.
fn tokens(query: &str) -> Vec<String> {
    let mut list = vec![];
    let mut word = String::new();
    let mut letters = query.chars();
    while let Some(letter) = letters.next() {
        if letter.is_alphanumeric() || letter == '_' || letter == '-' || letter == '.' {
            word.push(letter);
            continue;
        }
        if !word.is_empty() {
            list.push(std::mem::take(&mut word));
        }
        if letter == '"' {
            let mut string = String::from('"');
            let mut escaped = false;
            for next in letters.by_ref() {
                string.push(next);
                if next == '"' && !escaped {
                    break;
                }
                escaped = next == '\\' && !escaped;
            }
            list.push(string);
        } else if !letter.is_whitespace() && letter != ',' {
            list.push(letter.to_string());
        }
    }
    if !word.is_empty() {
        list.push(word);
    }
    list
}

fn parse(text: &str) -> Option<Value> {
    serde_json::from_str(text.trim()).ok()
}

/// Như [`parse`], với `{{biến}}` chưa biết giá trị đứng ở chỗ của một số hay một object.
pub(crate) fn parse_open(text: &str) -> Option<Value> {
    parse(text).or_else(|| {
        parse(&each_variable(text, |variable, is_quoted| {
            if is_quoted {
                variable.to_owned()
            } else {
                Value::from(variable).to_string()
            }
        }))
    })
}

/// Cả chữ là một `{{biến}}` chưa biết giá trị.
fn is_open(text: &str) -> bool {
    let name = text
        .strip_prefix("{{")
        .and_then(|rest| rest.strip_suffix("}}"));
    name.is_some_and(|name| !name.is_empty() && !name.contains("{{"))
}

/// Hai chữ giống nhau, với mỗi `{{biến}}` chưa biết giá trị thay cho một đoạn chữ không rỗng.
pub(crate) fn same_text(mine: &str, theirs: &str) -> bool {
    let mut left = mine;
    let mut rest = theirs;
    let mut is_after_variable = false;
    loop {
        let variable = left.find("{{").and_then(|start| {
            let end = left[start..].find("}}")? + start + 2;
            Some((start, end))
        });
        let piece = variable.map_or(left, |(start, _)| &left[..start]);
        rest = if !is_after_variable {
            match rest.strip_prefix(piece) {
                Some(after) => after,
                None => return false,
            }
        } else {
            // Bỏ qua ít nhất một chữ cho biến đứng trước.
            let Some(first) = rest.chars().next() else {
                return false;
            };
            let after = &rest[first.len_utf8()..];
            if variable.is_none() {
                return after.ends_with(piece);
            }
            match after.find(piece) {
                Some(at) => &after[at + piece.len()..],
                None => return false,
            }
        };
        match variable {
            Some((_, end)) => left = &left[end..],
            None => return rest.is_empty(),
        }
        is_after_variable = true;
    }
}

fn json_matches(mine: &Value, theirs: &Value) -> bool {
    match (mine, theirs) {
        (Value::String(text), _) if is_open(text) => !theirs.is_null(),
        (Value::String(mine), Value::String(theirs)) => same_text(mine, theirs),
        (Value::Object(mine), Value::Object(theirs)) => {
            mine.len() == theirs.len()
                && mine.iter().all(|(key, value)| {
                    theirs
                        .get(key)
                        .is_some_and(|other| json_matches(value, other))
                })
        }
        (Value::Array(mine), Value::Array(theirs)) => {
            mine.len() == theirs.len() && mine.iter().zip(theirs).all(|(a, b)| json_matches(a, b))
        }
        // `1` và `1.0` là một số, còn hai số nguyên lớn thì phải giữ đủ chữ số.
        (Value::Number(a), Value::Number(b)) if a.is_f64() || b.is_f64() => {
            a.as_f64() == b.as_f64()
        }
        _ => mine == theirs,
    }
}

fn same_pairs<'a>(
    mine: impl Iterator<Item = (&'a String, &'a str)>,
    mut theirs: Vec<(String, String)>,
    variables: &Variables,
) -> bool {
    for (name, value) in mine {
        let (name, value) = (variables.fill(name), variables.fill(value));
        let found = theirs
            .iter()
            .position(|(other, sent)| *other == name && same_text(&value, sent));
        match found {
            Some(at) => theirs.swap_remove(at),
            None => return false,
        };
    }
    theirs.is_empty()
}
