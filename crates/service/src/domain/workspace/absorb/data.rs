//! File dữ liệu đi theo dataset khi khu nháp chuyển sang workspace khác.

use std::{
    cell::Cell,
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use s1post_dataset::{copy_into, keep, resolve, same_content};
use s1post_store::{Doc, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx};

/// Một file dữ liệu đã chép sang workspace nhận. Bản gốc ở lại khu nháp, như khi xóa một dataset.
#[derive(Clone, Serialize, Deserialize, TS)]
pub(super) struct DataCopy {
    from: PathBuf,
    /// Tính từ thư mục của workspace nhận.
    to: String,
}

/// Đường dẫn các nguồn của một dataset, theo thứ tự trong file.
type Paths = Vec<String>;

fn paths_of(files: &Workspace, id: &str) -> Paths {
    match files.get(id).map(|entry| entry.doc.as_ref()) {
        Ok(Doc::Dataset(doc)) => doc.sources.iter().map(|one| one.path.clone()).collect(),
        _ => vec![],
    }
}

/// Chép file của những dataset này sang nơi nhận. Trả về đường dẫn mới của từng nguồn. File đã chép
/// được ghi vào `copies` ngay, để hỏng giữa chừng vẫn dọn được.
pub(super) async fn copy_files(
    source: &Ctx,
    target: &Ctx,
    datasets: &[String],
    copies: &mut Vec<DataCopy>,
) -> Result<Vec<Paths>, ApiError> {
    let ids = datasets.to_vec();
    let old: Vec<Paths> = source
        .files(move |files| Ok(ids.iter().map(|id| paths_of(files, id)).collect()))
        .await?;
    let (from, to) = (source.space()?.root.clone(), target.space()?.root.clone());
    let (made, moved) = tokio::task::spawn_blocking(move || {
        let mut made = vec![];
        let moved = old
            .iter()
            .map(|paths| {
                let paths = paths.iter();
                paths
                    .map(|path| bring(&from, &to, path, &mut made))
                    .collect()
            })
            .collect();
        (made, moved)
    })
    .await?;
    copies.extend(made);
    moved
}

/// Chỉ file nằm hẳn trong khu nháp mới được chép: một liên kết dẫn ra ngoài mà cũng chép thì
/// workspace nhận đọc được file chưa ai cho phép. File khác được ghi bằng đường dẫn đầy đủ, vì đường
/// dẫn tính từ khu nháp sẽ trúng một file khác ở nơi nhận.
fn bring(from: &Path, to: &Path, path: &str, made: &mut Vec<DataCopy>) -> Result<String, ApiError> {
    if path.is_empty() {
        return Ok(String::new());
    }
    let file = resolve(from, path);
    let real = file.canonicalize().ok().filter(|real| real.is_file());
    let inside = |real: &PathBuf| from.canonicalize().is_ok_and(|from| real.starts_with(from));
    if !real.as_ref().is_some_and(inside) {
        return Ok(match real {
            Some(real) if !Path::new(path).is_absolute() => real.display().to_string(),
            _ => file.display().to_string(),
        });
    }
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let is_new = Cell::new(false);
    let kept = keep(to, &name, |place| {
        is_new.set(fs::symlink_metadata(place).is_err());
        copy_into(&file, place)
    });
    let kept = kept.map_err(|error| {
        ApiError::refused(format!(
            "không chép được file dữ liệu {}: {error}",
            file.display()
        ))
    })?;
    if is_new.get() {
        made.push(DataCopy {
            from: file,
            to: kept.clone(),
        });
    }
    Ok(kept)
}

/// Trỏ các dataset vừa sang nơi nhận tới file của chúng ở đó.
pub(super) async fn point_to(
    target: &Ctx,
    datasets: Vec<String>,
    paths: Vec<Paths>,
) -> Result<(), ApiError> {
    let point = move |files: &mut Workspace| {
        for (id, paths) in datasets.iter().zip(paths) {
            if paths_of(files, id) == paths {
                continue;
            }
            let mut doc = files.get(id)?.doc.as_ref().clone();
            if let Doc::Dataset(doc) = &mut doc {
                for (source, path) in doc.sources.iter_mut().zip(paths) {
                    source.path = path;
                }
            }
            files.save(id, doc, None)?;
        }
        Ok(())
    };
    target.files(point).await
}

/// Bỏ những file đã chép sang, trừ file đã bị sửa, file không còn bản gốc và file mà dataset khác ở
/// đó đang dùng.
pub(super) async fn drop_copies(target: &Ctx, copies: &[DataCopy]) -> Result<(), ApiError> {
    if copies.is_empty() {
        return Ok(());
    }
    let used: HashSet<String> = target
        .files(|files| {
            let datasets = files.datasets().iter();
            Ok(datasets.flat_map(|id| paths_of(files, id)).collect())
        })
        .await?;
    let root = target.space()?.root.clone();
    let copies = copies.to_vec();
    tokio::task::spawn_blocking(move || {
        for DataCopy { from, to } in copies {
            let file = root.join(&to);
            if !used.contains(&to) && same_content(&from, &file).unwrap_or(false) {
                let _ = fs::remove_file(file);
            }
        }
    })
    .await?;
    Ok(())
}
