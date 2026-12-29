//! The raw file editor: read, check while typing and atomically save a text file of the workspace.

mod create;

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Component, Path, PathBuf},
};

use apivo_store::{Finding, FindingCode, Workspace, kind_of, lint_text, write_atomically};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, ErrorCode,
    ctx::Ctx,
    route::{Nothing, Route},
};

/// Larger files are not hand-edited, and the editor would lag.
const LIMIT: u64 = 2 * 1024 * 1024;
/// A workspace may share a directory with a whole project, so the list of other files is capped.
const MOST: usize = 300;
const DEEPEST: usize = 4;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("file.list", list),
        Route::new("file.locate", locate),
        Route::new("file.read", read),
        Route::new("file.check", check),
        Route::new("file.save", save),
        Route::new("file.create", create::create),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct FileText {
    path: String,
    text: String,
    /// Passed back on save, so a change made elsewhere is not overwritten.
    revision: String,
}

#[derive(Serialize, Deserialize, TS)]
struct FilePath {
    path: String,
}

fn revision(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// `.env` files hold secret keys, so the app does not show their content.
pub(crate) fn is_env(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.to_lowercase().starts_with(".env")
}

/// The real file inside the workspace, with every symlink resolved.
fn inside(root: &Path, path: &str) -> Result<PathBuf, ApiError> {
    let wrong = || ApiError::refused(format!("cannot open {path} from here"));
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
        .map_err(|_| ApiError::not_found(format!("the file {path} is gone")))?;
    let root = root.canonicalize().map_err(|_| wrong())?;
    // A symlink may point outside, or into the places just refused above.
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
            "{path} is larger than 2 MB; open it in another editor"
        )));
    }
    let bytes = fs::read(full).map_err(|error| ApiError::refused(error.to_string()))?;
    String::from_utf8(bytes)
        .map_err(|_| ApiError::refused(format!("{path} is not a UTF-8 text file")))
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

/// The warning about secret variables whose value the new version writes into the file and the old
/// did not.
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
    let root = ctx.space()?.root.clone();
    // Compare and write under one workspace lock, so the app cannot save in between.
    ctx.files(move |files| Ok(replace(files, &root, params)))
        .await?
}

fn replace(files: &mut Workspace, root: &Path, params: SaveFile) -> Result<SavedFile, ApiError> {
    let full = inside(root, &params.path)?;
    let old = text_of(&full, &params.path)?;
    if revision(old.as_bytes()) != params.revision {
        return Err(ApiError::new(
            ErrorCode::Conflict,
            "the file changed on disk after it was opened",
        ));
    }
    let windows = old.contains("\r\n") && !params.text.contains('\r');
    let text = if windows {
        params.text.replace('\n', "\r\n")
    } else {
        params.text
    };
    if let Some(message) = leaked(&params.path, &old, &text) {
        return Err(ApiError::refused(format!("not saved: {message}")));
    }
    write_atomically(&full, &text)?;
    files.reload()?;
    files.reload_manifest()?;
    Ok(SavedFile {
        revision: revision(text.as_bytes()),
    })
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

/// Other text files in the workspace directory: `.gitignore`, CSV data, attachments.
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
            && !apivo_store::is_manifest_path(&path)
            && kind_of(&path).is_none()
        {
            found.push(path);
        }
    }
}
