//! Opens the way to a known server, with the app's network settings.

use std::sync::{Arc, Mutex, PoisonError};

use s1post_local::SessionRow;
use s1post_remote::{Remote, RemoteError, Server, Token, address};
use serde_json::json;

use crate::{ApiError, App, AppSettings, ErrorCode, network};

/// One session per program, so signing out of one does not sign out the other.
pub(crate) const CLIENT: &str = "app";

/// A shared client to keep connections, rebuilt when network settings change.
#[derive(Default)]
pub(crate) struct Clients(Mutex<Option<(Arc<AppSettings>, s1post_http::Client)>>);

impl Clients {
    pub fn get(&self, app: &App) -> Result<s1post_http::Client, ApiError> {
        let settings = app.settings();
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((used, client)) = &*kept
            && Arc::ptr_eq(used, &settings)
        {
            return Ok(client.clone());
        }
        let config = network::client(app, &settings)?;
        let client = s1post_http::Client::new(config).map_err(|error| {
            ApiError::refused(format!("the network settings cannot be used yet: {error}"))
        })?;
        *kept = Some((settings, client.clone()));
        Ok(client)
    }
}

/// A server communication error, with a kind so the UI knows what to offer.
pub(crate) fn failure(error: RemoteError) -> ApiError {
    let kind = match &error {
        RemoteError::Offline(_) => "offline",
        RemoteError::WrongServer { .. } => "wrongServer",
        RemoteError::NoKey(_) => "noKey",
        RemoteError::Refused(_)
        | RemoteError::TooLarge
        | RemoteError::Version { .. }
        | RemoteError::Broken => "refused",
    };
    ApiError {
        detail: Some(json!({ "remote": kind })),
        ..ApiError::new(ErrorCode::Refused, error.to_string())
    }
}

/// The connection to a signed-in server.
pub(crate) fn connect(app: &App, id: &str) -> Result<(Remote, SessionRow), ApiError> {
    let row = app.db().remotes()?.into_iter().find(|row| row.id == id);
    let row =
        row.ok_or_else(|| ApiError::not_found("this server was removed from this computer"))?;
    let signed_out = || {
        failure(RemoteError::NoKey(
            "you are signed out of this server".into(),
        ))
    };
    let sessions = app.db().sessions(CLIENT)?;
    let session = sessions.into_iter().find(|session| session.remote == id);
    let session = session.ok_or_else(signed_out)?;
    let token = app
        .db()
        .session_token(app.key()?, id, &session.account, CLIENT)?
        .ok_or_else(signed_out)?;
    let pin = row.pin.and_then(|pin| pin.try_into().ok());
    let server = Server {
        address: address(&row.address)
            .ok_or_else(|| ApiError::refused("the saved server address is no longer valid"))?,
        pin,
    };
    let client = app.sync().client(app)?;
    Ok((
        Remote::new(client, server, Some(Token::new(token))),
        session,
    ))
}
