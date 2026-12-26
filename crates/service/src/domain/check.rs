//! Bảng Kiểm tra: tên và lỗi của từng dòng, gợi ý từ response, và đổi dòng thành script.

use s1post_store::{CheckDoc, CheckNote, ExampleDoc, check_script, describe_check};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

/// Đủ sâu và đủ nhiều để chọn, mà danh sách gợi ý vẫn dùng được.
const DEEPEST: usize = 6;
const MOST_PATHS: usize = 300;
/// Bộ dòng tạo sẵn chỉ để người dùng bỏ bớt, nên không kê hết một body lớn.
const MOST_FIELDS: usize = 20;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("check.describe", describe),
        Route::new("check.script", script),
        Route::new("check.paths", paths),
        Route::new("check.fromResponse", from_response),
    ]
}

#[derive(Deserialize, TS)]
struct Rows {
    rows: Vec<CheckDoc>,
    /// Ví dụ của request, cho dòng "giống ví dụ đã lưu".
    examples: Vec<ExampleDoc>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct CheckLine {
    /// Tên test mà dòng này sinh ra.
    title: String,
    /// Vì sao dòng này chưa chạy được.
    problem: Option<String>,
    /// Bằng `TestView.row` của kết quả mà dòng này cho ra.
    key: String,
}

async fn describe(_: Ctx, params: Rows) -> Result<Vec<CheckLine>, ApiError> {
    let line = |row: &CheckDoc| {
        let CheckNote {
            title,
            problem,
            key,
        } = describe_check(row, &params.examples);
        CheckLine {
            title,
            problem,
            key,
        }
    };
    Ok(params.rows.iter().map(line).collect())
}

/// Đoạn script làm cùng việc với các dòng, để người dùng sửa tiếp bằng tay.
async fn script(_: Ctx, params: Rows) -> Result<String, ApiError> {
    Ok(check_script(&params.rows, &params.examples))
}

#[derive(Deserialize, TS)]
struct ResponseId {
    /// `SendReport.id`.
    id: String,
}

#[derive(Serialize, TS)]
struct JsonPlace {
    path: String,
    /// `string`, `number`, `integer`, `boolean`, `object`, `array` hoặc `null`.
    kind: String,
}

/// Các đường dẫn có thật trong body JSON. Body khác JSON thì trống.
async fn paths(ctx: Ctx, params: ResponseId) -> Result<Vec<JsonPlace>, ApiError> {
    let body = ctx.response(&params.id)?.body.clone();
    let Some(body) = json_of(&body) else {
        return Ok(vec![]);
    };
    let mut found = vec![];
    walk(&body, "$".into(), 0, &mut found);
    Ok(found)
}

fn walk(value: &Value, path: String, depth: usize, found: &mut Vec<JsonPlace>) {
    if found.len() >= MOST_PATHS {
        return;
    }
    found.push(JsonPlace {
        path: path.clone(),
        kind: kind_of(value).into(),
    });
    if depth == DEEPEST {
        return;
    }
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                walk(value, format!("{path}{}", step(name)), depth + 1, found);
            }
        }
        // Các phần tử thường cùng hình dạng, nên phần tử đầu là đủ.
        Value::Array(items) => {
            if let Some(first) = items.first() {
                walk(first, format!("{path}[0]"), depth + 1, found);
            }
        }
        _ => {}
    }
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct FromResponse {
    id: String,
    status: u16,
    /// Mili giây lần gửi đó mất.
    elapsed: f64,
    /// Header `Content-Type` của response, trống khi không có.
    content_type: String,
}

/// Một bộ dòng hợp lý để người dùng bỏ bớt: mã trạng thái, thời gian, loại nội dung và kiểu của các
/// trường chính.
async fn from_response(ctx: Ctx, params: FromResponse) -> Result<Vec<CheckDoc>, ApiError> {
    let body = ctx.response(&params.id)?.body.clone();
    let mut rows = vec![CheckDoc::new(
        "status",
        "",
        "equals",
        &params.status.to_string(),
    )];
    // Chừa rộng gấp đôi, làm tròn lên nửa giây, để mạng chậm một chút không làm hỏng test.
    let limit = ((params.elapsed * 2.0 / 500.0).ceil().max(1.0) * 500.0) as u64;
    rows.push(CheckDoc::new("time", "", "less", &limit.to_string()));
    let media = params
        .content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim();
    if !media.is_empty() {
        rows.push(CheckDoc::new("header", "Content-Type", "contains", media));
    }
    if let Some(body) = json_of(&body) {
        rows.extend(shape_of(&body));
    }
    Ok(rows)
}

fn shape_of(body: &Value) -> Vec<CheckDoc> {
    let typed = |path: String, value: &Value| match value {
        Value::Null => CheckDoc::new("json", &path, "exists", ""),
        value => CheckDoc::new("json", &path, "type", kind_of(value)),
    };
    let fields = |root: &str, value: &Value| -> Vec<CheckDoc> {
        let fields = value.as_object().into_iter().flatten();
        fields
            .take(MOST_FIELDS)
            .map(|(name, value)| typed(format!("{root}{}", step(name)), value))
            .collect()
    };
    match body {
        Value::Object(_) => fields("$", body),
        Value::Array(items) => {
            let mut rows = vec![typed("$".into(), body)];
            rows.extend(
                items
                    .first()
                    .map(|first| fields("$[0]", first))
                    .unwrap_or_default(),
            );
            rows
        }
        value => vec![typed("$".into(), value)],
    }
}

fn json_of(body: &[u8]) -> Option<Value> {
    let body = body.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(body);
    serde_json::from_slice(body).ok()
}

fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(number) if number.is_f64() => "number",
        Value::Number(_) => "integer",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Một bước của JSONPath, viết giống `jsonPath` của giao diện.
fn step(name: &str) -> String {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let is_plain = name
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && name.chars().all(is_word);
    if is_plain {
        return format!(".{name}");
    }
    let quoted = name
        .replace('\\', r"\\")
        .replace('\'', r"\'")
        .replace('\n', r"\n")
        .replace('\r', r"\r")
        .replace('\t', r"\t");
    format!("['{quoted}']")
}
