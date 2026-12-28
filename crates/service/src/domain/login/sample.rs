//! Response mẫu của một request đăng nhập, để người dùng bấm chọn chỗ có token thay vì tự gõ đường dẫn.

use s1post_runner::{ItemOutcome, MASK, Redactor};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, domain::request::quiet::send_quietly};

/// Cây lớn hơn thì giao diện vẽ không nổi, mà câu trả lời đăng nhập thì chỉ vài nghìn byte.
const MOST: usize = 512 * 1024;

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct SampleOf {
    request: String,
    environment: Option<String>,
}

/// Mọi giá trị trông như bí mật đã được che, vì chọn chỗ thì chỉ cần tên.
#[derive(Default, Serialize, TS)]
pub(super) struct SampleView {
    /// `null` khi không nhận được response, xem `error`.
    status: Option<u16>,
    error: Option<String>,
    /// `null` khi body không phải JSON hoặc quá lớn.
    body: Option<Value>,
    headers: Vec<SampleField>,
    cookies: Vec<SampleField>,
}

#[derive(Serialize, TS)]
struct SampleField {
    name: String,
    value: String,
}

pub(super) async fn sample(ctx: Ctx, params: SampleOf) -> Result<SampleView, ApiError> {
    let environment = params.environment.as_deref();
    let report = send_quietly(&ctx, &params.request, environment).await?;
    let mut redactor = Redactor::new();
    let exchange = match &report.outcome {
        ItemOutcome::Answered(exchange) => exchange,
        _ => {
            let error = report
                .error()
                .unwrap_or_else(|| "the request's script skipped the send".into());
            return Ok(SampleView {
                error: Some(redactor.text(&error).into_owned()),
                ..SampleView::default()
            });
        }
    };
    for hop in exchange.hops() {
        redactor.learn_hop(hop);
    }
    let response = exchange.response();
    let body = Some(&response.body).filter(|body| body.len() <= MOST);
    let hops = exchange.hops().filter_map(|hop| hop.response.as_ref());
    let set = hops.flat_map(|response| response.headers.get_all("Set-Cookie"));
    Ok(SampleView {
        status: Some(response.status),
        error: None,
        body: body
            .and_then(|body| serde_json::from_slice(body).ok())
            .map(|body| hide_opaque(redactor.part("", body))),
        headers: response
            .headers
            .iter()
            .filter(|header| !header.name.eq_ignore_ascii_case("set-cookie"))
            .map(|header| field(&header.name, &header.value, &redactor))
            .collect(),
        cookies: set
            .filter_map(|line| line.split(';').next()?.split_once('='))
            .map(|(name, value)| SampleField {
                name: name.trim().to_owned(),
                value: if value.is_empty() { "" } else { MASK }.to_owned(),
            })
            .collect(),
    })
}

fn field(name: &str, value: &str, redactor: &Redactor) -> SampleField {
    SampleField {
        name: name.to_owned(),
        value: redactor.field(name, value),
    }
}

/// Tên ô có khi không nói gì, như `{"data": "…"}`, nhưng chữ dài không có khoảng trắng thì hay là token.
fn hide_opaque(value: Value) -> Value {
    match value {
        Value::String(text) if text.len() >= 20 && !text.contains([' ', ':']) => MASK.into(),
        Value::Array(items) => items.into_iter().map(hide_opaque).collect(),
        Value::Object(fields) => {
            let hidden = fields
                .into_iter()
                .map(|(name, value)| (name, hide_opaque(value)));
            Value::Object(hidden.collect())
        }
        other => other,
    }
}
