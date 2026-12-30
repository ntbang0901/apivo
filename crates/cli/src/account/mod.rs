//! The command line's own sign-in to a sync server: `login`, `whoami` and `logout`. It is kept
//! apart from the app's, so signing out of one leaves the other in.

mod browser;
mod login;
mod whoami;

use anyhow::{Context, Result};
use apivo_core::env_var;
use apivo_local::{Db, RemoteRow, SessionRow};
use apivo_remote::{Remote, RemoteError, Server, Token, address, invite};

pub use login::login;
pub use whoami::{logout, whoami};

use crate::{fail::Fail, keystore::usual_network, problem, vault};

/// Marks the sessions this program made, next to the app's.
const CLIENT: &str = "cli";

/// The machine's data, shared with the app.
struct Known {
    db: Db,
}

impl Known {
    fn open() -> Result<Self> {
        Ok(Self {
            db: vault::open_or_create()?,
        })
    }

    fn servers(&self) -> Result<Vec<RemoteRow>> {
        Ok(self.db.remotes()?)
    }

    /// The saved server at this address. A fingerprint given with the address has to match.
    fn at(&self, server: &Server) -> Result<Option<RemoteRow>> {
        let address = server.address.as_str();
        Ok(self.servers()?.into_iter().find(|row| {
            row.address == address
                && server
                    .pin
                    .is_none_or(|pin| row.pin.as_deref() == Some(&pin[..]))
        }))
    }

    fn session(&self, remote: &str) -> Result<Option<SessionRow>> {
        let sessions = self.db.sessions(CLIENT)?;
        Ok(sessions.into_iter().find(|one| one.remote == remote))
    }

    fn token(&self, session: &SessionRow) -> Result<Option<Token>> {
        let key = self.db.key().context("cannot open the saved sign-in")?;
        let token = self
            .db
            .session_token(key, &session.remote, &session.account, CLIENT)?;
        Ok(token.map(Token::new))
    }

    /// The saved servers this program is signed in to.
    fn signed_in(&self) -> Result<Vec<RemoteRow>> {
        let sessions = self.db.sessions(CLIENT)?;
        let mut servers = self.servers()?;
        servers.retain(|row| sessions.iter().any(|one| one.remote == row.id));
        Ok(servers)
    }
}

/// An invite link or an address, as typed or given in the environment.
fn parse(text: &str) -> Result<Server> {
    let text = text.trim();
    if let Some((scheme, _)) = text.split_once("://")
        && apivo_core::is_link_scheme(scheme)
    {
        return invite(text).ok_or_else(|| {
            Fail::usage("the invite link cannot be read; copy the whole line again").into()
        });
    }
    let address = address(text).ok_or_else(|| {
        Fail::usage(format!(
            "\"{}\" is not a server address; it has to start with https://",
            problem::typed(text)
        ))
    })?;
    Ok(Server { address, pin: None })
}

/// The server a saved row stands for.
fn server_of(row: &RemoteRow) -> Result<Server> {
    let address = address(&row.address).context("the saved server address is damaged")?;
    let pin = row.pin.clone().and_then(|pin| pin.try_into().ok());
    Ok(Server { address, pin })
}

/// The address given, with the fingerprint saved for it when it came without one.
fn completed(known: &Known, text: &str) -> Result<Server> {
    let mut server = parse(text)?;
    if server.pin.is_none()
        && let Some(row) = known.at(&server)?
    {
        server.pin = server_of(&row)?.pin;
    }
    Ok(server)
}

/// An API key keeps working until it is revoked; only a sign-in ends by signing out.
fn is_session(token: &Token) -> bool {
    token.reveal().starts_with("s1s_")
}

fn remote(server: Server, token: Option<Token>) -> Result<Remote> {
    let client = apivo_http::Client::new(usual_network()).context("cannot set up the network")?;
    Ok(Remote::new(client, server, token))
}

/// What to say when a call to the server did not work.
fn said(error: &RemoteError, server: &Server) -> String {
    match error {
        RemoteError::Offline(_) if server.pin.is_none() => format!(
            "{error}. If the server has a self-signed certificate, give its invite link, which \
                carries the fingerprint"
        ),
        _ => error.to_string(),
    }
}

fn variable(name: &str) -> Option<String> {
    env_var(name)?.into_string().ok()
}
