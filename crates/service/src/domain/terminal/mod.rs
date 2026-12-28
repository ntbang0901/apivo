//! Terminal tích hợp: shell thật của người dùng, chạy trong thư mục workspace.
//!
//! Cửa sổ tự hỏi lấy chữ mới thay vì nghe sự kiện. Nhờ vậy lệnh in nhanh hơn tốc độ vẽ sẽ phải đợi,
//! và tải lại trang thì hỏi lại từ đầu là có đủ.

mod session;

use std::{
    collections::HashMap,
    iter,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use base64::{Engine as _, prelude::BASE64_STANDARD};
use portable_pty::PtySize;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use ts_rs::TS;

use self::session::Session;
use crate::{
    ApiError,
    ctx::Ctx,
    domain::command_line,
    route::{Nothing, Route},
    space::lock,
};

/// Trả lời trống sau chừng này, để không giữ mãi lời hỏi của một trang đã tải lại.
const LONGEST_WAIT: Duration = Duration::from_secs(25);

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("terminal.list", list),
        Route::new("terminal.start", start),
        Route::new("terminal.read", read),
        Route::new("terminal.write", write),
        Route::new("terminal.resize", resize),
        Route::new("terminal.close", close),
    ]
}

/// Terminal tích hợp chạy shell nào.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shell {
    /// Không cho mở terminal. Ai gọi được app cũng chạy được mọi lệnh qua terminal, nên nơi mở app
    /// ra ngoài cửa sổ của nó phải tự quyết định.
    Off,
    /// Shell đăng nhập của người dùng.
    Login,
    Program(PathBuf),
}

/// Các terminal đang mở của mọi workspace, theo thứ tự mở.
#[derive(Default)]
pub(crate) struct Terminals {
    sessions: Mutex<Vec<Arc<Session>>>,
    news: watch::Sender<()>,
}

impl Terminals {
    fn of(&self, workspace: &str) -> Vec<Arc<Session>> {
        let mut sessions = lock(&self.sessions).clone();
        sessions.retain(|session| session.workspace == workspace);
        sessions
    }

    fn find(&self, workspace: &str, id: &str) -> Option<Arc<Session>> {
        let sessions = self.of(workspace);
        sessions.into_iter().find(|session| session.id == id)
    }

    /// Tên có thêm số khi trùng, và giữ nguyên tới lúc đóng dù cái cùng tên đóng trước.
    fn add(&self, mut session: Session) -> Arc<Session> {
        let mut sessions = lock(&self.sessions);
        let is_taken = |name: &str| {
            let mut others = sessions.iter();
            others.any(|other| other.workspace == session.workspace && other.name == name)
        };
        let numbered = (2..).map(|number| format!("{} {number}", session.name));
        let name = iter::once(session.name.clone())
            .chain(numbered)
            .find(|name| !is_taken(name));
        session.name = name.unwrap_or_default();
        let session = Arc::new(session);
        sessions.push(session.clone());
        drop(sessions);
        self.news.send_replace(());
        session
    }

    fn remove(&self, is_closed: impl Fn(&Session) -> bool) {
        lock(&self.sessions).retain(|session| !is_closed(session));
        self.news.send_replace(());
    }

    pub fn close_workspace(&self, workspace: &str) {
        self.remove(|session| session.workspace == workspace);
    }

    fn after(&self, workspace: &str, seen: &HashMap<String, u64>) -> TerminalNews {
        let sessions = self.of(workspace);
        let is_gone = |id: &&String| !sessions.iter().any(|session| session.id == **id);
        TerminalNews {
            gone: seen.keys().filter(is_gone).cloned().collect(),
            parts: sessions
                .iter()
                .filter_map(|session| {
                    let printed = session.read(seen.get(&session.id).copied())?;
                    Some(TerminalPart {
                        id: session.id.clone(),
                        name: session.name.clone(),
                        data: BASE64_STANDARD.encode(printed.bytes),
                        next: printed.next,
                        lost: printed.lost,
                        exit: printed.exit,
                    })
                })
                .collect(),
        }
    }
}

fn session(ctx: &Ctx, id: &str) -> Result<Arc<Session>, ApiError> {
    ctx.app
        .terminals()
        .find(&ctx.space()?.id, id)
        .ok_or_else(|| ApiError::not_found("this terminal is closed"))
}

#[derive(Serialize, TS)]
struct TerminalInfo {
    id: String,
    /// Tên shell, kèm số khi mở nhiều cái giống nhau.
    name: String,
    /// Có lệnh đang chạy, nên chữ gõ vào là gõ cho lệnh đó.
    busy: bool,
}

impl TerminalInfo {
    fn of(session: &Session) -> Self {
        Self {
            id: session.id.clone(),
            name: session.name.clone(),
            busy: session.is_busy(),
        }
    }
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<TerminalInfo>, ApiError> {
    let sessions = ctx.app.terminals().of(&ctx.space()?.id);
    Ok(sessions
        .iter()
        .map(|session| TerminalInfo::of(session))
        .collect())
}

#[derive(Deserialize, TS)]
struct StartTerminal {
    cols: u16,
    rows: u16,
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        cols,
        rows,
        ..PtySize::default()
    }
}

async fn start(ctx: Ctx, params: StartTerminal) -> Result<TerminalInfo, ApiError> {
    let space = ctx.space()?.clone();
    let session = tokio::task::spawn_blocking(move || {
        let terminals = ctx.app.terminals();
        let session = Session::start(
            ctx.app.shell(),
            &space.root,
            space.id.clone(),
            size(params.cols, params.rows),
            terminals.news.clone(),
            command_line::own_tools(&ctx.app),
        )?;
        Ok::<_, ApiError>(terminals.add(session))
    });
    Ok(TerminalInfo::of(&*session.await??))
}

#[derive(Deserialize, TS)]
struct ReadTerminals {
    /// Số `next` nhận được lần trước của từng terminal. Terminal không có ở đây được gửi lại từ đầu.
    seen: HashMap<String, u64>,
}

#[derive(Default, Serialize, TS)]
struct TerminalNews {
    parts: Vec<TerminalPart>,
    /// Các terminal trong `seen` không còn nữa.
    gone: Vec<String>,
}

#[derive(Serialize, TS)]
struct TerminalPart {
    id: String,
    name: String,
    /// Base64, vì một phần có thể dừng giữa một chữ có dấu.
    data: String,
    next: u64,
    /// Đã mất một đoạn ở trước, phải xóa màn hình rồi mới vẽ tiếp.
    lost: bool,
    /// Mã thoát khi shell đã xong.
    exit: Option<u32>,
}

/// Đợi tới khi có gì mới trong các terminal của workspace.
async fn read(ctx: Ctx, params: ReadTerminals) -> Result<TerminalNews, ApiError> {
    let space = ctx.space()?;
    let terminals = ctx.app.terminals();
    let mut news = terminals.news.subscribe();
    let waiting = async {
        loop {
            let found = terminals.after(&space.id, &params.seen);
            let is_empty = found.parts.is_empty() && found.gone.is_empty();
            if !is_empty || news.changed().await.is_err() {
                return found;
            }
        }
    };
    let found = tokio::time::timeout(LONGEST_WAIT, waiting).await;
    Ok(found.unwrap_or_default())
}

#[derive(Deserialize, TS)]
struct WriteTerminal {
    id: String,
    data: String,
}

/// Nơi gọi phải đợi lần gõ trước xong rồi mới gửi lần sau, để chữ không bị đảo thứ tự.
async fn write(ctx: Ctx, params: WriteTerminal) -> Result<(), ApiError> {
    let session = session(&ctx, &params.id)?;
    tokio::task::spawn_blocking(move || session.write(params.data.as_bytes())).await?
}

#[derive(Deserialize, TS)]
struct ResizeTerminal {
    id: String,
    cols: u16,
    rows: u16,
}

async fn resize(ctx: Ctx, params: ResizeTerminal) -> Result<(), ApiError> {
    session(&ctx, &params.id)?.resize(size(params.cols, params.rows))
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct CloseTerminal {
    id: String,
    /// Đóng cả khi có lệnh đang chạy.
    force: Option<bool>,
}

/// `false` khi có lệnh đang chạy và phải hỏi người dùng trước.
async fn close(ctx: Ctx, params: CloseTerminal) -> Result<bool, ApiError> {
    let terminals = ctx.app.terminals();
    let session = terminals.find(&ctx.space()?.id, &params.id);
    let is_busy = session.is_some_and(|session| session.is_busy());
    if is_busy && params.force != Some(true) {
        return Ok(false);
    }
    terminals.remove(|session| session.id == params.id);
    Ok(true)
}
