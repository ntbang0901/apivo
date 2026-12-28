//! Data files going with datasets when the scratch space moves to another workspace.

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

/// A data file copied to the receiving workspace. The original stays in the scratch space, as when
/// a dataset is deleted.
#[derive(Clone, Serialize, Deserialize, TS)]
pub(super) struct DataCopy {
    from: PathBuf,
    /// Relative to the receiving workspace directory.
    to: String,
}

/// Source paths of a dataset, in file order.
type Paths = Vec<String>;

fn paths_of(files: &Workspace, id: &str) -> Paths {
    match files.get(id).map(|entry| entry.doc.as_ref()) {
        Ok(Doc::Dataset(doc)) => doc.sources.iter().map(|one| one.path.clone()).collect(),
        _ => vec![],
    }
}

/// Copies these datasets' files to the destination. Returns each source's new path. Copied files go
/// into `copies` at once, so a failure midway can still clean up.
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

/// Only files really inside the scratch space are copied: copying a link leading outside would let
/// the receiving workspace read a file nobody allowed. Other files are written as full paths, since
/// paths relative to the scratch space would hit another file there.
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
            "could not copy the data file {}: {error}",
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

/// Points the datasets just moved at their files there.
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

/// Removes copied files, except edited ones, ones without an original and ones another dataset
/// there uses.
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
