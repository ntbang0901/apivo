use apivo_access::Denied;
use apivo_wire::{ErrorBody, ErrorCode, ErrorInfo};
use serde_json::{Value, json};

/// The error a caller gets back. `message` is for a person to read.
#[derive(Clone, Debug)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    pub detail: Option<Value>,
    /// Seconds to wait before calling again.
    pub retry_after: Option<u64>,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
            retry_after: None,
        }
    }

    pub fn body(&self, request_id: &str) -> ErrorBody {
        ErrorBody {
            error: ErrorInfo {
                code: self.code,
                message: self.message.clone(),
                request_id: request_id.into(),
                detail: self.detail.clone(),
            },
        }
    }
}

/// Every way a piece of work can fail. `Internal` only goes to the log; the caller only gets the
/// request ID.
#[derive(Debug)]
pub enum Trouble {
    Api(ApiError),
    Internal(String),
}

impl Trouble {
    fn api(code: ErrorCode, message: impl Into<String>) -> Self {
        Self::Api(ApiError::new(code, message))
    }

    fn with(code: ErrorCode, message: impl Into<String>, detail: Value) -> Self {
        let mut error = ApiError::new(code, message);
        error.detail = Some(detail);
        Self::Api(error)
    }

    pub fn unauthorized() -> Self {
        Self::api(
            ErrorCode::Unauthorized,
            "sign-in required: the key is missing, wrong, expired or revoked",
        )
    }

    /// Not existing and not being allowed to see must look the same, so there is one message with
    /// nothing attached.
    pub fn not_found() -> Self {
        Self::api(ErrorCode::NotFound, "not found")
    }

    pub fn forbidden(message: &str) -> Self {
        Self::api(ErrorCode::Forbidden, message)
    }

    pub fn forbidden_ask(who: Vec<String>) -> Self {
        Self::with(
            ErrorCode::Forbidden,
            "you do not have permission to do this",
            json!({ "askTo": who }),
        )
    }

    /// `password` must be entered again, or `code` entered.
    pub fn confirm(need: &str) -> Self {
        let message = if need == "code" {
            "enter the two-factor code"
        } else {
            "re-enter your password to continue"
        };
        Self::with(ErrorCode::Confirm, message, json!({ "need": need }))
    }

    /// A two-factor code that is wrong, too old or already used.
    pub fn wrong_code() -> Self {
        Self::with(
            ErrorCode::Confirm,
            "that two-factor code is wrong or already used",
            json!({ "need": "code", "wrong": true }),
        )
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::api(ErrorCode::Invalid, message)
    }

    pub fn invalid_field(field: &str, message: impl Into<String>) -> Self {
        Self::with(ErrorCode::Invalid, message, json!({ "field": field }))
    }

    pub fn conflict(message: &str) -> Self {
        Self::api(ErrorCode::Conflict, message)
    }

    pub fn forked() -> Self {
        Self::api(
            ErrorCode::Forked,
            "the server restarted or its data was replaced; compare again",
        )
    }

    pub fn resync(view: &str, seq: i64) -> Self {
        Self::with(
            ErrorCode::Resync,
            "a pull from the start is required",
            json!({ "view": view, "seq": seq }),
        )
    }

    pub fn too_large(message: &str) -> Self {
        Self::api(ErrorCode::TooLarge, message)
    }

    pub fn too_many(seconds: u64) -> Self {
        let mut error = ApiError::new(ErrorCode::TooMany, "too many calls; wait, then try again");
        error.retry_after = Some(seconds.max(1));
        Self::Api(error)
    }

    pub fn busy() -> Self {
        let mut error = ApiError::new(ErrorCode::Busy, "the server is busy; try again in a moment");
        error.retry_after = Some(1);
        Self::Api(error)
    }
}

impl From<Denied> for Trouble {
    fn from(denied: Denied) -> Self {
        match denied {
            Denied::Unknown => Self::unauthorized(),
            Denied::Hidden => Self::not_found(),
            Denied::Forbidden => Self::forbidden("you do not have permission to do this"),
            Denied::Broken(error) => Self::Internal(error),
        }
    }
}

macro_rules! internal {
    ($($error:ty),*) => {$(
        impl From<$error> for Trouble {
            fn from(error: $error) -> Self {
                Self::Internal(error.to_string())
            }
        }
    )*};
}

internal!(
    rusqlite::Error,
    std::io::Error,
    serde_json::Error,
    openssl::error::ErrorStack
);

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Api(error) => f.write_str(&error.message),
            Self::Internal(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for Trouble {}
