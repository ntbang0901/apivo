//! Routes about the server itself: whether it is alive, how to sign in, which routes exist.

use apivo_access::Caller;
use apivo_wire::Hello;
use axum::{
    extract::Request,
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::Value;

use crate::{
    account::me::Nothing,
    door::{Call, Endpoint, error::Trouble, openapi},
};

/// Version number of the routes under `/api/v1`.
const API: u32 = 1;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::raw_open(
            Method::GET,
            "/healthz",
            "a monitoring system only needs to know the server is working",
            "Health check",
            health,
        ),
        Endpoint::open(
            Method::GET,
            "/api/v1/hello",
            "the app needs to know how to sign in before it has a key",
            "Server information",
            hello,
        ),
        Endpoint::session(
            Method::GET,
            "/api/v1/openapi.json",
            "OpenAPI description of every route",
            described,
        ),
    ]
}

/// The store is readable and the writer still takes work. It says nothing more.
async fn health(call: Call, _: Request) -> Result<Response, Trouble> {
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
        sign_in: vec!["password".into(), "browser".into()],
        password_mail: call.app.mail.is_some(),
    })
}

async fn described(_: Call, _: Caller, _: Nothing) -> Result<Value, Trouble> {
    Ok(openapi::document(&crate::endpoints()))
}
