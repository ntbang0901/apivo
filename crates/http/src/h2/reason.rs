//! Turns HTTP/2 errors into messages, and decides whether resending is allowed.

use h2::Reason;

use crate::{
    HttpError,
    error::tagged,
    failure::{Advice, Failure},
    net::read_error,
};

/// `answered` means the server already replied in HTTP/2, so it cannot be an HTTP/1.1-only server.
pub(crate) fn failure(error: h2::Error, host: &str, answered: bool) -> Failure {
    let advice = match error.reason() {
        Some(Reason::HTTP_1_1_REQUIRED) if error.is_remote() => Advice::UseHttp1,
        Some(Reason::REFUSED_STREAM) if error.is_remote() => Advice::NotProcessed,
        Some(Reason::NO_ERROR) if error.is_go_away() => Advice::NotProcessed,
        // GOAWAY only breaks the streams the server marks as not processed.
        _ if error.is_go_away() && error.is_remote() => Advice::Stale,
        _ if error.is_go_away() || error.is_io() => Advice::Unknown,
        _ => Advice::GiveUp,
    };
    let error = match error.reason() {
        Some(reason) if error.is_remote() => {
            let (what, code) = if error.is_go_away() {
                ("closed the HTTP/2 connection", "ERR_HTTP2_SESSION_ERROR")
            } else {
                ("reset the HTTP/2 stream", "ERR_HTTP2_STREAM_ERROR")
            };
            let why = meaning(reason);
            HttpError::protocol(&format!("the server {what}: {why} [{reason:?}]"), code)
        }
        Some(reason) => {
            let hint = if answered {
                ""
            } else {
                "; the server may only speak HTTP/1.1"
            };
            HttpError::Protocol(tagged(
                &format!("the data is not valid HTTP/2{hint} [{reason:?}]"),
                "ERR_HTTP2_ERROR",
            ))
        }
        None if error.is_io() => error
            .into_io()
            .map_or(HttpError::Closed, |io| read_error(io, host)),
        None => HttpError::Protocol(tagged(&format!("HTTP/2 error: {error}"), "ERR_HTTP2_ERROR")),
    };
    Failure { error, advice }
}

fn meaning(reason: Reason) -> &'static str {
    match reason {
        Reason::NO_ERROR => "no reason given",
        Reason::PROTOCOL_ERROR => "it considers the request a protocol violation",
        Reason::INTERNAL_ERROR => "internal server error",
        Reason::FLOW_CONTROL_ERROR => "it considers that too much data was sent",
        Reason::SETTINGS_TIMEOUT => "it waited too long for the settings to be acknowledged",
        Reason::STREAM_CLOSED => "the stream is already closed",
        Reason::FRAME_SIZE_ERROR => "it does not accept a frame of this size",
        Reason::REFUSED_STREAM => "it refused and did not process the request",
        Reason::CANCEL => "it no longer needs it",
        Reason::COMPRESSION_ERROR => "it could not decompress the headers",
        Reason::CONNECT_ERROR => "the connection to the target was cut",
        Reason::ENHANCE_YOUR_CALM => "it considers that we are sending too much",
        Reason::INADEQUATE_SECURITY => "TLS is not secure enough for it",
        Reason::HTTP_1_1_REQUIRED => "it requires HTTP/1.1",
        _ => "unknown code",
    }
}
