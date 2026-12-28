//! Chép file định nghĩa người dùng chọn hay thả vào thư mục `proto` của workspace.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{around, disk::is_ignored};
use crate::{ApiError, ctx::Ctx};

const FOLDER: &str = "proto";
/// Một file định nghĩa lớn hơn thế này là chọn nhầm.
const MOST_BYTES: usize = 16 << 20;
const MOST_FILES: usize = 2000;

#[derive(Deserialize, TS)]
#[ts(rename = "GrpcNewFile")]
pub(super) struct NewFile {
    /// Tính từ nơi người dùng chọn, ví dụ `api/shop.proto` khi chọn cả thư mục `api`.
    path: String,
    /// Base64, vì `.protoset` là byte.
    content: String,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields, rename = "GrpcAddParams")]
pub(super) struct Params {
    /// Những file được kéo thả vào, kèm nội dung.
    files: Option<Vec<NewFile>>,
    /// File hoặc thư mục được chọn bằng hộp thoại.
    paths: Option<Vec<String>>,
    /// Các file đang thiếu khi biên dịch: chỉ chép phần thư mục chứa chúng và thành đường import.
    missing: Option<Vec<String>>,
    /// Người dùng đã đồng ý ghi đè.
    overwrite: Option<bool>,
}

#[derive(Debug, Serialize, TS)]
#[ts(rename = "GrpcConflict")]
pub(super) struct Conflict {
    path: String,
    before: String,
    after: String,
}

#[derive(Debug, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcAdded")]
pub(super) struct Added {
    /// Có mục nào ở đây thì chưa file nào được chép.
    conflicts: Vec<Conflict>,
    /// Thêm vào `definition.files`.
    files: Vec<String>,
    /// Thêm vào `definition.importPaths`.
    import_paths: Vec<String>,
    /// Những file thiếu mà nơi vừa chọn không có.
    missed: Vec<String>,
}

pub(super) async fn add(ctx: Ctx, params: Params) -> Result<Added, ApiError> {
    let root = ctx.space()?.root.clone();
    let work = move || copy(&root, params);
    tokio::task::spawn_blocking(work).await?
}

/// Một file đọc được từ những gì chọn bằng hộp thoại.
pub(super) struct Picked {
    /// Tính từ thư mục được chọn, hay chỉ là tên khi chính file được chọn.
    pub name: String,
    pub path: PathBuf,
    pub content: Vec<u8>,
    /// Người dùng chọn đúng file này, không phải thư mục chứa nó.
    pub direct: bool,
}

/// Đọc những gì được chọn, đặt tên tính từ thư mục được chọn.
fn pick(paths: &[String]) -> Result<Vec<Picked>, ApiError> {
    let unreadable = |path: &Path, error: std::io::Error| {
        ApiError::refused(format!("could not read {}: {error}", path.display()))
    };
    let mut queue: Vec<(PathBuf, String, bool)> = vec![];
    for path in paths {
        let path = PathBuf::from(path);
        let name = path.file_name().unwrap_or_default();
        let direct = !path.is_dir();
        queue.push((path.clone(), name.to_string_lossy().into_owned(), direct));
    }
    let mut found = vec![];
    let mut seen = 0;
    while let Some((path, name, direct)) = queue.pop() {
        seen += 1;
        if seen > MOST_FILES {
            return Err(ApiError::invalid(format!(
                "the directory has more than {MOST_FILES} entries; choose a narrower one"
            )));
        }
        if path.is_dir() {
            for entry in fs::read_dir(&path).map_err(|error| unreadable(&path, error))? {
                let entry = entry.map_err(|error| unreadable(&path, error))?;
                let child = entry.file_name().to_string_lossy().into_owned();
                if !is_ignored(&child) {
                    queue.push((entry.path(), format!("{name}/{child}"), false));
                }
            }
        } else if is_definition(&name) {
            let content = bounded(&path, &name)?;
            found.push(Picked {
                name,
                path,
                content,
                direct,
            });
        }
    }
    Ok(found)
}

pub(super) fn bounded(path: &Path, name: &str) -> Result<Vec<u8>, ApiError> {
    let unreadable = |error: std::io::Error| {
        ApiError::refused(format!("could not read {}: {error}", path.display()))
    };
    if fs::metadata(path).map_err(unreadable)?.len() > MOST_BYTES as u64 {
        return Err(too_big(name));
    }
    fs::read(path).map_err(unreadable)
}

fn is_definition(path: &str) -> bool {
    [".proto", ".protoset", ".pb"]
        .iter()
        .any(|end| path.ends_with(end))
}

fn too_big(path: &str) -> ApiError {
    ApiError::invalid(format!("{path} is larger than 16 MB"))
}

/// Đường dẫn an toàn để ghi vào trong `proto`. `None` là file không liên quan.
pub(super) fn clean(path: &str) -> Result<Option<String>, ApiError> {
    let path = path.replace('\\', "/");
    if !is_definition(&path) {
        return Ok(None);
    }
    let odd = |part: &str| matches!(part, "" | "." | "..") || part.contains(':');
    if path.split('/').any(odd) {
        return Err(ApiError::invalid(format!(
            "the file name {path} cannot be used"
        )));
    }
    Ok(Some(path))
}

fn read(files: Vec<NewFile>, picked: &[Picked]) -> Result<BTreeMap<String, Vec<u8>>, ApiError> {
    let mut found = BTreeMap::new();
    for file in files {
        let Some(path) = clean(&file.path)? else {
            continue;
        };
        let content = STANDARD
            .decode(&file.content)
            .map_err(|_| ApiError::invalid(format!("could not read the content of {path}")))?;
        if content.len() > MOST_BYTES {
            return Err(too_big(&path));
        }
        found.insert(path, content);
    }
    for file in picked {
        if let Some(path) = clean(&file.name)? {
            found.insert(path, file.content.clone());
        }
    }
    if found.is_empty() {
        return Err(ApiError::invalid(
            "no .proto or .protoset file is among those chosen",
        ));
    }
    Ok(found)
}

/// Phần đứng trước `missing` trong một đường dẫn của những gì vừa chọn.
fn root_of<'a>(files: &'a BTreeMap<String, Vec<u8>>, missing: &str) -> Option<&'a str> {
    files.keys().find_map(|path| {
        let start = path.strip_suffix(missing)?;
        (start.is_empty() || start.ends_with('/')).then_some(start)
    })
}

fn copy(root: &Path, params: Params) -> Result<Added, ApiError> {
    let chosen = params.paths.unwrap_or_default();
    let mut picked = pick(&chosen)?;
    let mut added = Added::default();
    let files = match params.missing {
        Some(missing) => {
            let files = read(params.files.unwrap_or_default(), &picked)?;
            let mut roots = vec![];
            for name in missing {
                match root_of(&files, &name) {
                    Some(start) => roots.push(start.to_owned()),
                    None => added.missed.push(name),
                }
            }
            if roots.is_empty() {
                return Ok(added);
            }
            added.import_paths = vec![FOLDER.to_owned()];
            files
                .into_iter()
                .filter_map(|(path, content)| {
                    let start = roots.iter().find(|start| path.starts_with(*start))?;
                    Some((path[start.len()..].to_owned(), content))
                })
                .collect()
        }
        None => {
            let around = around::imports(&mut picked)?;
            let mut files = read(params.files.unwrap_or_default(), &picked)?;
            let top = |path: &String| path.split_once('/').map(|(top, _)| top.to_owned());
            let first = files.keys().next().and_then(top);
            let is_file_choice = !picked.is_empty() && picked.iter().all(|file| file.direct);
            // Chọn cả một thư mục thì giữ nó làm một mục, để file thêm sau cũng được đọc.
            match first.filter(|first| {
                !is_file_choice && files.keys().all(|path| top(path).as_ref() == Some(first))
            }) {
                Some(folder) => {
                    let folder = format!("{FOLDER}/{folder}");
                    added.files = vec![folder.clone()];
                    added.import_paths = vec![folder];
                    if around.from_top {
                        added.import_paths.push(FOLDER.to_owned());
                    }
                }
                None => {
                    added.files = files
                        .keys()
                        .map(|path| format!("{FOLDER}/{path}"))
                        .collect();
                    added.import_paths = vec![FOLDER.to_owned()];
                }
            }
            for (name, content) in around.files {
                files.entry(name).or_insert(content);
            }
            files
        }
    };
    let target = root.join(FOLDER);
    if !params.overwrite.unwrap_or(false) {
        for (path, content) in &files {
            if let Ok(old) = fs::read(target.join(path))
                && old != *content
            {
                added.conflicts.push(Conflict {
                    path: format!("{FOLDER}/{path}"),
                    before: String::from_utf8_lossy(&old).into_owned(),
                    after: String::from_utf8_lossy(content).into_owned(),
                });
            }
        }
    }
    if !added.conflicts.is_empty() {
        return Ok(added);
    }
    for (path, content) in files {
        let file = target.join(&path);
        let written = file
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&file, content));
        written.map_err(|error| {
            ApiError::refused(format!("could not write {FOLDER}/{path}: {error}"))
        })?;
    }
    Ok(added)
}
