//! `s1post workspace …`: the workspaces on this machine.

mod activity;
mod context;

use s1post_core::plural;
use std::{
    env, fs, path,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use s1post_local::{Db, WorkspaceRow};
use s1post_shared::{
    trash,
    workspace::{holds_home, is_scratch, local_id, own_paths, real},
};
use s1post_store::{Doc, GLOBALS, Kind, Workspace};
use serde_json::{Value, json};
use time::UtcOffset;

use super::{
    find,
    items::SENDABLE,
    out::{Out, table},
    space::{self, Space},
};
use crate::{
    args::WorkspaceCommand,
    fail::{Code, Fail},
    machine, vault,
};

/// Stands in for the system trash, as in the app.
const BIN: &str = "S1POST_TRASH";

pub async fn run(
    command: WorkspaceCommand,
    chosen: Option<&str>,
    out: &Out,
    offset: UtcOffset,
) -> Result<u8> {
    let open = |place: &Option<String>| space::open(place.as_deref().or(chosen), None);
    match command {
        WorkspaceCommand::List { filter, all } => list(filter.as_deref(), all, out)?,
        WorkspaceCommand::Get { place } => get(&open(&place)?, out)?,
        WorkspaceCommand::Context {
            place,
            section,
            limit,
        } => context::run(&open(&place)?, &section, limit, out, offset)?,
        WorkspaceCommand::Activity {
            place,
            limit,
            contributor,
            kinds,
            markdown,
            brief,
        } => {
            let wanted = activity::Wanted {
                limit,
                contributor,
                kinds,
                markdown,
                brief,
            };
            activity::run(&open(&place)?, &wanted, out, offset)?
        }
        WorkspaceCommand::Create {
            dir,
            name,
            description,
        } => create(&dir, name.as_deref(), description.as_deref(), out)?,
        WorkspaceCommand::Delete { place } => {
            delete(&space::open(Some(&place), None)?, out).await?
        }
        WorkspaceCommand::Add { dir } => add(&dir, out)?,
        WorkspaceCommand::Forget { place } => forget(&place, out)?,
    }
    Ok(0)
}

/// Item counts by kind.
pub fn counts(files: &Workspace) -> Value {
    let count = |kinds: &[Kind]| {
        files
            .entries()
            .filter(|entry| kinds.contains(&entry.kind))
            .count()
    };
    let examples: usize = files
        .entries()
        .filter_map(|entry| match entry.doc.as_ref() {
            Doc::Request(doc) => Some(doc.examples.len()),
            _ => None,
        })
        .sum();
    json!({
        "collections": files.collections().len(),
        "folders": count(&[Kind::Folder]),
        "requests": count(&SENDABLE),
        "examples": examples,
        "environments": files.environments().len(),
        "datasets": files.datasets().len(),
        "mocks": files.mocks().len(),
    })
}

/// ID and name of every item, by kind.
fn elements(files: &Workspace) -> Value {
    let of = |kinds: &[Kind]| -> Vec<Value> {
        let mut all: Vec<_> = files
            .entries()
            .filter(|entry| kinds.contains(&entry.kind) && entry.id != GLOBALS)
            .collect();
        all.sort_by(|one, two| one.path.cmp(&two.path));
        all.into_iter()
            .map(|entry| json!({"id": entry.id, "name": entry.doc.name()}))
            .collect()
    };
    json!({
        "collections": of(&[Kind::Collection]),
        "folders": of(&[Kind::Folder]),
        "requests": of(&SENDABLE),
        "environments": of(&[Kind::Environment]),
        "datasets": of(&[Kind::Dataset]),
        "mocks": of(&[Kind::Mock]),
    })
}

fn here() -> Option<PathBuf> {
    let here = env::current_dir().ok()?;
    space::root_from(&here).map(|root| real(&root))
}

fn list(filter: Option<&str>, all: bool, out: &Out) -> Result<()> {
    let db = vault::open()?;
    let here = here();
    let wanted = filter.map(find::folded);
    let shown: Vec<WorkspaceRow> = space::known(db.as_ref())?
        .into_iter()
        .filter(|row| row.listed && (all || row.archived_at.is_none()))
        .filter(|row| {
            wanted.as_ref().is_none_or(|wanted| {
                find::folded(&row.name).contains(wanted) || find::folded(&row.path).contains(wanted)
            })
        })
        .collect();
    let exists = |row: &WorkspaceRow| Workspace::is_workspace(Path::new(&row.path));
    let current = |row: &WorkspaceRow| here.as_ref() == Some(&real(Path::new(&row.path)));
    let json: Vec<Value> = shown
        .iter()
        .map(|row| {
            json!({
                "id": row.id,
                "name": row.name,
                "path": row.path,
                "exists": exists(row),
                "current": current(row),
                "archived": row.archived_at.is_some(),
            })
        })
        .collect();
    out.emit(&Value::from(json), || {
        if shown.is_empty() {
            return "No workspaces. Add one with s1post workspace add <FOLDER>".to_owned();
        }
        let line = |row: &WorkspaceRow| {
            let mark = if current(row) { "*" } else { " " };
            let note = match (exists(row), row.archived_at) {
                (false, _) => "(folder missing)",
                (true, Some(_)) => "(archived)",
                _ => "",
            };
            vec![
                format!("{mark} {}", row.name),
                row.path.clone(),
                note.to_owned(),
            ]
        };
        table(&shown.iter().map(line).collect::<Vec<_>>())
    })
}

/// Whether the workspace is in the app's list.
pub fn is_listed(space: &Space) -> Result<bool> {
    let Some(db) = space.db()? else {
        return Ok(false);
    };
    let id = space.local_id(db)?;
    Ok(db.workspace(id)?.is_some_and(|row| row.listed))
}

fn get(space: &Space, out: &Out) -> Result<()> {
    let files = &space.files;
    let manifest = files.manifest();
    let path = real(files.root()).display().to_string();
    let listed = is_listed(space)?;
    let counts = counts(files);
    let json = json!({
        "id": manifest.id,
        "name": manifest.name,
        "description": manifest.description,
        "path": path,
        "listed": listed,
        "counts": counts,
        "elements": elements(files),
    });
    out.emit(&json, || {
        let mut rows = vec![
            vec!["Name".to_owned(), manifest.name.clone()],
            vec!["Folder".to_owned(), path.clone()],
        ];
        if !manifest.description.is_empty() {
            rows.push(vec!["Description".to_owned(), manifest.description.clone()]);
        }
        let shown = [
            ("Collections", "collections"),
            ("Folders", "folders"),
            ("Requests", "requests"),
            ("Examples", "examples"),
            ("Environments", "environments"),
            ("Datasets", "datasets"),
            ("Mocks", "mocks"),
        ];
        for (label, key) in shown {
            rows.push(vec![label.to_owned(), counts[key].to_string()]);
        }
        let listed = if listed { "yes" } else { "no" };
        rows.push(vec!["In app".to_owned(), listed.to_owned()]);
        table(&rows)
    })
}

/// Records the folder so the app sees it.
fn register(db: &Db, files: &Workspace) -> Result<()> {
    let id = local_id(db, files)?;
    let manifest = files.manifest();
    let root = real(files.root());
    db.remember_workspace(&id, &manifest.id, &root.to_string_lossy(), &manifest.name)?;
    Ok(())
}

/// Creates a workspace in `dir`. A machine with the app sees it right away.
pub fn start(dir: &Path, name: &str) -> Result<Workspace> {
    let dir = path::absolute(dir).with_context(|| dir.display().to_string())?;
    if holds_home(&dir) {
        return Err(Fail::refused(
            "this folder holds all your other files. Choose a folder inside it",
        )
        .into());
    }
    let files = Workspace::create(dir, name)?;
    if let Some(db) = vault::open()? {
        register(&db, &files)?;
    }
    Ok(files)
}

/// The name taken from the folder when the user gives none.
pub fn folder_title(dir: &Path) -> String {
    let dir = path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
    let name = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    name.unwrap_or_else(|| "Workspace".to_owned())
}

fn create(dir: &Path, name: Option<&str>, description: Option<&str>, out: &Out) -> Result<()> {
    let name = name.map_or_else(|| folder_title(dir), find::normal);
    if name.is_empty() {
        return Err(Fail::usage("a workspace needs a name").into());
    }
    let mut files = start(dir, &name)?;
    if let Some(text) = description {
        let mut manifest = files.manifest().clone();
        manifest.description = text.to_owned();
        files.set_manifest(manifest)?;
    }
    let path = real(files.root()).display().to_string();
    let json = json!({"id": files.manifest().id, "name": name, "path": path});
    out.emit(&json, || format!("Created workspace \"{name}\" at {path}"))
}

async fn delete(space: &Space, out: &Out) -> Result<()> {
    let files = &space.files;
    let name = files.manifest().name.clone();
    let root = real(files.root());
    if is_scratch(&machine::data_dir()?, &root) {
        return Err(Fail::refused(
            "this is the app's scratch space, so it cannot be deleted from the command line",
        )
        .into());
    }
    let counts = counts(files);
    out.confirm(&format!(
        "Delete workspace \"{name}\" ({}, {}) at {}? Files go to the system trash; secrets, history and drafts on this machine are erased.",
        plural(&counts["collections"], "collection"), plural(&counts["environments"], "environment"), root.display()
    ))
    .await?;
    let bin = env::var_os(BIN)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from);
    if bin.is_none() && !trash::has_system_bin() {
        return Err(
            Fail::refused("this machine has no usable trash, so nothing was deleted").into(),
        );
    }
    trash::throw_away(&own_paths(&root), bin.as_deref())?;
    if let Some(db) = space.db()? {
        let id = space.local_id(db)?;
        db.erase_workspace(id)?;
        let _ = fs::remove_dir_all(trash::folder(&machine::data_dir()?, id));
    }
    // Keep the folder when the user's files remain in it; drop it when empty.
    let kept = fs::remove_dir(&root).is_err();
    let json = json!({"name": name, "path": root.display().to_string(), "folderKept": kept});
    out.emit(&json, || {
        let rest = match kept {
            true => format!(". Other files in {} are untouched", root.display()),
            false => String::new(),
        };
        format!("Deleted workspace \"{name}\"{rest}")
    })
}

fn add(dir: &Path, out: &Out) -> Result<()> {
    if !Workspace::is_workspace(dir) {
        return Err(Fail::not_found(format!(
            "{}: not an s1post workspace. Create one with s1post init {}",
            dir.display(),
            dir.display()
        ))
        .into());
    }
    let files = Workspace::open(real(dir)).with_context(|| dir.display().to_string())?;
    let db = vault::open_or_create()?;
    let space = Space::of(files);
    let already = is_listed(&space)?;
    register(&db, &space.files)?;
    let name = &space.files.manifest().name;
    let path = space.files.root().display().to_string();
    let json = json!({"name": name, "path": path, "alreadyAdded": already});
    out.emit(&json, || match already {
        true => format!("\"{name}\" is already in the app's list"),
        false => format!("Added \"{name}\" to the app's list"),
    })
}

fn forget(place: &str, out: &Out) -> Result<()> {
    let db = vault::open()?;
    let wanted = find::folded(place);
    let target = Path::new(place);
    let target = target.exists().then(|| real(target));
    let found: Vec<WorkspaceRow> = space::known(db.as_ref())?
        .into_iter()
        .filter(|row| match &target {
            Some(target) => real(Path::new(&row.path)) == *target,
            None => find::folded(&row.name) == wanted || find::folded(&row.path) == wanted,
        })
        .collect();
    let row = match found.as_slice() {
        [only] => only,
        [] => {
            return Err(
                Fail::not_found(format!("no workspace in the app matches \"{place}\"")).into(),
            );
        }
        many => {
            let paths: Vec<_> = many.iter().map(|row| row.path.as_str()).collect();
            return Err(Fail::new(
                Code::Ambiguous,
                format!(
                    "several workspaces are named \"{place}\", give the folder:\n  {}",
                    paths.join("\n  ")
                ),
            )
            .into());
        }
    };
    if let Some(db) = &db {
        let same = db.workspaces()?.into_iter();
        for one in same.filter(|one| one.path == row.path) {
            db.list_workspace(&one.id, false)?;
        }
    }
    let name = &row.name;
    let json = json!({"name": name, "path": row.path, "alreadyForgotten": !row.listed});
    out.emit(&json, || {
        format!(
            "Removed \"{name}\" from the app's list. The files are still at {}",
            row.path
        )
    })
}
