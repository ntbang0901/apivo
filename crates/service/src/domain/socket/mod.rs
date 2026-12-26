//! Kết nối giữ lâu: mở bằng đúng đường gửi của request, rồi gửi và nhận tin trên đó.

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
    /// Đứt rồi, đang đợi tới lúc nối lại.
    Waiting,
    Closed,
}

/// Lần nối lại đang đợi.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SocketRetry {
    pub attempt: u32,
    pub of: u32,
    /// Lúc sẽ nối, mili giây từ 1970.
    pub at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SocketEnd {
    /// Người dùng, hay chính app, ngắt.
    App,
    Server,
    /// Mạng đứt.
    Lost,
    /// Server gửi thứ sai chuẩn.
    Fault,
    TooBig,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SocketClosed {
    pub code: Option<u16>,
    pub reason: String,
    pub by: SocketEnd,
}

/// Ping server gửi tới. Chúng không thành dòng tin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
pub struct SocketHeartbeat {
    pub pings: u64,
    /// Lần gần nhất, mili giây từ 1970.
    pub last: Option<i64>,
}

/// Một phiên như giao diện thấy.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SocketView {
    pub session: String,
    /// Tài liệu đã dùng để nối.
    pub doc: WebSocketDoc,
    pub state: SocketState,
    /// Subprotocol server chọn.
    pub protocol: Option<String>,
    /// Lúc nối được, mili giây từ 1970.
    pub since: Option<i64>,
    /// Địa chỉ đang nối, đã che bí mật lấy từ két.
    pub url: Option<String>,
    /// Lần bắt tay gần nhất.
    pub report: Option<SendReport>,
    pub retry: Option<SocketRetry>,
    pub closed: Option<SocketClosed>,
    pub heartbeat: SocketHeartbeat,
    /// Tăng dần theo mỗi lần báo. Câu trả lời và sự kiện đi hai đường nên có thể tới lệch thứ tự: bản
    /// mang số nhỏ hơn là bản cũ.
    pub step: u64,
}

#[derive(Deserialize, TS)]
struct ConnectSocket {
    /// Tên do giao diện đặt.
    session: String,
    doc: Doc,
    place: Place,
}

/// Trả về khi đã nối được hoặc bị từ chối. Đang nối phiên này thì ngắt trước, tin cũ còn nguyên.
async fn connect(ctx: Ctx, params: ConnectSocket) -> Result<SocketView, ApiError> {
    let Doc::WebSocket(doc) = params.doc else {
        return Err(ApiError::invalid("tài liệu này không phải WebSocket"));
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
    /// Mã đóng, mặc định 1000.
    code: Option<u16>,
    reason: Option<String>,
    /// Bỏ luôn phiên và các tin của nó.
    forget: Option<bool>,
}

/// Đang nối dở hay đang đợi nối lại thì thôi nối.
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
        // App đang tắt thì phải đợi lời chào ra tới mạng.
        session.stopped().await;
    }
    Ok(())
}

/// Đang đợi thì nối lại ngay.
async fn retry(ctx: Ctx, params: SocketName) -> Result<(), ApiError> {
    if let Some(session) = ctx.space()?.sockets.get(&params.session) {
        session.retry_now();
    }
    Ok(())
}

#[derive(Deserialize, TS)]
struct NoParams {}

/// Mọi phiên, để cửa sổ vừa tải lại thấy lại những gì đang mở.
async fn sessions(ctx: Ctx, _: NoParams) -> Result<Vec<SocketView>, ApiError> {
    Ok(ctx.space()?.sockets.views())
}
