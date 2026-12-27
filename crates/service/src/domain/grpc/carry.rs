//! File định nghĩa đi theo request, folder, collection sang workspace khác.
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
        let definition = match tree.doc.as_ref() {
            Doc::Grpc(doc) => &doc.definition,
            Doc::Collection(doc) => &doc.grpc.definition,
            Doc::Folder(doc) => &doc.grpc.definition,
            _ => continue,
        };
        found.extend(definition.clone());
    }
    found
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

fn copy(from: &Path, to: &Path, definitions: &[GrpcDefinition]) -> Result<Carried, ApiError> {
    let mut carried = Carried::default();
    for path in needed(from, definitions) {
        let Ok(content) = fs::read(from.join(&path)) else {
            continue;
        };
        let target = to.join(&path);
        match fs::read(&target) {
            Ok(old) if old == content => {}
            Ok(_) => carried.kept.push(path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let written = target
                    .parent()
                    .map_or(Ok(()), fs::create_dir_all)
                    .and_then(|()| fs::write(&target, content));
                if let Err(error) = written {
                    remove(from, to, &carried.files);
                    return Err(ApiError::refused(format!(
                        "không ghi được {path} ở workspace nhận: {error}"
                    )));
                }
                carried.files.push(path);
            }
            Err(error) => {
                remove(from, to, &carried.files);
                return Err(ApiError::refused(format!(
                    "không đọc được {path} ở workspace nhận: {error}"
                )));
            }
        }
    }
    Ok(carried)
}

/// Bỏ những file đã chép, trừ file đã được sửa ở nơi nhận. Thư mục trống thì bỏ theo.
fn remove(from: &Path, to: &Path, files: &[String]) {
    for path in files.iter().filter(|path| is_own(path)) {
        let target = to.join(path);
        let is_same = matches!(
            (fs::read(from.join(path)), fs::read(&target)),
            (Ok(source), Ok(copied)) if source == copied
        );
        if !is_same || fs::remove_file(&target).is_err() {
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

pub(crate) async fn carry(
    from: PathBuf,
    to: PathBuf,
    definitions: Vec<GrpcDefinition>,
) -> Result<Carried, ApiError> {
    tokio::task::spawn_blocking(move || copy(&from, &to, &definitions)).await?
}

pub(crate) async fn take_back(
    from: PathBuf,
    to: PathBuf,
    files: Vec<String>,
) -> Result<(), ApiError> {
    tokio::task::spawn_blocking(move || remove(&from, &to, &files)).await?;
    Ok(())
}
