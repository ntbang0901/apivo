use std::fmt;

/// The error the server returns per RFC 6749 section 5.2, in the server's own words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    pub code: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OAuthError {
    #[error("missing {0}")]
    Missing(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Provider(ProviderError),
    #[error("{0}")]
    BadAnswer(String),
    /// This grant needs someone to sign in with a browser.
    #[error("not signed in, or the session has expired")]
    NeedsLogin,
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the provider returned the error {}", self.code)?;
        if let Some(text) = self.description.as_deref() {
            write!(f, ": {}", text.trim().trim_end_matches('.'))?;
        }
        match self.meaning() {
            Some(meaning) => write!(f, ". {meaning}"),
            None => Ok(()),
        }
    }
}

impl ProviderError {
    /// What the standard code means and what to check.
    pub fn meaning(&self) -> Option<&'static str> {
        Some(match self.code.as_str() {
            "invalid_client" => {
                "The Client ID or client secret is wrong, or the provider expects them elsewhere: \
                 switch \"Client authentication\" between header and body"
            }
            "invalid_grant" => {
                "The authorization code, password or refresh token is wrong, already used or expired. \
                 Get a new token from the start"
            }
            "invalid_request" => {
                "The request is missing a parameter or has one too many. Check the scope, callback URL and extra parameters"
            }
            "unauthorized_client" => {
                "This client may not use the selected grant type. Turn it on in the provider's \
                 admin page"
            }
            "unsupported_grant_type" => "The provider does not support the selected grant type",
            "unsupported_response_type" => {
                "The provider does not support this response type. With Implicit, switch to \
                 Authorization Code + PKCE"
            }
            "invalid_scope" => "The scope is wrong or this client has not been granted it",
            "invalid_target" => "The resource or audience does not match the provider",
            "access_denied" => "The user or the provider denied access",
            "redirect_uri_mismatch" => {
                "The callback URL is not registered in the provider's admin page"
            }
            "login_required" | "interaction_required" | "consent_required" => {
                "Sign in with the browser again"
            }
            "expired_token" => "The device code has expired. Get a new one",
            "server_error" => "The provider had an internal error",
            "temporarily_unavailable" => "The provider is overloaded. Try again in a few minutes",
            _ => return None,
        })
    }
}
