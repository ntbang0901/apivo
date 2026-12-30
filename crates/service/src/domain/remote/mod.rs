//! Self-hosted servers this machine knows, and sessions on them.

mod account;
mod audit;
mod backup;
mod browser;
mod connect;
mod keys;
mod password;
mod security;
mod services;
mod team;
mod upkeep;

use apivo_core::APP_NAME;
use apivo_local::{RemoteRow, SessionRow, now};
use apivo_remote::{Remote, RemoteError, Server, Token, address, invite};
use apivo_wire::{ClientKind, Login, SignedIn};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) use browser::Slot as BrowserSlot;
pub(crate) use connect::{CLIENT, Clients, connect, failure};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.list", list),
        Route::new("remote.peek", peek),
        Route::new("remote.signIn", sign_in),
        Route::new("remote.signOut", sign_out),
        Route::new("remote.forget", forget),
        Route::new("remote.workspaces", workspaces),
    ]
    .into_iter()
    .chain(password::routes())
    .chain(account::routes())
    .chain(team::routes())
    .chain(audit::routes())
    .chain(keys::routes())
    .chain(security::routes())
    .chain(browser::routes())
    .chain(services::routes())
    .chain(upkeep::routes())
    .chain(backup::routes())
    .collect()
}

/// One part of a path or a query.
fn encode(part: &str) -> String {
    url::form_urlencoded::byte_serialize(part.as_bytes()).collect()
}

/// Who is signed in to a server.
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    pub id: String,
    pub login: String,
    pub name: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ServerView {
    id: String,
    name: String,
    address: String,
    /// The pinned certificate fingerprint as hex, to sign in again without an invite link.
    pin: Option<String>,
    /// `null` when signed out.
    account: Option<Account>,
    /// Names of workspaces on this machine connected to the server.
    workspaces: Vec<String>,
}

fn view(ctx: &Ctx, row: RemoteRow) -> Result<ServerView, ApiError> {
    let sessions = ctx.db().sessions(CLIENT)?;
    let account = sessions
        .into_iter()
        .find(|session| session.remote == row.id);
    Ok(ServerView {
        pin: row.pin.as_deref().map(hex),
        account: account.map(|session| Account {
            id: session.account,
            login: session.login,
            name: session.name,
        }),
        workspaces: linked_names(ctx, &row.id)?,
        id: row.id,
        name: row.name,
        address: row.address,
    })
}

/// Names of workspaces on this machine connected to server `remote`.
fn linked_names(ctx: &Ctx, remote: &str) -> Result<Vec<String>, ApiError> {
    let links = ctx.db().sync_links()?;
    let known = ctx.db().workspaces()?;
    Ok((links.iter().filter(|link| link.remote == remote))
        .filter_map(|link| known.iter().find(|one| one.id == link.workspace))
        .map(|one| one.name.clone())
        .collect())
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<ServerView>, ApiError> {
    let rows = ctx.db().remotes()?;
    rows.into_iter().map(|row| view(&ctx, row)).collect()
}

#[derive(Deserialize, TS)]
struct Peek {
    /// Invite link or a typed address.
    text: String,
}

/// Which server this address is, before typing a password into it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct Peeked {
    /// The ID the server gave. Pass it back to `remote.signIn`.
    server: String,
    address: String,
    /// Fingerprint to pin, as hex. `null` when the operating system trusts the certificate.
    pin: Option<String>,
    /// A fingerprint just seen that no invite link confirms: the user must compare.
    unconfirmed: bool,
    /// This server name was added before.
    known: Option<String>,
    /// Set when this place claims to be a known server without any proof.
    moved: Option<MovedServer>,
    /// The person can sign in on the server's own page: it offers that, and the certificate is one
    /// the browser accepts too.
    browser: bool,
}

/// Signing in moves workspaces connected to the old server to this address.
#[derive(Serialize, TS)]
struct MovedServer {
    /// The remembered address of that server.
    from: String,
    workspaces: Vec<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    let bytes: Vec<u8> = (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect::<Option<_>>()?;
    bytes.try_into().ok()
}

fn parse(text: &str) -> Result<Server, ApiError> {
    let scheme = text
        .trim()
        .split_once("://")
        .map_or("", |(scheme, _)| scheme);
    if apivo_core::is_link_scheme(scheme) {
        return invite(text).ok_or_else(|| {
            ApiError::invalid(
                "the invite link cannot be read. Copy the whole line from the server owner again",
            )
        });
    }
    let address = address(text).ok_or_else(|| {
        ApiError::invalid(
            "the address must start with https://, for example https://192.168.1.10:8443",
        )
    })?;
    Ok(Server { address, pin: None })
}

async fn peek(ctx: Ctx, params: Peek) -> Result<Peeked, ApiError> {
    let mut server = parse(&params.text)?;
    let client = ctx.app.sync().client(&ctx.app)?;
    let ask = |server: Server| Remote::new(client.clone(), server, None);
    let mut unconfirmed = false;
    let hello = match ask(server.clone()).hello().await {
        // A self-signed certificate and an address without a fingerprint: ask with a wrong
        // fingerprint to learn the real one; no byte is sent.
        Err(RemoteError::Offline(reason)) if server.pin.is_none() => {
            let probe = Server {
                pin: Some([0; 32]),
                ..server.clone()
            };
            let Err(RemoteError::WrongServer { seen: Some(seen) }) = ask(probe).hello().await
            else {
                return Err(failure(RemoteError::Offline(reason)));
            };
            server.pin = Some(seen);
            unconfirmed = true;
            ask(server.clone()).hello().await.map_err(failure)?
        }
        hello => hello.map_err(failure)?,
    };
    let known = ctx.db().remotes()?;
    let known = known.into_iter().find(|row| row.id == hello.server);
    let address = server.address.to_string();
    let moved = match &known {
        Some(old) if !is_same_place(old, &address, server.pin) => Some(MovedServer {
            from: old.address.clone(),
            workspaces: linked_names(&ctx, &old.id)?,
        }),
        _ => None,
    };
    Ok(Peeked {
        browser: server.pin.is_none() && hello.sign_in.iter().any(|way| way == "browser"),
        server: hello.server,
        address,
        pin: server.pin.map(|pin| hex(&pin)),
        unconfirmed,
        known: known.map(|row| row.name),
        moved,
    })
}

/// Anyone who asks gets the server ID, so it proves nothing. Only the same fingerprint, or the same
/// address with a system-trusted certificate, makes it surely the old place.
fn is_same_place(old: &RemoteRow, address: &str, pin: Option<[u8; 32]>) -> bool {
    match (&old.pin, pin) {
        (Some(old), Some(new)) => *old == new,
        (None, None) => old.address == address,
        _ => false,
    }
}

#[derive(Deserialize, TS)]
struct SignIn {
    /// The server ID the user was shown, from `remote.peek` or `remote.list`.
    server: String,
    address: String,
    pin: Option<String>,
    login: String,
    password: String,
    /// Keeps the sign-in on this machine.
    stay: bool,
    /// From the authenticator app, or a recovery code, when the server asks for one.
    #[serde(default)]
    #[ts(optional)]
    code: Option<String>,
}

/// The server at the address the user was shown, before anything secret is sent to it.
async fn reach(
    ctx: &Ctx,
    id: &str,
    address: &str,
    pin: Option<&str>,
) -> Result<(Remote, Server), ApiError> {
    let mut server = parse(address)?;
    server.pin = match pin {
        Some(pin) => {
            Some(unhex(pin).ok_or_else(|| ApiError::invalid("the fingerprint is not valid"))?)
        }
        None => None,
    };
    let client = ctx.app.sync().client(&ctx.app)?;
    let remote = Remote::new(client, server.clone(), None);
    let hello = remote.hello().await.map_err(failure)?;
    // The ID decides which workspaces move to this address. One that turned into another ID since
    // the user looked would take them over without the warning.
    if hello.server != id {
        return Err(ApiError::refused(
            "this address now answers as another server. Connect to it again as a new server",
        ));
    }
    Ok((remote, server))
}

async fn sign_in(ctx: Ctx, params: SignIn) -> Result<ServerView, ApiError> {
    let pin = params.pin.as_deref();
    let (remote, server) = reach(&ctx, &params.server, &params.address, pin).await?;
    let login = Login {
        login: params.login.trim().to_owned(),
        password: params.password,
        client: ClientKind::App,
        name: format!("{APP_NAME} ({})", std::env::consts::OS),
        stay: params.stay,
        code: params.code,
    };
    let signed = remote.login(&login).await.map_err(|error| match error {
        // Said in the app's own words, since the server speaks of a key.
        RemoteError::NoKey(_) => failure(RemoteError::NoKey("wrong username or password".into())),
        error => failure(error),
    })?;
    keep(&ctx, params.server, &server, signed, login.login)
}

/// Saves a sign-in that just worked and tells the rest of the app.
fn keep(
    ctx: &Ctx,
    id: String,
    server: &Server,
    signed: SignedIn,
    login: String,
) -> Result<ServerView, ApiError> {
    if signed.server != id {
        return Err(failure(RemoteError::Broken));
    }
    let pin = server.pin.map(|pin| pin.to_vec());
    let row = RemoteRow {
        id,
        address: server.address.to_string(),
        pin,
        name: server.address.host_str().unwrap_or_default().to_owned(),
    };
    let old = ctx.db().remotes()?.into_iter().find(|old| old.id == row.id);
    // When a server changes address or certificate the old key must not travel there on its own.
    if old.is_some_and(|old| old.address != row.address || old.pin != row.pin) {
        for session in ctx.db().sessions(CLIENT)? {
            if session.remote == row.id {
                ctx.db().remove_session(&row.id, &session.account, CLIENT)?;
            }
        }
    }
    ctx.db().save_remote(&row)?;
    for session in ctx.db().sessions(CLIENT)? {
        if session.remote == row.id && session.account != signed.me.account.id {
            ctx.db().remove_session(&row.id, &session.account, CLIENT)?;
        }
    }
    let session = SessionRow {
        remote: row.id.clone(),
        account: signed.me.account.id.clone(),
        client: CLIENT.into(),
        login,
        name: signed.me.account.name.clone(),
        at: now(),
    };
    let token = Token::new(signed.token);
    ctx.db()
        .save_session(ctx.app.key()?, &session, token.reveal())?;
    ctx.app.emit(None, AppEvent::RemotesChanged);
    ctx.app.sync().server_changed(&ctx.app, &row.id);
    view(ctx, row)
}

#[derive(Deserialize, TS)]
struct ServerId {
    server: String,
}

async fn sign_out(ctx: Ctx, params: ServerId) -> Result<(), ApiError> {
    backup::sign_out(&ctx.app, &params.server).await?;
    // Without network you can still sign out on this machine.
    if let Ok((remote, _)) = connect(&ctx.app, &params.server) {
        let _ = remote.logout().await;
    }
    for session in ctx.db().sessions(CLIENT)? {
        if session.remote == params.server {
            ctx.db()
                .remove_session(&params.server, &session.account, CLIENT)?;
        }
    }
    ctx.app.emit(None, AppEvent::RemotesChanged);
    ctx.app.sync().server_changed(&ctx.app, &params.server);
    Ok(())
}

async fn forget(ctx: Ctx, params: ServerId) -> Result<(), ApiError> {
    sign_out(
        ctx.clone(),
        ServerId {
            server: params.server.clone(),
        },
    )
    .await?;
    for link in ctx.db().sync_links()? {
        if link.remote == params.server {
            ctx.app.sync().unlink(&ctx.app, &link.workspace).await?;
        }
    }
    ctx.db().remove_remote(&params.server)?;
    ctx.app.emit(None, AppEvent::RemotesChanged);
    Ok(())
}

/// A workspace on the server.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct RemoteSpace {
    id: String,
    /// `null` when only some items in it can be seen.
    name: Option<String>,
    #[ts(type = "number")]
    items: i64,
    can_edit: bool,
    /// May give and take roles on it.
    can_share: bool,
    /// The open workspace is connected to it, so its collections are the ones on screen.
    here: bool,
}

async fn workspaces(ctx: Ctx, params: ServerId) -> Result<Vec<RemoteSpace>, ApiError> {
    let (remote, _) = connect(&ctx.app, &params.server)?;
    let found = remote.workspaces().await.map_err(failure)?;
    let open = ctx.space().ok().map(|space| space.id.clone());
    let here = ctx.db().sync_links()?.into_iter().find(|link| {
        link.remote == params.server && open.as_deref() == Some(link.workspace.as_str())
    });
    Ok(found
        .into_iter()
        .map(|space| RemoteSpace {
            here: here
                .as_ref()
                .is_some_and(|link| link.remote_workspace == space.id),
            can_edit: space.can.iter().any(|act| act == "edit"),
            can_share: space.can.iter().any(|act| act == "members"),
            id: space.id,
            name: space.name,
            items: space.items,
        })
        .collect())
}
