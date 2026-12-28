//! A dataset as the source of a mock: each file source is one table.

use std::path::{Path, PathBuf};

use s1post_dataset::{Cache, Files, chosen, first_rows};
use s1post_store::{DatasetDoc, Doc, Workspace, dataset_file};

use super::{
    MayRead, Table, rows,
    source::{allowed, source_path},
};

/// The dataset that was found.
#[derive(Clone, Debug)]
pub struct DatasetPick {
    pub name: String,
    /// Source file paths are relative to this.
    pub root: PathBuf,
    pub doc: DatasetDoc,
}

fn is_file_name(wanted: &str) -> bool {
    let end = Path::new(wanted).extension();
    end.is_some_and(|end| end.eq_ignore_ascii_case("yaml") || end.eq_ignore_ascii_case("yml"))
}

fn picked(root: &Path, doc: &DatasetDoc) -> DatasetPick {
    DatasetPick {
        name: doc.name.clone(),
        root: root.to_owned(),
        doc: doc.clone(),
    }
}

/// `wanted` is the ID or name of a workspace dataset, or the path of a dataset file. `None` means there is
/// no such dataset.
pub fn dataset_of(
    files: &Workspace,
    wanted: &str,
    may_read: MayRead<'_>,
) -> Result<Option<DatasetPick>, String> {
    let root = files.root();
    let entries = files.datasets().iter().filter_map(|id| files.get(id).ok());
    let path = source_path(root, wanted);
    let is_path = is_file_name(wanted) && path.is_file();
    let found = if is_path {
        allowed(root, &path, may_read)?;
        let real = path.canonicalize().ok();
        let listed = entries
            .into_iter()
            .find(|entry| entry.path.canonicalize().ok() == real);
        let Some(entry) = listed else {
            let doc = dataset_file(&path)
                .map_err(|error| format!("could not read the dataset {wanted}: {error}"))?;
            // For a file outside `datasets/`, source paths are relative to its folder.
            return Ok(Some(picked(path.parent().unwrap_or(root), &doc)));
        };
        entry
    } else {
        match chosen(entries, wanted, |entry| (&entry.id, entry.doc.name())) {
            Ok(entry) => entry,
            Err(same) if same.is_empty() => return Ok(None),
            Err(_) => return Err(format!("several datasets are named {wanted}; use the ID")),
        }
    };
    if let Some(problem) = &found.problem {
        return Err(format!(
            "the dataset file {wanted} is broken: {}",
            problem.message
        ));
    }
    match found.doc.as_ref() {
        Doc::Dataset(doc) => Ok(Some(picked(root, doc))),
        _ => Err(format!("{wanted} is not a dataset")),
    }
}

/// The first rows of each source. Reading a large file takes seconds, so do not call while holding the workspace lock.
pub fn dataset_tables(
    pick: &DatasetPick,
    cache: &Cache,
    outside: MayRead<'_>,
) -> Result<Vec<Table>, String> {
    if pick.doc.sources.is_empty() {
        return Err(format!("the dataset “{}” has no sources yet", pick.name));
    }
    let files = Files {
        root: &pick.root,
        outside,
    };
    let tables = pick.doc.sources.iter().map(|source| {
        let rows = first_rows(cache, files, source, rows::SEEDS)
            .map_err(|trouble| format!("source “{}”: {trouble}", source.name))?;
        Ok(Table {
            name: source.name.clone(),
            rows,
        })
    });
    tables.collect()
}

/// The error when the source recorded in a mock points at a dataset that is gone. That is usually an ID, not worth showing.
pub const DATASET_GONE: &str = "the mock's source dataset no longer exists";
