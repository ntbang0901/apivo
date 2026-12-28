//! Facts about an item's file: where it is, when and by whom it changed.

mod log;

use std::{
    path::Path,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};
use log::GitFacts;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("item.facts", facts),
        Route::new("item.edit", edit),
    ]
}

#[derive(Deserialize, TS)]
struct FileOf {
    id: String,
}

#[derive(Serialize, TS)]
struct ItemFacts {
    path: String,
    /// Relative to the workspace directory.
    inside: String,
    /// Byte.
    #[ts(type = "number")]
    size: u64,
    /// Unix milliseconds. Empty when the disk records no creation time.
    #[ts(type = "number | null")]
    created: Option<i64>,
    #[ts(type = "number | null")]
    modified: Option<i64>,
    git: GitFacts,
}

async fn facts(ctx: Ctx, params: FileOf) -> Result<ItemFacts, ApiError> {
    let root = ctx.space()?.root.clone();
    let path = ctx
        .files(move |files| Ok(files.get(&params.id)?.path.clone()))
        .await?;
    tokio::task::spawn_blocking(move || {
        // A folder made by hand has no description file, so ask the directory itself.
        let shown = if path.exists() {
            path.as_path()
        } else {
            path.parent().unwrap_or(&path)
        };
        let meta = std::fs::metadata(shown).map_err(|error| {
            ApiError::refused(format!("could not read {}: {error}", shown.display()))
        })?;
        Ok(ItemFacts {
            path: shown.display().to_string(),
            inside: shown
                .strip_prefix(&root)
                .unwrap_or(shown)
                .display()
                .to_string(),
            size: meta.len(),
            created: meta.created().ok().and_then(millis),
            modified: meta.modified().ok().and_then(millis),
            git: log::read(shown),
        })
    })
    .await?
}

fn millis(time: SystemTime) -> Option<i64> {
    let past = time.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(past.as_millis()).ok()
}

/// Opens the file in the operating system's chosen editor.
async fn edit(ctx: Ctx, params: FileOf) -> Result<(), ApiError> {
    let path = ctx
        .files(move |files| Ok(files.get(&params.id)?.path.clone()))
        .await?;
    if !path.is_file() {
        return Err(ApiError::refused(
            "this folder has no description file yet. Edit and save it in the app once to create it",
        ));
    }
    editor(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| ApiError::refused(format!("could not open the editor: {error}")))?;
    Ok(())
}

fn editor(path: &Path) -> Command {
    let (program, first) = match std::env::consts::OS {
        // Often no app claims .yaml; `-t` is the default text editor.
        "macos" => ("/usr/bin/open", Some("-t")),
        "windows" => ("explorer.exe", None),
        _ => ("xdg-open", None),
    };
    let mut command = Command::new(program);
    command.args(first).arg(path);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_one_argument_even_with_spaces_and_dashes() {
        let command = editor(Path::new("/kho/-n Tạo đơn; rm.yaml"));
        let last = command.get_args().last().unwrap();
        assert_eq!(last, "/kho/-n Tạo đơn; rm.yaml");
    }
}
