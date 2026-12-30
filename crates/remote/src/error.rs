use apivo_core::APP_NAME;
use apivo_http::HttpError;
use apivo_wire::ErrorInfo;

/// No message carries the sign-in token.
#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    #[error("could not reach the server: {0}")]
    Offline(String),
    #[error(
        "the server at this address is not the one you connected to. Its owner may have changed the certificate, \
         or someone may be in between. Ask the owner, then paste a new invite link"
    )]
    WrongServer {
        /// Fingerprint of the certificate the server just presented.
        seen: Option<[u8; 32]>,
    },
    /// It answered, but asks to be left alone for a while.
    #[error("{0}")]
    Later(String),
    #[error("{0}")]
    NoKey(String),
    #[error("{}", .0.message)]
    Refused(Box<ErrorInfo>),
    #[error(
        "something between this computer and the server refused a large upload. Ask the server owner to raise the \
         upload limit of the reverse proxy to at least 10 MB"
    )]
    TooLarge,
    #[error("{}", version(*server))]
    Version { server: u32 },
    #[error(
        "the server returned a response the app cannot read. Check that the address really is an \
         {APP_NAME} server"
    )]
    Broken,
}

fn version(server: u32) -> &'static str {
    if server > 1 {
        "this server is newer than the app. Update the app"
    } else {
        "this server is older than the app. Ask its owner to update it"
    }
}

impl From<HttpError> for RemoteError {
    fn from(error: HttpError) -> Self {
        match error {
            HttpError::WrongServer { seen } => Self::WrongServer { seen },
            other => Self::Offline(other.to_string()),
        }
    }
}
