//! Lệnh `s1post` cho terminal của người dùng: một lối tắt trỏ tới chính chương trình của app, nên cập
//! nhật app là lệnh cũng mới theo.

mod shell;

pub(crate) use shell::search_path;
mod shortcut;

use std::{env, fs, path::PathBuf};

use serde::Serialize;
use ts_rs::TS;

use self::shortcut::{NAME, Owner, Shortcuts};
use crate::{
    ApiError, App,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("commandLine.info", info),
        Route::new("commandLine.install", install),
        Route::new("commandLine.remove", remove),
    ]
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum CommandState {
    /// Chưa cài.
    Absent,
    /// Lệnh của chính bản app này.
    Ready,
    /// Lối tắt tới một bản app khác, hoặc tới chỗ cũ của app.
    Stale,
    /// Một lệnh cùng tên không phải do app đặt.
    Foreign,
}

#[derive(Debug, Serialize, TS)]
struct CommandLineInfo {
    state: CommandState,
    /// Nơi lệnh đang nằm, hoặc sẽ được đặt vào.
    path: String,
    /// Lối tắt đang trỏ tới đâu, khi nó không trỏ tới bản app này.
    target: Option<String>,
    /// Terminal có tìm lệnh ở chỗ này.
    reachable: bool,
    /// Lệnh cần chạy một lần để terminal tìm lệnh ở chỗ này.
    fix: Option<String>,
}

/// `null` khi bản này không có lệnh nào để cài.
async fn info(ctx: Ctx, _: Nothing) -> Result<Option<CommandLineInfo>, ApiError> {
    then_describe(ctx, |_| Ok(())).await
}

async fn install(ctx: Ctx, _: Nothing) -> Result<Option<CommandLineInfo>, ApiError> {
    then_describe(ctx, Shortcuts::install).await
}

async fn remove(ctx: Ctx, _: Nothing) -> Result<Option<CommandLineInfo>, ApiError> {
    then_describe(ctx, Shortcuts::remove).await
}

async fn then_describe(
    ctx: Ctx,
    act: fn(&Shortcuts) -> Result<(), ApiError>,
) -> Result<Option<CommandLineInfo>, ApiError> {
    tokio::task::spawn_blocking(move || {
        let places = ctx.app.bin_dirs().to_vec();
        let Some(program) = ctx.app.program().filter(|_| !places.is_empty()) else {
            return Ok(None);
        };
        let own = own_folder(&ctx.app);
        let mut searched = shell::search_path(ctx.app.shell());
        // App mở từ terminal tích hợp thì thừa hưởng cả thư mục này, còn terminal khác thì không.
        searched.retain(|dir| *dir != own);
        let shortcuts = Shortcuts {
            program: program.clone(),
            places,
            searched,
        };
        act(&shortcuts)?;
        Ok(Some(describe(&shortcuts, &shell::name(ctx.app.shell()))))
    })
    .await?
}

fn describe(shortcuts: &Shortcuts, shell: &str) -> CommandLineInfo {
    let (path, owner) = match shortcuts.found() {
        Some((path, owner)) => (path, Some(owner)),
        None => (shortcuts.best(), None),
    };
    let dir = path.parent().unwrap_or(&path);
    let reachable = shortcuts.is_searched(dir);
    CommandLineInfo {
        fix: (!reachable).then(|| shell::fix(shell, dir)),
        reachable,
        path: path.display().to_string(),
        target: match &owner {
            Some(Owner::OtherApp(target)) => Some(target.display().to_string()),
            _ => None,
        },
        state: match owner {
            None => CommandState::Absent,
            Some(Owner::ThisApp) => CommandState::Ready,
            Some(Owner::OtherApp(_)) => CommandState::Stale,
            Some(Owner::Someone) => CommandState::Foreign,
        },
    }
}

/// Những thư mục hay có sẵn trong `PATH` mà không cần mật khẩu để ghi.
pub fn usual_bin_dirs() -> Vec<PathBuf> {
    let home = env::home_dir().filter(|home| home.is_absolute());
    let own = home.map(|home| [home.join(".local/bin"), home.join("bin")]);
    let shared = ["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from);
    own.into_iter().flatten().chain(shared).collect()
}

fn own_folder(app: &App) -> PathBuf {
    app.data_dir().join("bin")
}

/// Thư mục chỉ có lệnh `s1post` của bản app đang chạy, để terminal tích hợp dùng được lệnh này mà không
/// phải cài.
pub(crate) fn own_tools(app: &App) -> Option<PathBuf> {
    let program = app.program()?;
    let dir = own_folder(app);
    let path = dir.join(NAME);
    let is_there = fs::read_link(&path).is_ok_and(|target| target == *program);
    if !is_there {
        shortcut::link(program, &path).ok()?;
    }
    Some(dir)
}
