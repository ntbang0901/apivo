//! File định nghĩa đi theo request, folder, collection sang workspace khác, kể cả qua một mẫu.
//!
//! Đường dẫn trong định nghĩa tính từ gốc workspace, nên không chép theo thì ở nơi nhận nó trỏ vào
//! chỗ không có gì.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Component, Path, PathBuf},
    sync::Mutex,
};

use s1post_grpc::Schema;
use s1post_store::{Doc, GrpcDefinition, Tree};

use super::{
    disk::{Disk, expand},
    source::{is_link, is_set},
};
use crate::ApiError;

#[derive(Default)]
pub(crate) struct Carried {
    /// File vừa được ghi ở nơi nhận.
    pub files: Vec<String>,
    /// File cùng chỗ ở nơi nhận có nội dung khác nên giữ nguyên.
    pub kept: Vec<String>,
}

/// Mọi định nghĩa đặt trong những phần tử này và bên trong chúng.
pub(crate) fn definitions_of(trees: &[Tree]) -> Vec<GrpcDefinition> {
    let mut found = vec![];
    let mut queue: Vec<&Tree> = trees.iter().collect();
    while let Some(tree) = queue.pop() {
        queue.extend(&tree.children);
        found.extend(definition_of(&tree.doc).cloned());
    }
    found
}

/// Định nghĩa đặt ở chính phần tử này.
pub(crate) fn definition_of(doc: &Doc) -> Option<&GrpcDefinition> {
    match doc {
        Doc::Grpc(doc) => doc.definition.as_ref(),
        Doc::Collection(doc) => doc.grpc.definition.as_ref(),
        Doc::Folder(doc) => doc.grpc.definition.as_ref(),
        _ => None,
    }
}

/// Chỉ file định nghĩa nằm trong workspace: collection của người khác không được kéo file nào khác.
fn is_own(path: &str) -> bool {
    let inside = Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    inside && (path.ends_with(".proto") || is_set(path))
}

/// Những file các định nghĩa này cần, kể cả file được import.
fn needed(root: &Path, definitions: &[GrpcDefinition]) -> BTreeSet<String> {
    let disk = Disk {
        root: root.to_owned(),
        seen: Mutex::default(),
    };
    let mut found = BTreeSet::new();
    for definition in definitions {
        let chosen: Vec<String> = definition
            .files
            .iter()
            .filter(|file| !is_link(file) && !Path::new(file).is_absolute())
            .cloned()
            .collect();
        let files = expand(&disk, &chosen, &mut vec![]);
        let (sets, protos): (Vec<String>, Vec<String>) =
            files.into_iter().partition(|file| is_set(file));
        let used = Schema::files_used(&disk, &protos, &definition.import_paths);
        found.extend(used.into_iter().map(|(_, path)| path));
        // File hỏng cú pháp vẫn đi theo, để sang đó còn sửa được.
        found.extend(protos);
        found.extend(sets);
    }
    found.retain(|path| is_own(path));
    found
}

/// Nội dung những file các định nghĩa này cần. File không đọc được thì bỏ qua.
pub(crate) fn pack(root: &Path, definitions: &[GrpcDefinition]) -> Vec<(String, Vec<u8>)> {
    let read = |path: String| Some((fs::read(root.join(&path)).ok()?, path));
    needed(root, definitions)
        .into_iter()
        .filter_map(read)
        .map(|(content, path)| (path, content))
        .collect()
}

/// Ghi vào workspace `to` những file còn thiếu ở đó. Hỏng giữa chừng thì không để lại file nào.
pub(crate) fn unpack(to: &Path, files: Vec<(String, Vec<u8>)>) -> Result<Carried, ApiError> {
    let mut carried = Carried::default();
    // Danh sách có thể đến từ một file mẫu bị sửa tay, nên đường dẫn phải được xét lại ở đây.
    for (path, content) in files.into_iter().filter(|(path, _)| is_own(path)) {
        let target = to.join(&path);
        let failed = match fs::read(&target) {
            Ok(old) if old == content => continue,
            Ok(_) => {
                carried.kept.push(path);
                continue;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let written = target
                    .parent()
                    .map_or(Ok(()), fs::create_dir_all)
                    .and_then(|()| fs::write(&target, content));
                match written {
                    Ok(()) => {
                        carried.files.push(path);
                        continue;
                    }
                    Err(error) => format!("không ghi được {path} ở workspace nhận: {error}"),
                }
            }
            Err(error) => format!("không đọc được {path} ở workspace nhận: {error}"),
        };
        discard(to, &carried.files);
        return Err(ApiError::refused(failed));
    }
    Ok(carried)
}

/// Xóa những file vừa ghi. Thư mục trống thì bỏ theo.
pub(crate) fn discard(to: &Path, files: &[String]) {
    for path in files.iter().filter(|path| is_own(path)) {
        let target = to.join(path);
        if fs::remove_file(&target).is_err() {
            continue;
        }
        let folders = target.ancestors().skip(1);
        for folder in folders.take_while(|folder| *folder != to) {
            if fs::remove_dir(folder).is_err() {
                break;
            }
        }
    }
}

/// Bỏ những file đã chép, trừ file đã được sửa ở nơi nhận.
fn remove(from: &Path, to: &Path, files: &[String]) {
    let is_same = |path: &&String| {
        matches!(
            (fs::read(from.join(path)), fs::read(to.join(path))),
            (Ok(source), Ok(copied)) if source == copied
        )
    };
    let untouched: Vec<String> = files.iter().filter(is_same).cloned().collect();
    discard(to, &untouched);
}

pub(crate) async fn carry(
    from: PathBuf,
    to: PathBuf,
    definitions: Vec<GrpcDefinition>,
) -> Result<Carried, ApiError> {
    tokio::task::spawn_blocking(move || unpack(&to, pack(&from, &definitions))).await?
}

pub(crate) async fn take_back(
    from: PathBuf,
    to: PathBuf,
    files: Vec<String>,
) -> Result<(), ApiError> {
    tokio::task::spawn_blocking(move || remove(&from, &to, &files)).await?;
    Ok(())
}
