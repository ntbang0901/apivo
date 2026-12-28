//! Every change of an import goes through here, so failure midway or undo returns to how it was.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use s1post_local::{ChangeKind, EnvFile, SecretInfo};
use s1post_store::{Doc, HeaderPreset, Place, Removed, RunConfig, Tree, VariableDoc, Workspace};
use serde_json::Value;

use s1post_shared::{
    import::{data, writer},
    presets,
};

use super::env_file::{self, Snapshot};
use crate::{ApiError, AppEvent, ctx::Ctx, domain::trash};

/// A finished import, enough to restore everything.
pub(super) struct Done {
    pub space: String,
    steps: Vec<Step>,
}

impl Done {
    /// This import replaced an item that `earlier` added.
    pub fn replaced(&self, earlier: &Self) -> bool {
        self.space == earlier.space
            && self.steps.iter().any(|step| match step {
                Step::Removed { item, .. } => earlier
                    .steps
                    .iter()
                    .any(|step| matches!(step, Step::Added(id) if *id == item.id)),
                _ => false,
            })
    }
}

enum Step {
    Added(String),
    Removed {
        item: Removed,
        trash: String,
    },
    Edited {
        id: String,
        before: Vec<VariableDoc>,
        after: Vec<VariableDoc>,
    },
    /// IDs of header presets added.
    Presets(Vec<String>),
    /// A run setup added to an existing collection.
    Runs {
        id: String,
        added: Vec<RunConfig>,
    },
    Valued {
        scope: String,
        name: String,
        before: Held,
        after: Held,
    },
    Watched {
        environment: String,
        before: Option<(EnvFile, Snapshot)>,
        after: (String, Snapshot),
    },
    Written {
        place: PathBuf,
        text: String,
    },
}

/// This machine's own value of a variable.
#[derive(Clone, Default, PartialEq)]
struct Held {
    plain: Option<Option<Value>>,
    secret: Option<String>,
}

/// The workbench of one import: every change records how to revert it.
pub(super) struct Desk<'a> {
    pub files: &'a mut Workspace,
    ctx: &'a Ctx,
    trash: &'a Path,
    steps: Vec<Step>,
    touched: Touched,
}

#[derive(Default)]
struct Touched {
    scopes: BTreeSet<String>,
    trash: bool,
    env_files: bool,
    manifest: bool,
}

/// Does one whole step: on any failure what came before is restored.
pub(super) async fn run<T: Send + 'static>(
    ctx: &Ctx,
    work: impl FnOnce(&mut Desk) -> Result<T, ApiError> + Send + 'static,
) -> Result<(T, Done), ApiError> {
    let space = ctx.space()?.id.clone();
    let result = at_desk(ctx, vec![], |desk| {
        work(desk).map_err(|error| match desk.revert(true) {
            Ok(()) => error,
            Err(again) => ApiError {
                message: format!(
                    "{}. Could not restore the previous state: {}",
                    error.message, again.message
                ),
                ..error
            },
        })
    });
    let (result, steps) = result.await?;
    Ok((result?, Done { space, steps }))
}

/// Restores everything to before the import. What cannot be done is returned to try again.
pub(super) async fn undo(ctx: &Ctx, done: Done) -> Result<(), (ApiError, Option<Done>)> {
    let Done { space, steps } = done;
    let result = at_desk(ctx, steps, |desk| {
        let is_lost =
            |step: &Step| matches!(step, Step::Removed { item, .. } if !item.path.exists());
        if desk.steps.iter().any(is_lost) {
            return Err(ApiError::refused(
                "cannot undo, because the previous version is no longer in the trash",
            ));
        }
        desk.revert(false)
    });
    match result.await {
        Err(error) => Err((error, None)),
        Ok((Err(error), steps)) => Err((error, Some(Done { space, steps }))),
        Ok((Ok(()), _)) => Ok(()),
    }
}

async fn at_desk<T: Send + 'static>(
    ctx: &Ctx,
    steps: Vec<Step>,
    work: impl FnOnce(&mut Desk) -> Result<T, ApiError> + Send + 'static,
) -> Result<(Result<T, ApiError>, Vec<Step>), ApiError> {
    let trash: PathBuf = trash::folder(ctx)?;
    let caller = ctx.clone();
    // Undoing an import is not another import.
    let reason = steps.is_empty().then_some(ChangeKind::Imported);
    let (result, steps, touched) = ctx
        .files_as(reason, move |files| {
            let mut desk = Desk {
                files,
                ctx: &caller,
                trash: &trash,
                steps,
                touched: Touched::default(),
            };
            let result = work(&mut desk);
            Ok((result, desk.steps, desk.touched))
        })
        .await?;
    if touched.manifest {
        ctx.emit(AppEvent::WorkspaceChanged);
    }
    if !touched.scopes.is_empty() {
        let scopes = touched.scopes.into_iter().collect();
        ctx.emit(AppEvent::ValuesChanged { scopes });
    }
    if touched.trash {
        trash::announce(&ctx.app);
    }
    if touched.env_files {
        env_file::watch(&ctx.app, ctx.space()?);
        ctx.emit(AppEvent::EnvFilesChanged);
    }
    Ok((result, steps))
}

impl Desk<'_> {
    pub fn insert(&mut self, tree: &Tree, place: &Place) -> Result<String, ApiError> {
        let id = self.files.insert(tree, place)?;
        self.steps.push(Step::Added(id.clone()));
        Ok(id)
    }

    /// Replaces an item with a new version that keeps the old ID and position, so open tabs,
    /// history and local values still match.
    pub fn replace(&mut self, id: &str, tree: &Tree) -> Result<String, ApiError> {
        let (item, trash) = self.throw(id)?;
        let place = item.place.clone();
        self.steps.push(Step::Removed { item, trash });
        let tree = Tree {
            id: id.to_owned(),
            ..tree.clone()
        };
        self.insert(&tree, &place)
    }

    /// Moves an item to the app trash. Also returns its ID there.
    fn throw(&mut self, id: &str) -> Result<(Removed, String), ApiError> {
        let (mut thrown, failure) = trash::throw(self.files, &[id.to_owned()], self.trash);
        if let Some(error) = failure {
            return Err(error.into());
        }
        let recorded = trash::record(self.ctx, &thrown);
        let item = thrown.remove(0).removed;
        match recorded {
            Ok(mut ids) => {
                self.touched.trash = true;
                Ok((item, ids.remove(0)))
            }
            // If it cannot be recorded the trash does not show it, so restore it at once.
            Err(error) => {
                self.files.restore(&item, &item.place)?;
                Err(error)
            }
        }
    }

    /// Variables declared in an environment or collection.
    pub fn variables(&self, id: &str) -> Result<Vec<VariableDoc>, ApiError> {
        Ok(match self.files.get(id)?.doc.as_ref() {
            Doc::Environment(doc) => doc.variables.clone(),
            Doc::Collection(doc) => doc.variables.clone(),
            Doc::Folder(_)
            | Doc::Request(_)
            | Doc::Dataset(_)
            | Doc::WebSocket(_)
            | Doc::Grpc(_)
            | Doc::Mock(_) => vec![],
        })
    }

    pub fn set_variables(&mut self, id: &str, after: Vec<VariableDoc>) -> Result<(), ApiError> {
        let before = self.variables(id)?;
        if before == after {
            return Ok(());
        }
        self.write_variables(id, after.clone())?;
        self.steps.push(Step::Edited {
            id: id.to_owned(),
            before,
            after,
        });
        Ok(())
    }

    /// Returns the number of header presets added.
    pub fn add_presets(&mut self, incoming: &[HeaderPreset]) -> Result<usize, ApiError> {
        if incoming.is_empty() {
            return Ok(0);
        }
        self.files.reload_manifest()?;
        let mut manifest = self.files.manifest().clone();
        let added = presets::add_missing(&mut manifest.header_presets, incoming);
        let count = added.len();
        if count > 0 {
            self.files.set_manifest(manifest)?;
            self.steps.push(Step::Presets(added));
            self.touched.manifest = true;
        }
        Ok(count)
    }

    /// Adds a run setup to an existing collection. An existing name gets `from` appended.
    pub fn add_runs(
        &mut self,
        id: &str,
        mut added: Vec<RunConfig>,
        from: &str,
    ) -> Result<(), ApiError> {
        if added.is_empty() {
            return Ok(());
        }
        self.edit_runs(id, |runs| {
            for run in &mut added {
                if runs.iter().any(|one| one.name == run.name) {
                    run.name = format!("{} ({from})", run.name);
                }
                runs.push(run.clone());
            }
        })?;
        let id = id.to_owned();
        self.steps.push(Step::Runs { id, added });
        Ok(())
    }

    fn edit_runs(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Vec<RunConfig>),
    ) -> Result<(), ApiError> {
        let mut doc = self.files.get(id)?.doc.as_ref().clone();
        if let Doc::Collection(doc) = &mut doc {
            change(&mut doc.runs);
        }
        self.files.save(id, doc, None)?;
        Ok(())
    }

    fn write_variables(&mut self, id: &str, variables: Vec<VariableDoc>) -> Result<(), ApiError> {
        let mut doc = self.files.get(id)?.doc.as_ref().clone();
        match &mut doc {
            Doc::Environment(doc) => doc.variables = variables,
            Doc::Collection(doc) => doc.variables = variables,
            Doc::Folder(_)
            | Doc::Request(_)
            | Doc::Dataset(_)
            | Doc::WebSocket(_)
            | Doc::Grpc(_)
            | Doc::Mock(_) => {}
        }
        self.files.save(id, doc, None)?;
        Ok(())
    }

    /// This machine's own value. Secret variables go to the encrypted store.
    pub fn set_value(
        &mut self,
        scope: &str,
        name: &str,
        value: &Value,
        secret: bool,
    ) -> Result<(), ApiError> {
        self.hold(scope, name, |before| {
            if secret {
                let text = s1post_core::value_to_text(value);
                Held {
                    plain: None,
                    secret: Some(text),
                }
            } else {
                Held {
                    plain: Some(Some(value.clone())),
                    secret: before.secret.clone(),
                }
            }
        })?;
        if secret {
            let space = &self.ctx.space()?.id;
            self.ctx.db().forget_local_value(space, scope, name)?;
        }
        self.ctx.set_value(scope, name, value, secret)
    }

    pub fn forget_value(&mut self, scope: &str, name: &str) -> Result<(), ApiError> {
        self.hold(scope, name, |_| Held::default())?;
        self.put_back(scope, name, &Held::default())
    }

    /// Remembers the current and the new value before writing.
    fn hold(
        &mut self,
        scope: &str,
        name: &str,
        after: impl FnOnce(&Held) -> Held,
    ) -> Result<(), ApiError> {
        let before = self.held(scope, name)?;
        self.steps.push(Step::Valued {
            scope: scope.to_owned(),
            name: name.to_owned(),
            after: after(&before),
            before,
        });
        self.touched.scopes.insert(scope.to_owned());
        Ok(())
    }

    fn held(&self, scope: &str, name: &str) -> Result<Held, ApiError> {
        let space = &self.ctx.space()?.id;
        Ok(Held {
            plain: self.ctx.db().local_value(space, scope, name)?,
            secret: self.ctx.secret(scope, name)?,
        })
    }

    fn put_back(&self, scope: &str, name: &str, held: &Held) -> Result<(), ApiError> {
        let db = self.ctx.db();
        let space = &self.ctx.space()?.id;
        match &held.plain {
            Some(value) => db.set_local_value(space, scope, name, value.as_ref())?,
            None => db.forget_local_value(space, scope, name)?,
        }
        let owner = self.ctx.secret_owner(scope)?;
        match &held.secret {
            Some(text) => {
                db.put_secret(
                    self.ctx.app.key()?,
                    &owner,
                    name,
                    text,
                    &SecretInfo::default(),
                )?;
            }
            None => db.remove_secret(&owner, name)?,
        }
        Ok(())
    }

    /// Adds a data file to the workspace. Returns the path from the workspace root, which may
    /// differ from `path`.
    pub fn add_file(&mut self, path: &str, text: &str) -> Result<String, ApiError> {
        let (name, created) = data::add(self.files.root(), path, text).map_err(|error| {
            ApiError::refused(format!("could not write the file {path}: {error}"))
        })?;
        if let Some(place) = created {
            self.steps.push(Step::Written {
                place,
                text: text.to_owned(),
            });
        }
        Ok(name)
    }

    /// Remembers the `.env` file this environment takes values from.
    pub fn watch(&mut self, file: EnvFile, snapshot: &Snapshot) -> Result<(), ApiError> {
        self.steps.push(Step::Watched {
            environment: file.environment.clone(),
            before: env_file::saved(self.ctx, &file.environment)?,
            after: (file.path.clone(), snapshot.clone()),
        });
        self.touched.env_files = true;
        env_file::save(self.ctx, &file, snapshot)
    }

    /// Reverses the steps, last first. `discard` deletes what was added. Otherwise it goes to the
    /// trash, and values the user edited since are left alone.
    fn revert(&mut self, discard: bool) -> Result<(), ApiError> {
        while let Some(step) = self.steps.pop() {
            if let Err(error) = self.revert_step(&step, discard) {
                self.steps.push(step);
                return Err(error);
            }
        }
        Ok(())
    }

    fn revert_step(&mut self, step: &Step, discard: bool) -> Result<(), ApiError> {
        match step {
            // The user already deleted it.
            Step::Added(id) if self.files.get(id).is_err() => {}
            Step::Added(id) if discard => {
                let item = self.files.remove(id, self.trash)?;
                let _ = std::fs::remove_dir_all(item.path.parent().unwrap_or(&item.path));
            }
            Step::Added(id) => drop(self.throw(id)?),
            Step::Removed { item, trash } => {
                self.files.restore(item, &item.place)?;
                self.ctx.db().remove_trash(trash)?;
                self.touched.trash = true;
            }
            Step::Edited { id, before, after } => match self.variables(id) {
                Ok(now) => self.write_variables(id, undone(now, before, after))?,
                Err(_) if !discard => {}
                Err(error) => return Err(error),
            },
            Step::Presets(added) => {
                self.files.reload_manifest()?;
                let mut manifest = self.files.manifest().clone();
                manifest
                    .header_presets
                    .retain(|preset| !added.contains(&preset.id));
                self.files.set_manifest(manifest)?;
                self.touched.manifest = true;
            }
            // The collection was deleted, or the user edited that run setup.
            Step::Runs { id, .. } if self.files.get(id).is_err() => {}
            Step::Runs { id, added } => {
                self.edit_runs(id, |runs| runs.retain(|run| !added.contains(run)))?;
            }
            Step::Valued {
                scope,
                name,
                before,
                after,
            } => {
                if discard || self.held(scope, name)? == *after {
                    self.put_back(scope, name, before)?;
                    self.touched.scopes.insert(scope.clone());
                }
            }
            Step::Watched {
                environment,
                before,
                after,
            } => {
                // The file stamp changes on every save, so only paths and values are compared.
                let now =
                    env_file::saved(self.ctx, environment)?.map(|(file, now)| (file.path, now));
                if !discard && now.as_ref() != Some(after) {
                    return Ok(());
                }
                match before {
                    Some((file, snapshot)) => env_file::save(self.ctx, file, snapshot)?,
                    None => env_file::drop_saved(self.ctx, environment)?,
                }
                self.touched.env_files = true;
            }
            Step::Written { place, text } => data::remove(place, text).map_err(|error| {
                ApiError::refused(format!(
                    "could not delete the file {}: {error}",
                    place.display()
                ))
            })?,
        }
        Ok(())
    }
}

/// Restores variables the import changed, keeping what the user edited afterwards.
fn undone(
    now: Vec<VariableDoc>,
    before: &[VariableDoc],
    after: &[VariableDoc],
) -> Vec<VariableDoc> {
    let old = |name: &str| before.iter().find(|one| one.name == name).cloned();
    let gone: Vec<VariableDoc> = before
        .iter()
        .filter(|one| !after.iter().chain(&now).any(|other| other.name == one.name))
        .cloned()
        .collect();
    let kept = now.into_iter().filter_map(|one| {
        let is_ours = after.contains(&one) && !before.contains(&one);
        if is_ours { old(&one.name) } else { Some(one) }
    });
    kept.chain(gone).collect()
}

impl writer::Desk for Desk<'_> {
    type Error = ApiError;

    fn files(&self) -> &Workspace {
        self.files
    }

    fn insert(&mut self, tree: &Tree, place: &Place) -> Result<String, ApiError> {
        Desk::insert(self, tree, place)
    }

    fn replace(&mut self, id: &str, tree: &Tree) -> Result<String, ApiError> {
        Desk::replace(self, id, tree)
    }

    fn set_variables(&mut self, id: &str, after: Vec<VariableDoc>) -> Result<(), ApiError> {
        Desk::set_variables(self, id, after)
    }

    fn add_runs(&mut self, id: &str, added: Vec<RunConfig>, from: &str) -> Result<(), ApiError> {
        Desk::add_runs(self, id, added, from)
    }

    fn add_presets(&mut self, incoming: &[HeaderPreset]) -> Result<usize, ApiError> {
        Desk::add_presets(self, incoming)
    }

    fn set_value(
        &mut self,
        scope: &str,
        name: &str,
        value: &Value,
        secret: bool,
    ) -> Result<(), ApiError> {
        Desk::set_value(self, scope, name, value, secret)
    }

    fn forget_value(&mut self, scope: &str, name: &str) -> Result<(), ApiError> {
        Desk::forget_value(self, scope, name)
    }

    fn own_value(
        &self,
        scope: &str,
        name: &str,
        secret: bool,
    ) -> Result<Option<Option<Value>>, ApiError> {
        if secret {
            let found = self.ctx.secret(scope, name)?;
            return Ok(found.map(|text| Some(text.into())));
        }
        let space = &self.ctx.space()?.id;
        Ok(self.ctx.db().local_value(space, scope, name)?)
    }

    fn add_file(&mut self, path: &str, text: &str) -> Result<String, ApiError> {
        Desk::add_file(self, path, text)
    }

    fn watch(&mut self, file: EnvFile, seen: &[VariableDoc]) -> Result<(), ApiError> {
        Desk::watch(self, file, &Snapshot::new(seen))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undoing_leaves_later_edits_alone() {
        let list = |rows: &[(&str, &str)]| -> Vec<VariableDoc> {
            rows.iter()
                .map(|(name, value)| VariableDoc::new(*name, *value))
                .collect()
        };
        let before = list(&[("a", "1"), ("b", "1"), ("c", "1")]);
        let after = list(&[("a", "2"), ("b", "2"), ("mới", "2")]);
        let now = list(&[("a", "2"), ("b", "sửa tay"), ("mới", "2"), ("d", "thêm")]);
        assert_eq!(
            undone(now, &before, &after),
            list(&[("a", "1"), ("b", "sửa tay"), ("d", "thêm"), ("c", "1")])
        );
    }
}
