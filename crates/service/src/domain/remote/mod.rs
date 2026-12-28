//! Server tự dựng mà máy này biết, và phiên đăng nhập vào chúng.

mod connect;

use s1post_core::APP_NAME;
use s1post_local::{RemoteRow, SessionRow, now};
use s1post_remote::{Remote, RemoteError, Server, Token, address, invite};
use s1post_wire::{ClientKind, Login};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
};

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
}

/// Người đang đăng nhập vào một server.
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
    /// Vân tay chứng chỉ đang ghim, dạng hex, để đăng nhập lại không cần link mời.
    pin: Option<String>,
    /// `null` khi đã đăng xuất.
    account: Option<Account>,
    /// Tên những workspace trên máy này đang nối với server.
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

/// Tên những workspace trên máy này đang nối với server `remote`.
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
    /// Link mời hoặc địa chỉ gõ tay.
    text: String,
}

/// Địa chỉ này là server nào, trước khi gõ mật khẩu vào.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct Peeked {
    address: String,
    /// Vân tay để ghim, dạng hex. `null` khi chứng chỉ được hệ điều hành tin.
    pin: Option<String>,
    /// Vân tay vừa thấy mà không link mời nào xác nhận: người dùng phải tự so.
    unconfirmed: bool,
    /// Tên server này đã được thêm từ trước.
    known: Option<String>,
    /// Có khi nơi này tự xưng là một server đã biết mà không có gì chứng minh.
    moved: Option<MovedServer>,
}

/// Đăng nhập là những workspace đang nối với server cũ chuyển sang nói chuyện với địa chỉ này.
#[derive(Serialize, TS)]
struct MovedServer {
    /// Địa chỉ đang nhớ của server đó.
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
    if text.trim().starts_with("s1post://") {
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
        // Chứng chỉ tự ký mà địa chỉ không kèm vân tay: hỏi với một vân tay sai để biết vân tay thật,
        // không byte nào được gửi đi.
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
        address,
        pin: server.pin.map(|pin| hex(&pin)),
        unconfirmed,
        known: known.map(|row| row.name),
        moved,
    })
}

/// Mã server là thứ ai hỏi cũng được trả lời, nên không chứng minh gì. Cùng vân tay, hoặc cùng địa
/// chỉ với chứng chỉ mà hệ điều hành tin, thì mới chắc là nơi cũ.
fn is_same_place(old: &RemoteRow, address: &str, pin: Option<[u8; 32]>) -> bool {
    match (&old.pin, pin) {
        (Some(old), Some(new)) => *old == new,
        (None, None) => old.address == address,
        _ => false,
    }
}

#[derive(Deserialize, TS)]
struct SignIn {
    address: String,
    pin: Option<String>,
    login: String,
    password: String,
    /// Giữ đăng nhập trên máy này.
    stay: bool,
}

async fn sign_in(ctx: Ctx, params: SignIn) -> Result<ServerView, ApiError> {
    let mut server = parse(&params.address)?;
    server.pin = match &params.pin {
        Some(pin) => {
            Some(unhex(pin).ok_or_else(|| ApiError::invalid("the fingerprint is not valid"))?)
        }
        None => None,
    };
    let client = ctx.app.sync().client(&ctx.app)?;
    let remote = Remote::new(client, server.clone(), None);
    let hello = remote.hello().await.map_err(failure)?;
    let login = Login {
        login: params.login.trim().to_owned(),
        password: params.password,
        client: ClientKind::App,
        name: format!("{APP_NAME} ({})", std::env::consts::OS),
        stay: params.stay,
        code: None,
    };
    let signed = remote.login(&login).await.map_err(|error| match error {
        // Câu của server là tiếng Việt, còn lời lỗi của app là tiếng Anh.
        RemoteError::NoKey(_) => failure(RemoteError::NoKey("wrong username or password".into())),
        error => failure(error),
    })?;
    if signed.server != hello.server {
        return Err(failure(RemoteError::Broken));
    }
    let pin = server.pin.map(|pin| pin.to_vec());
    let row = RemoteRow {
        id: hello.server,
        address: server.address.to_string(),
        pin,
        name: server.address.host_str().unwrap_or_default().to_owned(),
    };
    let old = ctx.db().remotes()?.into_iter().find(|old| old.id == row.id);
    // Server đổi địa chỉ hay chứng chỉ thì khóa cũ không được tự đi tới chỗ mới.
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
        login: login.login,
        name: signed.me.account.name.clone(),
        at: now(),
    };
    let token = Token::new(signed.token);
    ctx.db()
        .save_session(ctx.app.key()?, &session, token.reveal())?;
    ctx.app.emit(None, AppEvent::RemotesChanged);
    ctx.app.sync().server_changed(&ctx.app, &row.id);
    view(&ctx, row)
}

#[derive(Deserialize, TS)]
struct ServerId {
    server: String,
}

async fn sign_out(ctx: Ctx, params: ServerId) -> Result<(), ApiError> {
    // Mất mạng thì vẫn đăng xuất được ở máy này.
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

/// Một workspace trên server.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct RemoteSpace {
    id: String,
    /// `null` khi chỉ được xem vài phần tử trong đó.
    name: Option<String>,
    #[ts(type = "number")]
    items: i64,
    can_edit: bool,
}

async fn workspaces(ctx: Ctx, params: ServerId) -> Result<Vec<RemoteSpace>, ApiError> {
    let (remote, _) = connect(&ctx.app, &params.server)?;
    let found = remote.workspaces().await.map_err(failure)?;
    Ok(found
        .into_iter()
        .map(|space| RemoteSpace {
            id: space.id,
            name: space.name,
            items: space.items,
            can_edit: space.can.iter().any(|act| act == "edit"),
        })
        .collect())
}
