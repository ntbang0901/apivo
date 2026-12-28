use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;

/// A canned reply.
#[derive(Clone, Debug)]
pub struct Reply {
    pub(crate) status: u16,
    pub(crate) reason: Option<String>,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
    pub(crate) delay: Duration,
    pub(crate) close: bool,
}

impl Reply {
    pub fn new(status: u16) -> Self {
        Self {
            status,
            reason: None,
            headers: vec![],
            body: vec![],
            delay: Duration::ZERO,
            close: false,
        }
    }

    pub fn text(body: impl Into<Vec<u8>>) -> Self {
        Self::new(200)
            .header("Content-Type", "text/plain")
            .body(body)
    }

    pub fn json(value: &Value) -> Self {
        Self::new(200)
            .header("Content-Type", "application/json")
            .body(value.to_string())
    }

    pub fn status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Closes the connection after replying.
    pub fn close(mut self) -> Self {
        self.close = true;
        self
    }

    /// Reads the format shared with the comparison tool:
    /// `{status, reason, headers: [[name, value]], body | bodyBase64, delay, close}`.
    pub fn from_json(spec: &Value) -> Self {
        let mut reply = Self::new(spec["status"].as_u64().unwrap_or(200) as u16);
        reply.reason = spec["reason"].as_str().map(str::to_owned);
        for pair in spec["headers"].as_array().into_iter().flatten() {
            let value = match &pair[1] {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            reply = reply.header(pair[0].as_str().unwrap_or_default(), value);
        }
        reply.body = match (&spec["bodyBase64"], &spec["body"]) {
            (Value::String(encoded), _) => STANDARD.decode(encoded).expect("valid bodyBase64"),
            (_, Value::String(text)) => text.clone().into_bytes(),
            (_, Value::Null) => vec![],
            (_, other) => other.to_string().into_bytes(),
        };
        reply.delay = Duration::from_millis(spec["delay"].as_u64().unwrap_or(0));
        reply.close = spec["close"].as_bool().unwrap_or(false);
        reply
    }
}

pub(crate) fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "",
    }
}
