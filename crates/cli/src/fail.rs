//! Command errors, with a code programs can read when running with `--json`.

use s1post_store::StoreError;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Usage,
    NotFound,
    Ambiguous,
    Conflict,
    Refused,
    Failed,
}

impl Code {
    fn name(self) -> &'static str {
        match self {
            Self::Usage => "usage",
            Self::NotFound => "not_found",
            Self::Ambiguous => "ambiguous",
            Self::Conflict => "conflict",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct Fail {
    pub code: Code,
    pub message: String,
    /// The items that all match the typed name.
    pub matches: Vec<Value>,
}

impl Fail {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            matches: vec![],
        }
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(Code::Usage, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(Code::NotFound, message)
    }

    pub fn refused(message: impl Into<String>) -> Self {
        Self::new(Code::Refused, message)
    }
}

/// One error shape for every command. `message` has its secrets masked.
pub fn json(error: &anyhow::Error, message: &str) -> Value {
    let fail = error.downcast_ref::<Fail>();
    let code = match fail {
        Some(fail) => fail.code,
        None => match error.downcast_ref::<StoreError>() {
            Some(StoreError::NotFound(_)) => Code::NotFound,
            Some(StoreError::Conflict { .. }) => Code::Conflict,
            Some(StoreError::Refused(_)) => Code::Refused,
            _ => Code::Failed,
        },
    };
    let mut body = json!({"code": code.name(), "message": message});
    if let Some(fail) = fail.filter(|fail| !fail.matches.is_empty()) {
        body["matches"] = Value::from(fail.matches.clone());
    }
    json!({ "error": body })
}
