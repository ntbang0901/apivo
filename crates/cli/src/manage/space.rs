//! Which workspace the command works on, and the data it has on this machine.

use std::{
    cell::OnceCell,
    collections::HashSet,
    env,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use apivo_local::{ChangeKind, Db, WorkspaceRow, now};
use apivo_shared::{
    changes::Shadow,
    values::Values,
    workspace::{is_scratch, local_id, real},
};
use apivo_store::Workspace;

use super::{
    find,
    turn::{self, Turn},
};
use crate::{
    fail::{Code, Fail},
    machine, vault,
    workspace::root_of,
};

pub struct Space {
    pub files: Workspace,
    db: OnceCell<Db>,
    id: OnceCell<String>,
    turn: Option<Turn>,
}

/// The folder `apivo init` creates in a repo that holds other files.
pub const HOME_IN_REPO: &str = "apivo";
/// The same folder as made under the earlier name of the app; repos keep it.
const EARLIER_HOME_IN_REPO: &str = "s1post";

/// The places in a project where `init` may have put its workspace.
pub fn homes(project: &Path) -> [PathBuf; 2] {
    [HOME_IN_REPO, EARLIER_HOME_IN_REPO].map(|name| project.join(name))
}

/// The workspace holding this folder, or the one `init` placed in the project holding it.
pub fn root_from(here: &Path) -> Option<PathBuf> {
    let own = root_of(here).map(Path::to_owned);
    own.or_else(|| {
        let beside = here.ancestors().flat_map(homes);
        beside.into_iter().find(|dir| Workspace::is_workspace(dir))
    })
}

/// Without the app's store, create one only when the user is present or has said where it goes.
pub fn may_create_store() -> bool {
    let asked = apivo_core::env_var("DATA").is_some();
    asked || io::stdin().is_terminal()
}

/// The workspace a command means: `--workspace`, otherwise the one holding the current folder, or
/// holding the path just typed.
pub fn open(chosen: Option<&str>, typed: Option<&str>) -> Result<Space> {
    open_at(&root(chosen, typed)?)
}

/// Like `open`, and holds the edit turn until the `Space` is dropped.
pub fn open_to_edit(chosen: Option<&str>, typed: Option<&str>) -> Result<Space> {
    edit_at(&root(chosen, typed)?)
}

pub fn edit_at(root: &Path) -> Result<Space> {
    // Take the turn before reading, to see what the previous command just wrote.
    let turn = turn::wait(root);
    let mut space = open_at(root)?;
    space.turn = turn;
    Ok(space)
}

fn open_at(root: &Path) -> Result<Space> {
    let files = Workspace::open(root).with_context(|| root.display().to_string())?;
    Ok(Space::of(files))
}

fn root(chosen: Option<&str>, typed: Option<&str>) -> Result<PathBuf> {
    match chosen {
        Some(chosen) => named(chosen),
        None => {
            let here = env::current_dir().context("cannot determine the current folder")?;
            let beside = |typed: &str| {
                let place = Path::new(typed);
                place.exists().then(|| real(place))
            };
            let found = root_from(&here).or_else(|| {
                let place = typed.and_then(beside)?;
                root_of(&place).map(Path::to_owned)
            });
            found.ok_or_else(|| {
                Fail::not_found(
                    "this folder is not inside a workspace. Add --workspace <FOLDER|NAME>, or create one with apivo init",
                )
                .into()
            })
        }
    }
}

/// The workspaces the app knows on this machine, without its scratch space.
pub fn known(db: Option<&Db>) -> Result<Vec<WorkspaceRow>> {
    let Some(db) = db else {
        return Ok(vec![]);
    };
    let data = machine::data_dir()?;
    let mut rows = db.workspaces()?;
    // A folder deleted and recreated leaves two rows with one path. The most recently opened comes first.
    let mut seen = HashSet::new();
    rows.retain(|row| !is_scratch(&data, Path::new(&row.path)) && seen.insert(row.path.clone()));
    Ok(rows)
}

/// `--workspace` is a folder, or the name of a workspace the app has opened on this machine.
fn named(chosen: &str) -> Result<PathBuf> {
    let path = Path::new(chosen);
    if path.exists() {
        let path = real(path);
        return match root_of(&path) {
            Some(root) => Ok(root.to_owned()),
            None => Err(Fail::not_found(format!("{chosen}: not an apivo workspace")).into()),
        };
    }
    let rows = known(vault::open()?.as_ref())?;
    let wanted = find::folded(chosen);
    let mut found: Vec<_> = rows
        .into_iter()
        .filter(|row| row.listed && find::folded(&row.name) == wanted)
        .filter(|row| Workspace::is_workspace(Path::new(&row.path)))
        .collect();
    match found.len() {
        0 => Err(Fail::not_found(format!(
            "no folder or workspace is named \"{chosen}\". List the names with apivo workspace list"
        ))
        .into()),
        1 => Ok(PathBuf::from(found.remove(0).path)),
        _ => {
            let paths: Vec<_> = found.iter().map(|row| row.path.clone()).collect();
            let mut fail = Fail::new(
                Code::Ambiguous,
                format!(
                    "several workspaces are named \"{chosen}\"; give the folder:\n  {}",
                    paths.join("\n  ")
                ),
            );
            fail.matches = found
                .iter()
                .map(|row| serde_json::json!({"id": row.id, "name": row.name, "path": row.path}))
                .collect();
            Err(fail.into())
        }
    }
}

impl Space {
    pub fn of(files: Workspace) -> Self {
        Self {
            files,
            db: OnceCell::new(),
            id: OnceCell::new(),
            turn: None,
        }
    }

    /// Data on this machine, if the app or an earlier command has created it.
    pub fn db(&self) -> Result<Option<&Db>> {
        if let Some(db) = self.db.get() {
            return Ok(Some(db));
        }
        Ok(vault::open()?.map(|db| self.db.get_or_init(|| db)))
    }

    /// The store for secret values. A machine without the app, such as CI, gets no store that
    /// nobody knows about.
    pub fn keeper(&self) -> Result<&Db> {
        if let Some(db) = self.db()? {
            return Ok(db);
        }
        if !may_create_store() {
            return Err(Fail::refused(
                "this machine has no app secret store, so the value cannot be stored. Pass it at run time with --env-var NAME=\"$VAR\", or set APIVO_DATA to create a store",
            )
            .into());
        }
        let db = vault::open_or_create()?;
        Ok(self.db.get_or_init(|| db))
    }

    /// The ID under which this machine's data for the workspace is kept.
    pub fn local_id(&self, db: &Db) -> Result<&str> {
        if self.id.get().is_none() {
            let id = local_id(db, &self.files)?;
            let _ = self.id.set(id);
        }
        Ok(self.id.get().map(String::as_str).unwrap_or_default())
    }

    /// Snapshot before a command edits files, to know the old version of each item afterwards.
    pub fn snapshot(&self) -> Shadow {
        Shadow::of(&self.files)
    }

    /// Records what the command changed in the local history, so the app can restore it and `workspace
    /// activity` can list it. A machine without the app has no history. A failed write leaves the command done.
    pub fn keep_history(&self, mut before: Shadow, reason: Option<ChangeKind>) {
        let versions = before.catch_up(&self.files, reason);
        if versions.is_empty() {
            return;
        }
        let kept = self.db().and_then(|db| {
            let Some(db) = db else {
                return Ok(());
            };
            // 0 keeps everything; the app prunes by its own setting.
            db.record_changes(self.local_id(db)?, &versions, now(), 0)?;
            self.remember(db)
        });
        if let Err(error) = kept {
            crate::note(&format!("Could not record the change history: {error:#}"));
        }
    }

    pub fn values<'a>(&'a self, db: &'a Db) -> Result<Values<'a>> {
        Ok(Values {
            db,
            workspace: self.local_id(db)?,
        })
    }

    /// Remember the workspace before storing anything for it, so the app opening this folder sees it.
    pub fn remember(&self, db: &Db) -> Result<()> {
        let id = self.local_id(db)?;
        if db.workspace(id)?.is_none() {
            let manifest = self.files.manifest();
            let root = real(self.files.root());
            db.remember_workspace(id, &manifest.id, &root.to_string_lossy(), &manifest.name)?;
        }
        Ok(())
    }
}
