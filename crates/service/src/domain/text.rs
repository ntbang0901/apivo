//! Trình bày lại nội dung chữ cho dễ đọc.

use s1post_inspect::{
    Problem, json,
    payload::{self, PayloadKind},
    xml,
};
use serde::Deserialize;
use serde_json::json;
use ts_rs::TS;

use super::response::kind::ContentKind;
use crate::{ApiError, ctx::Ctx, route::Route};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("text.format", format),
        Route::new("text.encode", encode),
    ]
}

/// `None` khi chưa biết cách làm đẹp loại nội dung này.
pub(crate) fn pretty(
    text: &str,
    kind: ContentKind,
    indent: &str,
) -> Option<Result<String, Problem>> {
    match kind {
        ContentKind::Json => Some(json::pretty(text, indent)),
        ContentKind::Xml => Some(xml::pretty(text, indent)),
        _ => None,
    }
}

#[derive(Deserialize, TS)]
struct FormatText {
    text: String,
    kind: ContentKind,
    /// Phần thụt vào của mỗi cấp, ví dụ hai dấu cách.
    indent: String,
}

async fn format(_: Ctx, params: FormatText) -> Result<String, ApiError> {
    let FormatText { text, kind, indent } = params;
    tokio::task::spawn_blocking(move || pretty(&text, kind, &indent))
        .await?
        .ok_or_else(|| ApiError::refused("this kind of content cannot be beautified yet"))?
        .map_err(ApiError::from)
}

#[derive(Deserialize, TS)]
struct EncodeText {
    kind: PayloadKind,
    text: String,
}

/// Số byte sẽ đi trên đường truyền. Lỗi khi chữ không viết được thành byte theo kiểu đã chọn.
async fn encode(_: Ctx, EncodeText { kind, text }: EncodeText) -> Result<usize, ApiError> {
    let bytes = tokio::task::spawn_blocking(move || payload::encode(kind, &text)).await?;
    Ok(bytes.map_err(ApiError::refused)?.len())
}

impl From<Problem> for ApiError {
    fn from(problem: Problem) -> Self {
        let Problem {
            message,
            line,
            column,
        } = problem;
        Self {
            detail: Some(json!({ "line": line, "column": column })),
            ..Self::refused(format!("line {line}, column {column}: {message}"))
        }
    }
}
