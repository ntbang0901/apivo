//! Từng chỗ hai bản khác nhau, viết ra như người dùng thấy ở khung soạn.

use s1post_store::{Spot, Step, choose, content_yaml, describe_check};
use s1post_wire::{Content, Question};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

/// Danh sách mà mỗi dòng là một cặp tên và giá trị.
const PAIRS: [&str; 8] = [
    "headers",
    "params",
    "pathParams",
    "variables",
    "metadata",
    "form",
    "parts",
    "checks",
];

#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct SpotView {
    /// Đưa lại cho `sync.answer` và `sync.mixed`.
    key: String,
    /// Phần của tài liệu, như `headers` hay `body`.
    part: String,
    /// Mục con của phần đó, như `beforeRequest` của `scripts`.
    inner: Option<String>,
    /// Dòng của danh sách, theo tên người dùng đặt.
    row: Option<String>,
    /// `null` là bản đó không có chỗ này.
    current: Option<SpotSide>,
    other: Option<SpotSide>,
}

#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct SpotSide {
    text: String,
    syntax: SpotSyntax,
    /// Dòng đang bị tắt.
    off: bool,
    /// Những ô khác của dòng đó, khi hai bản khác nhau ở đó.
    more: Vec<SpotDetail>,
}

#[derive(Debug, PartialEq, Serialize, TS)]
pub(super) struct SpotDetail {
    key: String,
    text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub(super) enum SpotSyntax {
    Text,
    Json,
    Xml,
    Html,
    Javascript,
    Graphql,
    Yaml,
}

fn changes_kind(question: &Question) -> bool {
    question.fields.iter().any(|field| field == "kind")
}

/// Bản đang dùng, với những chỗ trong `taken` lấy của bản kia. `None` khi có chỗ không còn khác nữa.
pub(super) fn mixed(
    current: &Content,
    other: &Content,
    question: &Question,
    taken: &[String],
) -> Option<Content> {
    if changes_kind(question) {
        return match taken {
            [] => Some(current.clone()),
            [key] if key == "/kind" => Some(other.clone()),
            _ => None,
        };
    }
    let mut found = 0;
    let content = choose(current, other, &question.fields, |spot| {
        let is_taken = taken.contains(&spot.key());
        found += usize::from(is_taken);
        is_taken
    });
    (found == taken.len()).then_some(content)
}

/// Tìm chỗ khác nhau trên nội dung thật `(bản đang dùng, bản kia)`, mà chữ hiện ra thì lấy từ
/// `shown`: hai giá trị bí mật khác nhau có thể trông như nhau sau khi che.
pub(super) fn spots(
    (current, other): (&Content, &Content),
    shown: (&Content, &Content),
    question: &Question,
) -> Vec<SpotView> {
    let mut found = vec![];
    if changes_kind(question) {
        found.push(Spot(vec![Step::Key("kind".into())]));
    } else {
        choose(current, other, &question.fields, |spot| {
            found.push(spot.clone());
            false
        });
    }
    found.iter().map(|spot| view(spot, shown)).collect()
}

fn view(spot: &Spot, (current, other): (&Content, &Content)) -> SpotView {
    let (mine, theirs) = (spot.find(current), spot.find(other));
    let keys: Vec<&String> = (spot.0.iter())
        .filter_map(|step| match step {
            Step::Key(key) => Some(key),
            Step::Row(_) => None,
        })
        .collect();
    let row = spot.0.iter().rev().find_map(|step| match step {
        Step::Row(name) => Some(row_name(name, theirs.or(mine))),
        Step::Key(_) => None,
    });
    let side = |value: Option<&Value>, twin: Option<&Value>, whole: &Content| {
        value.map(|value| said(value, twin, &keys, row.is_some(), whole))
    };
    SpotView {
        key: spot.key(),
        part: keys.first().map(|key| (*key).clone()).unwrap_or_default(),
        inner: keys.get(1).map(|key| (*key).clone()),
        current: side(mine, theirs, current),
        other: side(theirs, mine, other),
        row,
    }
}

fn row_name(name: &str, value: Option<&Value>) -> String {
    let Some(Value::Object(row)) = value else {
        return name.to_owned();
    };
    if row.contains_key("check")
        && let Ok(check) = serde_json::from_value(Value::Object(row.clone()))
    {
        return describe_check(&check, &[]).title;
    }
    let own = row.get("name").and_then(Value::as_str);
    own.unwrap_or(name).to_owned()
}

fn said(
    value: &Value,
    twin: Option<&Value>,
    keys: &[&String],
    is_row: bool,
    whole: &Content,
) -> SpotSide {
    let last = keys.last().map_or("", |key| key.as_str());
    let mut side = SpotSide {
        text: String::new(),
        syntax: syntax(keys, whole),
        off: false,
        more: vec![],
    };
    let Value::Object(map) = value else {
        side.text = plain(value);
        return side;
    };
    let twin = twin.and_then(Value::as_object);
    if is_row && PAIRS.contains(&last) {
        side.text = map.get("value").map(plain).unwrap_or_default();
        side.off = map.get("enabled") == Some(&Value::Bool(false));
        let rest = map
            .iter()
            .filter(|(key, _)| !["name", "value", "enabled", "id"].contains(&key.as_str()));
        side.more = rest
            .filter(|(key, value)| twin.is_none_or(|twin| twin.get(*key) != Some(*value)))
            .map(|(key, value)| SpotDetail {
                key: key.clone(),
                text: plain(value),
            })
            .collect();
        return side;
    }
    let mut rest = map.clone();
    rest.shift_remove("id");
    // Kiểu của body và của xác thực là thứ người dùng thấy trước, nên đứng riêng chứ không lẫn trong chữ.
    if let Some(kind) = rest.shift_remove("type") {
        side.more.push(SpotDetail {
            key: "type".into(),
            text: plain(&kind),
        });
    }
    if last == "body" && rest.keys().all(|key| key == "text") {
        side.text = rest.get("text").map(plain).unwrap_or_default();
        side.syntax = body_syntax(whole);
    } else {
        side.text = if rest.is_empty() {
            String::new()
        } else {
            let yaml = content_yaml(&rest).unwrap_or_default();
            yaml.trim_end().to_owned()
        };
        side.syntax = SpotSyntax::Yaml;
    }
    side
}

/// Giá trị đơn thì để nguyên chữ, không có nháy bao ngoài.
fn plain(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(list) if list.iter().all(Value::is_string) => {
            let words: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
            words.join("\n")
        }
        Value::Array(_) | Value::Object(_) => {
            serde_json::to_string_pretty(value).unwrap_or_default()
        }
        value => value.to_string(),
    }
}

fn syntax(keys: &[&String], whole: &Content) -> SpotSyntax {
    let path: Vec<&str> = keys.iter().map(|key| key.as_str()).collect();
    match path.as_slice() {
        ["scripts", ..] => SpotSyntax::Javascript,
        ["body", "text"] => body_syntax(whole),
        ["body", "query"] => SpotSyntax::Graphql,
        ["body", "variables"] => SpotSyntax::Json,
        _ => SpotSyntax::Text,
    }
}

fn body_syntax(whole: &Content) -> SpotSyntax {
    let kind = whole.get("body").and_then(|body| body.get("type"));
    match kind.and_then(Value::as_str) {
        Some("json") => SpotSyntax::Json,
        Some("xml") => SpotSyntax::Xml,
        Some("html") => SpotSyntax::Html,
        Some("javascript") => SpotSyntax::Javascript,
        _ => SpotSyntax::Text,
    }
}
