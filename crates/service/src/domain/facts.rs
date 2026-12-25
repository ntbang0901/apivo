//! Thông tin về file của một phần tử: nằm ở đâu, sửa lúc nào, do ai.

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
    /// Tính từ thư mục của workspace.
    inside: String,
    /// Byte.
    #[ts(type = "number")]
    size: u64,
    /// Mili giây từ 1970. Ổ đĩa không ghi ngày tạo thì trống.
    #[ts(type = "number | null")]
    created: Option<i64>,
    #[ts(type = "number | null")]
    modified: Option<i64>,
    /// Trống khi file chưa từng được commit, hoặc workspace không nằm trong repo nào.
    git: Option<GitFacts>,
}

async fn facts(ctx: Ctx, params: FileOf) -> Result<ItemFacts, ApiError> {
    let root = ctx.space()?.root.clone();
    let path = ctx
        .files(move |files| Ok(files.get(&params.id)?.path.clone()))
        .await?;
    tokio::task::spawn_blocking(move || {
        // Folder do người dùng tạo bằng tay không có file mô tả, nên hỏi chính thư mục.
        let shown = if path.exists() {
            path.as_path()
        } else {
            path.parent().unwrap_or(&path)
        };
        let meta = std::fs::metadata(shown).map_err(|error| {
            ApiError::refused(format!("không đọc được {}: {error}", shown.display()))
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

/// Mở file bằng trình soạn thảo mà hệ điều hành đang chọn.
async fn edit(ctx: Ctx, params: FileOf) -> Result<(), ApiError> {
    let path = ctx
        .files(move |files| Ok(files.get(&params.id)?.path.clone()))
        .await?;
    if !path.is_file() {
        return Err(ApiError::refused(
            "folder này chưa có file mô tả. Sửa và lưu nó trong app một lần thì file sẽ có",
        ));
    }
    editor(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| ApiError::refused(format!("không mở được trình soạn thảo: {error}")))?;
    Ok(())
}

fn editor(path: &Path) -> Command {
    let (program, first) = match std::env::consts::OS {
        // Đuôi .yaml thường không có app nào nhận; `-t` là trình soạn thảo chữ mặc định.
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
