//! Khung sửa file thô: đọc, soát trong lúc gõ và lưu nguyên tử một file văn bản trong workspace.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Component, Path, PathBuf},
};

use s1post_store::{Finding, FindingCode, kind_of, lint_text, write_atomically};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, ErrorCode,
    ctx::Ctx,
    route::{Nothing, Route},
};

/// File lớn hơn thế này không phải thứ người ta sửa tay, và khung soạn sẽ chậm.
const LIMIT: u64 = 2 * 1024 * 1024;
/// Workspace có thể nằm chung với cả một dự án, nên danh sách file khác phải có chặn.
const MOST: usize = 300;
const DEEPEST: usize = 4;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("file.list", list),
        Route::new("file.locate", locate),
        Route::new("file.read", read),
        Route::new("file.check", check),
        Route::new("file.save", save),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct FileText {
    path: String,
    text: String,
    /// Đưa lại khi lưu, để không ghi đè lên bản mà chỗ khác vừa sửa.
    revision: String,
}

#[derive(Deserialize, TS)]
struct FilePath {
    path: String,
}

fn revision(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// File `.env` là chỗ người ta để khóa bí mật, nên app không hiện nội dung của nó.
pub(crate) fn is_env(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.to_lowercase().starts_with(".env")
}

/// File có thật nằm trong workspace, đã đi hết mọi symlink.
fn inside(root: &Path, path: &str) -> Result<PathBuf, ApiError> {
    let wrong = || ApiError::refused(format!("không mở được {path} từ đây"));
    let plain = Path::new(path).components().all(|part| match part {
        Component::Normal(name) => {
            let name = name.to_string_lossy();
            !name.eq_ignore_ascii_case(".git") && !is_env(&name)
        }
        _ => false,
    });
    if !plain {
        return Err(wrong());
    }
    let full = root
        .join(path)
        .canonicalize()
        .map_err(|_| ApiError::not_found(format!("không còn file {path}")))?;
    let root = root.canonicalize().map_err(|_| wrong())?;
    // Symlink có thể trỏ ra ngoài, hay trỏ vào chính những chỗ vừa chặn ở trên.
    let real = full.strip_prefix(&root).map_err(|_| wrong())?;
    let hidden = real.iter().any(|name| {
        let name = name.to_string_lossy();
        name.eq_ignore_ascii_case(".git") || is_env(&name)
    });
    if hidden || !full.is_file() {
        return Err(wrong());
    }
    Ok(full)
}

fn text_of(full: &Path, path: &str) -> Result<String, ApiError> {
    let size = fs::metadata(full).map_or(0, |metadata| metadata.len());
    if size > LIMIT {
        return Err(ApiError::refused(format!(
            "{path} lớn hơn 2 MB, hãy mở bằng trình soạn thảo khác"
        )));
    }
    let bytes = fs::read(full).map_err(|error| ApiError::refused(error.to_string()))?;
    String::from_utf8(bytes)
        .map_err(|_| ApiError::refused(format!("{path} không phải file văn bản UTF-8")))
}

async fn read(ctx: Ctx, params: FilePath) -> Result<FileText, ApiError> {
    ctx.blocking(move |ctx| {
        let full = inside(&ctx.space()?.root, &params.path)?;
        let text = text_of(&full, &params.path)?;
        Ok(FileText {
            revision: revision(text.as_bytes()),
            path: params.path,
            text,
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct CheckFile {
    path: String,
    text: String,
}

async fn check(ctx: Ctx, params: CheckFile) -> Result<Vec<Finding>, ApiError> {
    ctx.blocking(move |_| Ok(lint_text(&params.path, &params.text)))
        .await
}

#[derive(Deserialize, TS)]
struct SaveFile {
    path: String,
    text: String,
    revision: String,
}

#[derive(Serialize, TS)]
struct SavedFile {
    revision: String,
}

/// Câu báo về biến bí mật mà bản mới ghi giá trị vào file còn bản cũ thì không.
fn leaked(path: &str, old: &str, new: &str) -> Option<String> {
    let secrets = |text: &str| {
        lint_text(path, text)
            .into_iter()
            .filter(|found| found.code == FindingCode::SecretInFile)
            .map(|found| found.message)
            .collect::<Vec<_>>()
    };
    let before = secrets(old);
    secrets(new).into_iter().find(|one| !before.contains(one))
}

async fn save(ctx: Ctx, params: SaveFile) -> Result<SavedFile, ApiError> {
    let space = ctx.space()?.clone();
    // Giữ file trong lúc so và ghi, để app không lưu chen vào giữa.
    let checked = ctx.clone();
    let (full, text) = checked
        .blocking(move |_| {
            let full = inside(&space.root, &params.path)?;
            let old = text_of(&full, &params.path)?;
            if revision(old.as_bytes()) != params.revision {
                return Err(ApiError::new(
                    ErrorCode::Conflict,
                    "file đã đổi trên đĩa từ lúc mở",
                ));
            }
            let windows = old.contains("\r\n") && !params.text.contains('\r');
            let text = if windows {
                params.text.replace('\n', "\r\n")
            } else {
                params.text
            };
            if let Some(message) = leaked(&params.path, &old, &text) {
                return Err(ApiError::refused(format!("chưa lưu: {message}")));
            }
            Ok((full, text))
        })
        .await?;
    let revision = revision(text.as_bytes());
    ctx.files(move |files| {
        write_atomically(&full, &text)?;
        files.reload()?;
        files.reload_manifest()?;
        Ok(())
    })
    .await?;
    Ok(SavedFile { revision })
}

#[derive(Deserialize, TS)]
struct LocateFile {
    id: String,
}

#[derive(Serialize, TS)]
struct LocatedFile {
    path: String,
}

async fn locate(ctx: Ctx, params: LocateFile) -> Result<LocatedFile, ApiError> {
    let root = ctx.space()?.root.clone();
    ctx.files(move |files| {
        let entry = files.get(&params.id)?;
        let path = entry.path.strip_prefix(&root).unwrap_or(&entry.path);
        Ok(LocatedFile {
            path: path.to_string_lossy().replace('\\', "/"),
        })
    })
    .await
}

/// Những file văn bản khác trong thư mục workspace: `.gitignore`, dữ liệu CSV, file đính kèm.
async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<String>, ApiError> {
    ctx.blocking(|ctx| {
        let mut found = vec![];
        others(&ctx.space()?.root, "", 0, &mut found);
        found.sort();
        Ok(found)
    })
    .await
}

fn others(root: &Path, dir: &str, depth: usize, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root.join(dir)) else {
        return;
    };
    let mut names: Vec<(bool, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let kind = entry.file_type().ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            (!kind.is_symlink()).then_some((kind.is_dir(), name))
        })
        .collect();
    names.sort();
    for (is_dir, name) in names {
        if found.len() >= MOST {
            return;
        }
        let path = if dir.is_empty() {
            name.clone()
        } else {
            format!("{dir}/{name}")
        };
        if is_dir {
            let skipped =
                name.starts_with('.') || matches!(name.as_str(), "node_modules" | "target");
            if !skipped && depth < DEEPEST {
                others(root, &path, depth + 1, found);
            }
        } else if !is_env(&name)
            && name != ".DS_Store"
            && path != "s1post.yaml"
            && kind_of(&path).is_none()
        {
            found.push(path);
        }
    }
}
