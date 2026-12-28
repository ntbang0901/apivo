//! Reading the parameters of a call and writing the answer.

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
/// The body of a route without a key only holds a name and a password, so it does not get the
/// allowance of a signed-in caller.
const STRANGER_BODY: usize = 64 * 1024;

/// Parameters come from the query for GET and DELETE, from the JSON body for the rest.
pub async fn params<P: DeserializeOwned>(call: &Call, request: Request) -> Result<P, Trouble> {
    if matches!(*request.method(), Method::GET | Method::DELETE) {
        return Query::<P>::try_from_uri(request.uri())
            .map(|query| query.0)
            .map_err(|error| {
                Trouble::invalid(format!("invalid parameters: {}", error.body_text()))
            });
    }
    let known = call.badge.is_some();
    let limit = match known {
        true => call.app.config.limits.push,
        false => call.app.config.limits.push.min(STRANGER_BODY),
    };
    let too_large = || Trouble::too_large("the request body is too large; split it and send again");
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
        .map_err(|_| Trouble::invalid("the body was sent too slowly"))?
        .map_err(|error| match std::error::Error::source(&error) {
            Some(cause) if cause.to_string().contains("limit") => too_large(),
            _ => Trouble::invalid("could not read the request body"),
        })?;
    let text: &[u8] = if body.is_empty() { b"{}" } else { &body };
    serde_json::from_slice(text).map_err(|error| {
        Trouble::invalid(format!("the body is not in the expected format: {error}"))
    })
}

/// Drain an oversized body before answering 413. Closing with unread body cuts off a client that is
/// still sending, which then only sees a dropped connection and not why. Done only for callers past
/// the door, and with an upper bound.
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
