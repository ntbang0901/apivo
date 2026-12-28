//! Datasets from the command line: finding dataset files, the cache, data for iterations and `pm.datasets`.

mod command;
mod rows;
mod scripts;
mod source;
mod view;

use std::{
    env,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use anyhow::{Context, Result, bail};
use s1post_dataset::{Cache, ResultStore, Trouble, chosen, private_dir};
use s1post_store::{
    DatasetDoc, Doc, Entry, Problem, Workspace, dataset_file, new_id, write_dataset_file,
};

use crate::{machine, manage::space::root_from};

pub use command::command;
pub use rows::{RowsAsked, run_rows};
pub use scripts::{ForScripts, for_scripts};

/// Cache limit, equal to the app's default setting.
const CACHE_LIMIT: u64 = 10 << 30;

pub struct Found {
    pub id: String,
    pub doc: DatasetDoc,
    /// Source file paths are relative to this.
    pub root: PathBuf,
    /// The dataset file itself.
    pub path: PathBuf,
    /// Lies in `datasets/` of workspace `root`, so it is written through the workspace.
    listed: bool,
    /// Why the file is broken. `doc` then holds only a name.
    pub problem: Option<String>,
}

/// `wanted` is a dataset file path, or an ID or name in the workspace.
pub fn find(wanted: &str, near: Option<&Path>) -> Result<Found> {
    find_even_broken(wanted, near).and_then(working)
}

/// Like [`find`], but also returns broken files so they can still be deleted.
fn find_even_broken(wanted: &str, near: Option<&Path>) -> Result<Found> {
    let path = Path::new(wanted);
    if path
        .extension()
        .is_some_and(|end| end == "yaml" || end == "yml")
    {
        let place = path
            .canonicalize()
            .map_err(|_| Trouble::missing(format!("file {wanted} not found")))?;
        return read(&place);
    }
    in_workspace(wanted, near)
}

/// Looks in the workspace holding the current folder, then the one holding `near`. `wanted` is never
/// treated as a path, because scripts call into this too.
fn in_workspace(wanted: &str, near: Option<&Path>) -> Result<Found> {
    let Some(root) = workspace_near(near) else {
        bail!("no workspace found here, give the dataset file path instead of {wanted}");
    };
    let space = Workspace::open(&root)?;
    let entries = space.datasets().iter().filter_map(|id| space.get(id).ok());
    match chosen(entries, wanted, |entry| (&entry.id, entry.doc.name())) {
        Ok(entry) => of(entry, &root),
        Err(same) if same.is_empty() => {
            Err(Trouble::missing(unknown(&space, &root, wanted)).into())
        }
        Err(same) => {
            let files: Vec<_> = same
                .iter()
                .filter_map(|entry| entry.path.strip_prefix(&root).ok())
                .map(|path| path.display().to_string())
                .collect();
            bail!(
                "several datasets are named {wanted}, give the path: {}",
                files.join(", ")
            )
        }
    }
}

/// A broken file cannot give its name, so list it for the user to type the path.
fn unknown(space: &Workspace, root: &Path, wanted: &str) -> String {
    let broken: Vec<_> = space
        .datasets()
        .iter()
        .filter_map(|id| space.get(id).ok())
        .filter(|entry| entry.problem.is_some())
        .filter_map(|entry| entry.path.strip_prefix(root).ok())
        .map(|path| path.display().to_string())
        .collect();
    let mut said = format!("no dataset is named {wanted}");
    if !broken.is_empty() {
        said += &format!(
            ". Broken files whose names could not be read: {}",
            broken.join(", ")
        );
    }
    said
}

/// Every dataset a script can see: the files given with `--dataset`, otherwise the workspace's.
fn visible(files: &[PathBuf], near: Option<&Path>, near_first: bool) -> Result<Vec<Found>> {
    if !files.is_empty() {
        let read = |file: &PathBuf| find(&file.to_string_lossy(), None);
        return files.iter().map(read).collect();
    }
    let own = near.filter(|dir| near_first && Workspace::is_workspace(dir));
    let Some(root) = own.map(Path::to_owned).or_else(|| workspace_near(near)) else {
        return Ok(vec![]);
    };
    let space = Workspace::open(&root)?;
    let entries = space.datasets().iter().filter_map(|id| space.get(id).ok());
    entries.map(|entry| of(entry, &root)).collect()
}

fn workspace_near(near: Option<&Path>) -> Option<PathBuf> {
    let here = env::current_dir().ok();
    [here.as_deref(), near]
        .into_iter()
        .flatten()
        .find_map(|start| root_from(&start.canonicalize().ok()?))
}

fn working(found: Found) -> Result<Found> {
    match found.problem {
        Some(problem) => bail!("dataset file {} is broken: {problem}", found.doc.name),
        None => Ok(found),
    }
}

/// Source paths of a file in a workspace's `datasets/` are relative to the workspace, otherwise to the
/// file's folder.
fn read(place: &Path) -> Result<Found> {
    let inside = place.ancestors().find(|dir| Workspace::is_workspace(dir));
    if let Some(root) = inside {
        let space = Workspace::open(root)?;
        let mut entries = space.datasets().iter().filter_map(|id| space.get(id).ok());
        if let Some(entry) = entries.find(|entry| entry.path == place) {
            return of(entry, root);
        }
    }
    let doc = dataset_file(place).with_context(|| place.display().to_string())?;
    let id = doc.extra.get("id").and_then(|id| id.as_str());
    Ok(Found {
        id: id.unwrap_or_default().to_owned(),
        root: place.parent().unwrap_or(Path::new(".")).to_owned(),
        path: place.to_owned(),
        listed: false,
        problem: None,
        doc,
    })
}

fn of(entry: &Entry, root: &Path) -> Result<Found> {
    let Doc::Dataset(doc) = entry.doc.as_ref() else {
        bail!("{} is not a dataset", entry.path.display());
    };
    Ok(Found {
        id: entry.id.clone(),
        doc: (**doc).clone(),
        root: root.to_owned(),
        path: entry.path.clone(),
        listed: true,
        problem: entry.problem.as_ref().map(located),
    })
}

pub(super) fn located(problem: &Problem) -> String {
    match problem.line {
        Some(line) => format!("line {line}: {}", problem.message),
        None => problem.message.clone(),
    }
}

/// Writes an edited dataset back to its own file.
fn save(found: &Found) -> Result<()> {
    if !found.listed {
        return Ok(write_dataset_file(&found.path, &found.id, &found.doc)?);
    }
    let mut space = Workspace::open(&found.root)?;
    let doc = Doc::Dataset(Box::new(found.doc.clone()));
    space.save(&found.id, doc, None)?;
    Ok(())
}

/// The cache and result store of one command. Nothing is created on disk until a dataset is used.
#[derive(Clone)]
pub struct Shelf(Arc<Folders>);

struct Folders {
    /// Private to this command, removed when it ends.
    temp: PathBuf,
    cache: OnceLock<PathBuf>,
    results: OnceLock<ResultStore>,
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temp);
    }
}

impl Shelf {
    pub fn new() -> Self {
        Self(Arc::new(Folders {
            temp: env::temp_dir().join(format!("s1post-{}", new_id())),
            cache: OnceLock::new(),
            results: OnceLock::new(),
        }))
    }

    /// The cache shared with the app. A CI machine may not allow writing there.
    pub fn cache(&self) -> Cache {
        let dir = self.0.cache.get_or_init(|| {
            let shared = machine::data_dir().ok().map(|dir| dir.join("datasets"));
            shared
                .filter(|dir| private_dir(dir).is_ok())
                .unwrap_or_else(|| self.0.temp.join("cache"))
        });
        Cache::new(dir, CACHE_LIMIT)
    }

    pub fn results(&self) -> ResultStore {
        let store = || ResultStore::new(self.0.temp.join("results"));
        self.0.results.get_or_init(store).clone()
    }
}
