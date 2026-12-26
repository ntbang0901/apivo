//! Chép file định nghĩa người dùng chọn hay thả vào thư mục `proto` của workspace.

use std::{collections::BTreeMap, fs, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx};

const FOLDER: &str = "proto";
/// Một file định nghĩa lớn hơn thế này là chọn nhầm.
const MOST_BYTES: usize = 16 << 20;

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
    files: Vec<NewFile>,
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

/// Đường dẫn an toàn để ghi vào trong `proto`. `None` là file không liên quan.
fn clean(path: &str) -> Result<Option<String>, ApiError> {
    let path = path.replace('\\', "/");
    let is_definition = [".proto", ".protoset", ".pb"]
        .iter()
        .any(|end| path.ends_with(end));
    if !is_definition {
        return Ok(None);
    }
    let odd = |part: &str| matches!(part, "" | "." | "..") || part.contains(':');
    if path.split('/').any(odd) {
        return Err(ApiError::invalid(format!(
            "tên file {path} không dùng được"
        )));
    }
    Ok(Some(path))
}

fn read(files: Vec<NewFile>) -> Result<BTreeMap<String, Vec<u8>>, ApiError> {
    let mut found = BTreeMap::new();
    for file in files {
        let Some(path) = clean(&file.path)? else {
            continue;
        };
        let content = STANDARD
            .decode(&file.content)
            .map_err(|_| ApiError::invalid(format!("không đọc được nội dung của {path}")))?;
        if content.len() > MOST_BYTES {
            return Err(ApiError::invalid(format!("{path} lớn hơn 16 MB")));
        }
        found.insert(path, content);
    }
    if found.is_empty() {
        return Err(ApiError::invalid(
            "không có file .proto hay .protoset nào trong những gì vừa chọn",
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
    let mut files = read(params.files)?;
    let mut added = Added::default();
    match params.missing {
        Some(missing) => {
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
            files = files
                .into_iter()
                .filter_map(|(path, content)| {
                    let start = roots.iter().find(|start| path.starts_with(*start))?;
                    Some((path[start.len()..].to_owned(), content))
                })
                .collect();
            added.import_paths = vec![FOLDER.to_owned()];
        }
        None => {
            let top = |path: &String| path.split_once('/').map(|(top, _)| top.to_owned());
            let first = files.keys().next().and_then(top);
            // Chọn cả một thư mục thì giữ nó làm một mục, để file thêm sau cũng được đọc.
            match first.filter(|first| files.keys().all(|path| top(path).as_ref() == Some(first))) {
                Some(folder) => {
                    let folder = format!("{FOLDER}/{folder}");
                    added.files = vec![folder.clone()];
                    added.import_paths = vec![folder];
                }
                None => {
                    added.files = files
                        .keys()
                        .map(|path| format!("{FOLDER}/{path}"))
                        .collect();
                    added.import_paths = vec![FOLDER.to_owned()];
                }
            }
        }
    }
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
            ApiError::refused(format!("không ghi được {FOLDER}/{path}: {error}"))
        })?;
    }
    Ok(added)
}
