//! The `apivo` command for the user's terminal: a link to the app's own program, so updating the
//! app updates the command.

mod shell;

pub(crate) use shell::search_path;
mod shortcut;

use std::{env, fs, path::PathBuf};

use apivo_core::OLD_NAME;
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
    /// Not installed.
    Absent,
    /// The command of this app.
    Ready,
    /// A link to another copy of the app, or to where it used to be.
    Stale,
    /// A command of the same name that the app did not install.
    Foreign,
}

#[derive(Debug, Serialize, TS)]
struct CommandLineInfo {
    state: CommandState,
    /// Where the command is, or will be put.
    path: String,
    /// Where the link points, when not at this app.
    target: Option<String>,
    /// The terminal searches this place.
    reachable: bool,
    /// A command to run once so the terminal searches this place.
    fix: Option<String>,
}

/// `null` when this build has no command to install.
async fn info(ctx: Ctx, _: Nothing) -> Result<Option<CommandLineInfo>, ApiError> {
    then_describe(ctx, |_| Ok(())).await
}

async fn install(ctx: Ctx, _: Nothing) -> Result<Option<CommandLineInfo>, ApiError> {
    then_describe(ctx, Shortcuts::install).await
}

async fn remove(ctx: Ctx, _: Nothing) -> Result<Option<CommandLineInfo>, ApiError> {
    then_describe(ctx, Shortcuts::remove).await
}

/// Whether the terminal finds this app's command by its short name. `None` when this build ships
/// no command.
pub(crate) async fn is_installed(ctx: Ctx) -> Result<Option<bool>, ApiError> {
    let found = then_describe(ctx, |_| Ok(())).await?;
    Ok(found.map(|info| matches!(info.state, CommandState::Ready) && info.reachable))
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
        // An app started from the integrated terminal inherits this directory; other terminals do
        // not.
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

/// Run by the app as it starts, after an update may have renamed its program.
pub(crate) fn follow_rename(app: &App) {
    let Some(program) = app.program() else {
        return;
    };
    let shortcuts = Shortcuts {
        program: program.clone(),
        places: app.bin_dirs().to_vec(),
        searched: vec![],
    };
    if let Err(error) = shortcuts.follow_rename() {
        app.diary().note(&format!(
            "command line: {}",
            crate::diary::scrub(&error.to_string())
        ));
    }
}

/// Directories often in `PATH` and writable without a password.
pub fn usual_bin_dirs() -> Vec<PathBuf> {
    let home = env::home_dir().filter(|home| home.is_absolute());
    let own = home.map(|home| [home.join(".local/bin"), home.join("bin")]);
    let shared = ["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from);
    own.into_iter().flatten().chain(shared).collect()
}

fn own_folder(app: &App) -> PathBuf {
    app.data_dir().join("bin")
}

/// A directory holding only the running app's `apivo`, so the integrated terminal can use it
/// without installing.
pub(crate) fn own_tools(app: &App) -> Option<PathBuf> {
    let program = app.program()?;
    let dir = own_folder(app);
    // The earlier name too: it is in the history of this terminal and in scripts run there.
    for name in [NAME, OLD_NAME] {
        let path = dir.join(name);
        let is_there = fs::read_link(&path).is_ok_and(|target| target == *program);
        if !is_there {
            shortcut::link(program, &path).ok()?;
        }
    }
    Some(dir)
}
