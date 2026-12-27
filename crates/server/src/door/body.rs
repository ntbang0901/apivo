//! Đọc tham số của một lượt gọi và viết câu trả lời.

use std::time::Duration;

use axum::{
    body::{Body, to_bytes},
    extract::{Query, Request},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use serde::{Serialize, de::DeserializeOwned};

use super::{Call, error::Trouble};

const SLOWEST_BODY: Duration = Duration::from_secs(60);
/// Thân của đường không khóa chỉ có tên và mật khẩu, không cần tới mức của người đã vào.
const STRANGER_BODY: usize = 64 * 1024;

/// Tham số đọc từ query với GET và DELETE, từ thân JSON với phần còn lại.
pub async fn params<P: DeserializeOwned>(call: &Call, request: Request) -> Result<P, Trouble> {
    if matches!(*request.method(), Method::GET | Method::DELETE) {
        return Query::<P>::try_from_uri(request.uri())
            .map(|query| query.0)
            .map_err(|error| Trouble::invalid(format!("tham số sai: {}", error.body_text())));
    }
    let known = call.badge.is_some();
    let limit = match known {
        true => call.app.config.limits.push,
        false => call.app.config.limits.push.min(STRANGER_BODY),
    };
    let too_large = || Trouble::too_large("thân lượt gọi quá lớn, chia nhỏ rồi gửi lại");
    let declared = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<usize>().ok());
    if declared.is_some_and(|size| size > limit) {
        if known {
            drain(request.into_body(), limit).await;
        }
        return Err(too_large());
    }
    let body = tokio::time::timeout(SLOWEST_BODY, to_bytes(request.into_body(), limit))
        .await
        .map_err(|_| Trouble::invalid("gửi thân quá chậm"))?
        .map_err(|error| match std::error::Error::source(&error) {
            Some(cause) if cause.to_string().contains("limit") => too_large(),
            _ => Trouble::invalid("không đọc được thân lượt gọi"),
        })?;
    let text: &[u8] = if body.is_empty() { b"{}" } else { &body };
    serde_json::from_slice(text)
        .map_err(|error| Trouble::invalid(format!("thân không đúng dạng: {error}")))
}

/// Đọc bỏ phần thân quá cỡ trước khi trả 413. Đóng kết nối khi còn thân chưa đọc thì máy khách đang
/// gửi bị ngắt ngang, chỉ thấy đứt mạng chứ không biết vì sao. Chỉ làm cho người đã qua cửa, và có
/// chặn trên.
pub async fn drain(body: Body, limit: usize) {
    let mut left = limit.saturating_mul(4);
    let mut pieces = body.into_data_stream();
    let reading = async {
        while let Some(Ok(piece)) = pieces.next().await {
            let Some(rest) = left.checked_sub(piece.len()) else {
                break;
            };
            left = rest;
        }
    };
    let _ = tokio::time::timeout(SLOWEST_BODY, reading).await;
}

pub fn json<R: Serialize>(answer: &R) -> Response {
    match serde_json::to_vec(answer) {
        Ok(body) => ([(header::CONTENT_TYPE, "application/json")], body).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
