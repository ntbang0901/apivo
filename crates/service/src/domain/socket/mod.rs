//! Long-lived connections: opened the same way a request is sent, then used to send and receive.

mod life;
pub(crate) mod open;
mod send;
mod session;

use s1post_store::{Doc, WebSocketDoc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, ctx::Ctx, domain::request::Place, domain::request::report::SendReport, route::Route,
};

pub(crate) use session::Sessions;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("socket.connect", connect),
        Route::new("socket.send", send::send),
        Route::new("socket.ping", ping),
        Route::new("socket.disconnect", disconnect),
        Route::new("socket.retry", retry),
        Route::new("socket.sessions", sessions),
    ]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SocketState {
    #[default]
    Connecting,
    Open,
    /// Dropped, waiting to reconnect.
    Waiting,
    Closed,
}

/// The pending reconnect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SocketRetry {
    pub attempt: u32,
    pub of: u32,
    /// When it will connect, Unix milliseconds.
    pub at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SocketEnd {
    /// The user, or the app, disconnected.
    App,
    Server,
    /// The network dropped.
    Lost,
    /// The server sent something invalid.
    Fault,
    TooBig,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SocketClosed {
    pub code: Option<u16>,
    pub reason: String,
    pub by: SocketEnd,
}

/// Pings from the server. They are not message rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
pub struct SocketHeartbeat {
    pub pings: u64,
    /// The latest one, Unix milliseconds.
    pub last: Option<i64>,
}

/// A session as the UI sees it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SocketView {
    pub session: String,
    /// The document used to connect.
    pub doc: WebSocketDoc,
    pub state: SocketState,
    /// The subprotocol the server chose.
    pub protocol: Option<String>,
    /// When connected, Unix milliseconds.
    pub since: Option<i64>,
    /// The address being connected to, with vault secrets masked.
    pub url: Option<String>,
    /// The latest handshake.
    pub report: Option<SendReport>,
    pub retry: Option<SocketRetry>,
    pub closed: Option<SocketClosed>,
    pub heartbeat: SocketHeartbeat,
    /// Increases with each report. Answers and events travel separately and may arrive out of
    /// order: a lower number is older.
    pub step: u64,
}

#[derive(Deserialize, TS)]
struct ConnectSocket {
    /// A name the UI gives.
    session: String,
    doc: Doc,
    place: Place,
}

/// Returns once connected or rejected. An existing connection of this session is closed first,
/// keeping old messages.
async fn connect(ctx: Ctx, params: ConnectSocket) -> Result<SocketView, ApiError> {
    let Doc::WebSocket(doc) = params.doc else {
        return Err(ApiError::invalid("this document is not a WebSocket"));
    };
    life::connect(ctx, params.session, *doc, params.place).await
}

#[derive(Deserialize, TS)]
struct SocketName {
    session: String,
}

async fn ping(ctx: Ctx, params: SocketName) -> Result<(), ApiError> {
    ctx.space()?.sockets.open(&params.session)?.ping().await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct DisconnectSocket {
    session: String,
    /// Close code, 1000 by default.
    code: Option<u16>,
    reason: Option<String>,
    /// Also drop the session and its messages.
    forget: Option<bool>,
}

/// Stops connecting when connecting or waiting to reconnect.
async fn disconnect(ctx: Ctx, params: DisconnectSocket) -> Result<(), ApiError> {
    let space = ctx.space()?;
    let forget = params.forget.unwrap_or_default();
    let Some(session) = space.sockets.get(&params.session) else {
        return Ok(());
    };
    let code = params.code.unwrap_or(1000);
    session
        .stop(code, params.reason.unwrap_or_default())
        .await?;
    if forget {
        space.sockets.forget(&session);
        space.logs.remove(&params.session);
        // On app shutdown wait for the goodbye to reach the network.
        session.stopped().await;
    }
    Ok(())
}

/// If waiting, reconnect now.
async fn retry(ctx: Ctx, params: SocketName) -> Result<(), ApiError> {
    if let Some(session) = ctx.space()?.sockets.get(&params.session) {
        session.retry_now();
    }
    Ok(())
}

#[derive(Deserialize, TS)]
struct NoParams {}

/// Every session, so a reloaded window sees what is open.
async fn sessions(ctx: Ctx, _: NoParams) -> Result<Vec<SocketView>, ApiError> {
    Ok(ctx.space()?.sockets.views())
}
