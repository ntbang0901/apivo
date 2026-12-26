//! Một dòng của bảng thành một `pm.test`: tên bằng chữ và lời gọi tới `runtime.js`.

use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::{Value, json};

use super::{one_line, path};
use crate::{CheckDoc, ExampleDoc, compact};

/// Tên test mà một dòng sẽ sinh ra, và lý do nó chưa chạy được.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckNote {
    pub title: String,
    pub problem: Option<String>,
    /// Nhận ra dòng này trong kết quả mà không cần tên test: tên đi qua bộ che bí mật, và hai dòng có
    /// thể trùng tên. Đổi bất cứ ô nào của dòng thì khóa đổi theo.
    pub key: String,
}

/// Vì sao một dòng chưa chạy được.
enum Problem {
    /// Đang soạn dở, chưa có gì để kiểm tra.
    Unfinished(&'static str),
    /// Không bao giờ đạt được, nên test phải hỏng chứ không được lặng lẽ bỏ qua.
    Broken(String),
    /// Bản app mới hơn ghi.
    Unknown,
}

const UNKNOWN: &str = "bản s1post này chưa biết kiểu kiểm tra đó";

/// Tên dài hơn mức này thì giá trị mong đợi bị cắt.
const SHOWN: usize = 60;

pub fn describe(row: &CheckDoc, examples: &[ExampleDoc]) -> CheckNote {
    CheckNote {
        title: title(row),
        problem: call(row, examples).err().map(|problem| match problem {
            Problem::Unfinished(why) => why.to_owned(),
            Problem::Broken(why) => why,
            Problem::Unknown => UNKNOWN.to_owned(),
        }),
        key: key(row),
    }
}

fn key(row: &CheckDoc) -> String {
    let mut hasher = DefaultHasher::new();
    let text = compact::to_value(row).map(|row| row.to_string());
    text.unwrap_or_default().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Tên mà test của dòng này báo khi chạy, và khóa của dòng.
pub(super) fn reported(row: &CheckDoc, examples: &[ExampleDoc]) -> (String, String) {
    let title = title(row);
    let name = match call(row, examples) {
        Err(Problem::Unfinished(why)) => skipped_name(&title, why),
        Err(Problem::Unknown) => skipped_name(&title, UNKNOWN),
        _ => title,
    };
    (name, key(row))
}

/// Dòng chưa chạy được thì test bị bỏ qua, và tên nói vì sao.
fn skipped_name(title: &str, why: &str) -> String {
    format!("{title} ({why})")
}

pub(super) fn test(row: &CheckDoc, examples: &[ExampleDoc]) -> String {
    let title = title(row);
    let skipped = |why| format!("pm.test.skip({});", quoted(&skipped_name(&title, why)));
    match call(row, examples) {
        Ok(call) => format!("pm.test({}, () => {call});", quoted(&title)),
        Err(Problem::Unfinished(why)) => skipped(why),
        Err(Problem::Unknown) => skipped(UNKNOWN),
        Err(Problem::Broken(why)) => {
            format!("pm.test({}, () => fail({}));", quoted(&title), quoted(&why))
        }
    }
}

/// Phép so nào dùng được cho chỗ nào.
fn allowed(check: &str) -> Option<&'static [&'static str]> {
    const NUMBER: &[&str] = &["equals", "notEquals", "greater", "less", "between"];
    const TEXT: &[&str] = &[
        "equals",
        "notEquals",
        "contains",
        "notContains",
        "matches",
        "startsWith",
        "endsWith",
        "exists",
        "notExists",
        "empty",
        "notEmpty",
        "length",
        "greater",
        "less",
        "between",
    ];
    const FOUND: &[&str] = &[
        "equals",
        "notEquals",
        "contains",
        "notContains",
        "matches",
        "startsWith",
        "endsWith",
        "exists",
        "notExists",
        "empty",
        "notEmpty",
        "length",
        "greater",
        "less",
        "between",
        "every",
        "some",
    ];
    const VALUE: &[&str] = &[
        "equals",
        "notEquals",
        "contains",
        "notContains",
        "matches",
        "startsWith",
        "endsWith",
        "exists",
        "notExists",
        "empty",
        "notEmpty",
        "length",
        "greater",
        "less",
        "between",
        "every",
        "some",
        "type",
    ];
    const WHOLE: &[&str] = &["matches"];
    Some(match check {
        "status" | "time" | "size" => NUMBER,
        "header" | "cookie" | "body" => TEXT,
        "xpath" | "css" => FOUND,
        "json" => VALUE,
        "schema" | "example" => WHOLE,
        _ => return None,
    })
}

fn call(row: &CheckDoc, examples: &[ExampleDoc]) -> Result<String, Problem> {
    let ops = allowed(&row.check).ok_or(Problem::Unknown)?;
    let op = match (row.op.as_str(), ops) {
        // Chỉ có một phép so thì file viết tay không cần nói.
        ("", [only]) => only,
        (op, _) => op,
    };
    if !ops.contains(&op) {
        return Err(if op.is_empty() {
            Problem::Unfinished("chưa chọn phép so")
        } else {
            Problem::Unknown
        });
    }
    if row.check == "example" {
        return example(row, examples);
    }
    let found = found(row)?;
    let value = row.expected();
    let needs_value = !matches!(
        op,
        "equals" | "notEquals" | "exists" | "notExists" | "empty" | "notEmpty"
    ) || matches!(row.check.as_str(), "status" | "time" | "size");
    if needs_value && value.trim().is_empty() {
        return Err(Problem::Unfinished("chưa điền giá trị mong đợi"));
    }
    if row.check == "schema" {
        if !value.contains("{{") && !matches!(serde_json::from_str(&value), Ok(Value::Object(_))) {
            return Err(Problem::Broken("schema không phải một object JSON".into()));
        }
        return Ok(format!("schema({found}, {})", typed(&value)));
    }
    let name = match op {
        "type" => "isType",
        "empty" => "isEmpty",
        "length" => "hasLength",
        op => op,
    };
    let counts = matches!(row.check.as_str(), "status" | "time" | "size")
        || matches!(op, "greater" | "less" | "between" | "length");
    let expected = |text: &str| match counts {
        true => counted(text),
        false => Ok(typed(text)),
    };
    Ok(match op {
        "exists" | "notExists" | "empty" | "notEmpty" => format!("{name}({found})"),
        "between" => {
            let (from, to) = value
                .split_once("..")
                .filter(|(from, to)| !from.trim().is_empty() && !to.trim().is_empty())
                .ok_or(Problem::Unfinished("khoảng cần đủ hai đầu"))?;
            let ends = (expected(from)?, expected(to)?);
            if let (Some(low), Some(high)) = (number(from), number(to))
                && low > high
            {
                let why = format!("đầu khoảng {from} lớn hơn cuối khoảng {to}");
                return Err(Problem::Broken(why));
            }
            format!("{name}({found}, {}, {})", ends.0, ends.1)
        }
        _ => format!("{name}({found}, {})", expected(&value)?),
    })
}

/// Giá trị mong đợi của một phép so số. Chữ như `2xx` hay `500ms` thì phép so không bao giờ đúng, còn
/// "khác" lại luôn đúng.
fn counted(text: &str) -> Result<String, Problem> {
    if text.contains("{{") {
        return Ok(format!("numeric({})", typed(text)));
    }
    match number(text) {
        Some(_) => Ok(quoted(text)),
        None => Err(Problem::Broken(format!(
            "giá trị mong đợi “{}” không phải số",
            short(text)
        ))),
    }
}

/// Cùng những cách viết số mà `decimal` trong `runtime.js` nhận.
fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let is_digits = text.chars().all(|c| "0123456789+-.eE".contains(c));
    is_digits.then(|| text.parse().ok()).flatten()
}

/// Lời gọi lấy ra thứ được kiểm tra.
fn found(row: &CheckDoc) -> Result<String, Problem> {
    let path = row.path.trim();
    let named = |missing: &'static str| {
        if path.is_empty() {
            Err(Problem::Unfinished(missing))
        } else {
            Ok(typed(path))
        }
    };
    Ok(match row.check.as_str() {
        "status" => "statusCode()".into(),
        "time" => "responseTime()".into(),
        "size" => "bodySize()".into(),
        "body" => "bodyText()".into(),
        "header" => format!("header({})", named("chưa điền tên header")?),
        "cookie" => format!("cookie({})", named("chưa điền tên cookie")?),
        "css" => {
            let (selector, attribute) = attribute_of(path);
            if selector.is_empty() {
                return Err(Problem::Unfinished("chưa điền bộ chọn CSS"));
            }
            format!("css({}, {})", typed(selector), json!(attribute))
        }
        "xpath" => {
            if path.is_empty() {
                return Err(Problem::Unfinished("chưa điền XPath"));
            }
            let found = path::xpath(path).map_err(Problem::Broken)?;
            format!(
                "xpath({}, {}, {})",
                quoted(path),
                one_line(&Value::Array(found.steps).to_string()),
                one_line(&json!(found.attribute).to_string())
            )
        }
        // `json` và `schema`: đường dẫn trống là cả body.
        _ => {
            let steps = path::json(path).map_err(Problem::Broken)?;
            let name = if path.is_empty() { "body" } else { path };
            let steps = one_line(&Value::Array(steps).to_string());
            format!("json({}, {steps})", quoted(name))
        }
    })
}

/// `a.next@href` là thuộc tính `href` của `a.next`. Bộ chọn CSS không bao giờ kết thúc bằng `@tên`.
fn attribute_of(selector: &str) -> (&str, Option<&str>) {
    let is_name = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':'))
    };
    match selector.rsplit_once('@') {
        Some((selector, name)) if is_name(name) => (selector.trim(), Some(name)),
        _ => (selector, None),
    }
}

fn example(row: &CheckDoc, examples: &[ExampleDoc]) -> Result<String, Problem> {
    let name = row.path.as_str();
    if name.is_empty() {
        return Err(Problem::Unfinished("chưa chọn ví dụ"));
    }
    let example = examples
        .iter()
        .find(|example| example.name == name)
        .ok_or_else(|| Problem::Broken(format!("request này không có ví dụ tên “{name}”")))?;
    let response = &example.response;
    if response.base64 || response.cut {
        let why = if response.cut {
            "ví dụ chỉ giữ phần đầu của body nên không so được"
        } else {
            "body của ví dụ là dữ liệu nhị phân nên không so được"
        };
        return Err(Problem::Broken(why.into()));
    }
    let rules = &example.rules;
    // Chỉ so mã và body, nên `header:…` không có gì để bỏ.
    let skips_status = rules.ignored.iter().any(|text| text.trim() == "status");
    let ignored: Vec<Value> = rules
        .ignored
        .iter()
        .filter(|text| text.trim().starts_with('$'))
        .filter_map(|text| path::json(text).ok())
        .map(Value::Array)
        .collect();
    let rules = json!({
        "ignored": ignored,
        "anyOrder": rules.any_order,
        "key": rules.key,
        "keyOrder": rules.key_order,
    });
    Ok(format!(
        "likeExample({}, {}, {})",
        if skips_status { 0 } else { response.status },
        quoted(&response.body),
        one_line(&rules.to_string())
    ))
}

fn title(row: &CheckDoc) -> String {
    if !row.name.trim().is_empty() {
        return row.name.trim().to_owned();
    }
    let path = short(row.path.trim());
    let value = row.expected();
    let value = match value.as_str() {
        "" => "\"\"".to_owned(),
        value => short(value),
    };
    let subject = match row.check.as_str() {
        "status" => "Mã trạng thái".into(),
        "time" => "Thời gian".into(),
        "size" => "Cỡ body".into(),
        "body" => "Body".into(),
        "header" => format!("Header {path}"),
        "cookie" => format!("Cookie {path}"),
        "json" | "schema" if path.is_empty() || path == "$" => "Body".into(),
        "json" | "schema" | "xpath" | "css" => path.clone(),
        "example" => return format!("Giống ví dụ đã lưu “{path}”"),
        other => return format!("Kiểm tra “{}”", short(other)),
    };
    if row.check == "schema" {
        return format!("{subject} đúng với JSON Schema");
    }
    let unit = match row.check.as_str() {
        "time" => " ms",
        "size" => " byte",
        _ => "",
    };
    let less = if row.check == "time" {
        "dưới"
    } else {
        "nhỏ hơn"
    };
    match row.op.as_str() {
        "equals" => format!("{subject} bằng {value}{unit}"),
        "notEquals" => format!("{subject} khác {value}{unit}"),
        "greater" => format!("{subject} lớn hơn {value}{unit}"),
        "less" => format!("{subject} {less} {value}{unit}"),
        "between" => format!(
            "{subject} trong khoảng {}{unit}",
            value.replace("..", " đến ")
        ),
        "contains" => format!("{subject} chứa {value}"),
        "notContains" => format!("{subject} không chứa {value}"),
        "matches" => format!("{subject} khớp {value}"),
        "startsWith" => format!("{subject} bắt đầu bằng {value}"),
        "endsWith" => format!("{subject} kết thúc bằng {value}"),
        "type" => format!("{subject} là {}", kind_name(&row.expected())),
        "exists" => format!("Có {}", lower_first(&subject)),
        "notExists" => format!("Không có {}", lower_first(&subject)),
        "empty" => format!("{subject} trống"),
        "notEmpty" => format!("{subject} không trống"),
        "length" => format!("{subject} có độ dài {value}"),
        "every" => format!("Mọi phần tử của {subject} bằng {value}"),
        "some" => format!("{subject} có phần tử bằng {value}"),
        other => format!("{subject} {}", short(other)),
    }
}

/// Chỉ hạ chữ đầu của `Header`, `Cookie`, `Body`; đường dẫn giữ nguyên.
fn lower_first(subject: &str) -> String {
    for (upper, lower) in [("Header ", "header "), ("Cookie ", "cookie ")] {
        if let Some(rest) = subject.strip_prefix(upper) {
            return format!("{lower}{rest}");
        }
    }
    match subject {
        "Body" => "body".into(),
        other => other.into(),
    }
}

fn kind_name(kind: &str) -> String {
    match kind {
        "string" => "chuỗi",
        "number" => "số",
        "integer" => "số nguyên",
        "boolean" => "đúng/sai",
        "object" => "object",
        "array" => "mảng",
        "null" => "null",
        other => return short(other),
    }
    .to_owned()
}

fn short(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(SHOWN) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line,
    }
}

/// Chữ của người dùng thành một chuỗi JavaScript.
fn quoted(text: &str) -> String {
    one_line(&Value::from(text).to_string())
}

/// Như `quoted`, và thay `{{biến}}` lúc chạy.
fn typed(text: &str) -> String {
    if text.contains("{{") {
        format!("pm.variables.replaceIn({})", quoted(text))
    } else {
        quoted(text)
    }
}
