//! Lấy nội dung từ mọi nơi người dùng đưa vào: đường dẫn, chữ dán, file kéo thả, địa chỉ web, repo Git.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use ts_rs::TS;

use super::{
    Stop, archive,
    files::{FileSet, TOO_BIG},
    git,
    web::{self, Address},
};
use crate::{ApiError, ctx::Ctx};

#[derive(Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum ImportSource {
    /// File hoặc thư mục trên máy này.
    Path { path: String },
    /// Chữ dán vào: nội dung file, lệnh cURL, địa chỉ web, địa chỉ repo hoặc đường dẫn.
    Text { text: String },
    /// File kéo thả. `name` có cả thư mục khi thả cả thư mục, `content` là base64.
    File { name: String, content: String },
}

/// Một nơi hỏng không được làm hỏng những nơi khác, nên lỗi cũng là một kết quả.
pub(super) enum Gathered {
    Set(FileSet),
    Failed { name: String, message: String },
}

pub(super) async fn gather(
    ctx: &Ctx,
    sources: Vec<ImportSource>,
    stop: &Arc<Stop>,
) -> Result<Vec<Gathered>, ApiError> {
    let mut found = vec![];
    let mut paths = vec![];
    let mut dropped = BTreeMap::new();
    for source in sources {
        match source {
            ImportSource::Path { path } => paths.push(home_path(&path)),
            ImportSource::File { name, content } => match STANDARD.decode(content) {
                Ok(bytes) => {
                    dropped.insert(name.trim_start_matches('/').to_owned(), bytes);
                }
                Err(_) => return Err(ApiError::invalid("nội dung file gửi lên bị hỏng")),
            },
            ImportSource::Text { text } => match web::address(text.trim()) {
                Some(Address::Repo(repo)) => {
                    let stop = stop.clone();
                    let name = repo.name.clone();
                    let cloned =
                        tokio::task::spawn_blocking(move || git::fetch(&repo, &stop)).await?;
                    found.push(match cloned {
                        Ok(set) => Gathered::Set(set),
                        Err(message) => Gathered::Failed { name, message },
                    });
                }
                Some(Address::File { url, name }) => match web::download(ctx, &url).await? {
                    Ok(bytes) => found.push(from_bytes(name, bytes)),
                    Err(message) => found.push(Gathered::Failed { name, message }),
                },
                None => match typed_path(&text) {
                    Some(path) => paths.push(path),
                    None => found.push(from_bytes(String::new(), text.into_bytes())),
                },
            },
        }
    }
    let stop = stop.clone();
    let rest = tokio::task::spawn_blocking(move || {
        let mut found = from_paths(paths, &stop);
        found.extend(from_dropped(dropped));
        found
    });
    found.extend(rest.await?);
    Ok(found)
}

/// Người dùng hay dán đường dẫn thay vì mở hộp chọn file.
fn typed_path(text: &str) -> Option<PathBuf> {
    let line = text.trim().trim_matches(['"', '\'']);
    if line.contains('\n') {
        return None;
    }
    let path = home_path(line);
    (path.is_absolute() && path.exists()).then_some(path)
}

fn home_path(text: &str) -> PathBuf {
    match (text.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(text),
    }
}

fn from_paths(paths: Vec<PathBuf>, stop: &Stop) -> Vec<Gathered> {
    let mut found = vec![];
    // Các file cùng thư mục được đọc chung, để file này nhắc tới file kia được.
    let mut together: Vec<(PathBuf, Vec<String>)> = vec![];
    for path in paths {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let failed = |error: std::io::Error| Gathered::Failed {
            name: name.clone(),
            message: explain(&error),
        };
        if path.is_dir() {
            found.push(FileSet::folder(path, stop).map_or_else(failed, Gathered::Set));
            continue;
        }
        match starts_like_zip(&path) {
            Err(error) => found.push(failed(error)),
            Ok(true) => found.push(match std::fs::read(&path) {
                Ok(bytes) => from_bytes(name, bytes),
                Err(error) => failed(error),
            }),
            Ok(false) => {
                let dir = path.parent().unwrap_or(Path::new("/")).to_owned();
                match together.iter_mut().find(|(known, _)| *known == dir) {
                    Some((_, names)) if names.contains(&name) => {}
                    Some((_, names)) => names.push(name),
                    None => together.push((dir, vec![name])),
                }
            }
        }
    }
    found.extend(
        together
            .into_iter()
            .map(|(dir, names)| Gathered::Set(FileSet::exact(dir, names))),
    );
    found
}

fn starts_like_zip(path: &Path) -> std::io::Result<bool> {
    let mut head = [0; 4];
    let mut file = std::fs::File::open(path)?;
    let is_whole = std::io::Read::read_exact(&mut file, &mut head).is_ok();
    let name = path.to_string_lossy();
    Ok(is_whole && archive::is_zip(&name, &head))
}

/// Thả một thư mục thì mọi tên đều có thư mục đứng trước; thả vài file lẻ thì không.
fn from_dropped(files: BTreeMap<String, Vec<u8>>) -> Vec<Gathered> {
    let (zips, plain): (BTreeMap<_, _>, BTreeMap<_, _>) = files
        .into_iter()
        .partition(|(name, bytes)| archive::is_zip(name, bytes));
    let mut found: Vec<Gathered> = zips
        .into_iter()
        .map(|(name, bytes)| from_bytes(name, bytes))
        .collect();
    if !plain.is_empty() {
        let is_exact = plain.keys().all(|name| !name.contains('/'));
        found.push(Gathered::Set(FileSet::memory(
            String::new(),
            plain,
            is_exact,
        )));
    }
    found
}

fn from_bytes(name: String, bytes: Vec<u8>) -> Gathered {
    if bytes.len() as u64 > TOO_BIG {
        let message = format!("file lớn hơn {} MB", TOO_BIG / 1024 / 1024);
        return Gathered::Failed { name, message };
    }
    if archive::is_zip(&name, &bytes) {
        return match archive::unpack(&bytes) {
            Ok(files) => Gathered::Set(FileSet::memory(name, files, false)),
            Err(message) => Gathered::Failed { name, message },
        };
    }
    Gathered::Set(FileSet::memory(
        String::new(),
        BTreeMap::from([(name, bytes)]),
        true,
    ))
}

pub(super) fn explain(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => {
            "không còn file này. Có thể nó vừa bị xóa hoặc đổi tên".into()
        }
        std::io::ErrorKind::PermissionDenied => "app chưa được phép đọc file này".into(),
        _ => format!("không đọc được: {error}"),
    }
}
