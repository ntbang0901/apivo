//! Những đường nói về chính server: còn sống không, đăng nhập bằng cách nào, có những đường nào.

use axum::{
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use s1post_access::Caller;
use s1post_wire::Hello;
use serde_json::Value;

use crate::{
    account::me::Nothing,
    door::{Call, Endpoint, error::Trouble, openapi},
};

/// Số của bộ đường dưới `/api/v1`.
const API: u32 = 1;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::raw_open(
            Method::GET,
            "/healthz",
            "máy giám sát chỉ cần biết server còn làm việc không",
            "Còn làm việc không",
            health,
        ),
        Endpoint::open(
            Method::GET,
            "/api/v1/hello",
            "app cần biết cách đăng nhập trước khi có khóa",
            "Chào",
            hello,
        ),
        Endpoint::session(
            Method::GET,
            "/api/v1/openapi.json",
            "Mô tả mọi đường theo OpenAPI",
            described,
        ),
    ]
}

/// Đọc được và luồng ghi còn nhận việc. Không nói gì hơn.
async fn health(call: Call) -> Result<Response, Trouble> {
    let store = &call.app.store;
    let read = store
        .readers
        .read(|db| Ok(db.query_row("SELECT 1 FROM meta", [], |_| Ok(()))?))
        .await;
    let written = store.writer.run(|_| Ok(())).await;
    let (status, text) = match read.and(written) {
        Ok(()) => (StatusCode::OK, "ok"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, ""),
    };
    Ok((status, [(header::CONTENT_TYPE, "text/plain")], text).into_response())
}

async fn hello(call: Call, _: Nothing) -> Result<Hello, Trouble> {
    Ok(Hello {
        api: API,
        server: call.app.server_id.clone(),
        sign_in: vec!["password".into()],
    })
}

async fn described(_: Call, _: Caller, _: Nothing) -> Result<Value, Trouble> {
    Ok(openapi::document(&crate::endpoints()))
}
