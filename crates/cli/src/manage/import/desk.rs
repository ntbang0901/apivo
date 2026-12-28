//! Writes one import straight into the workspace. A failure midway undoes what was written.

use std::path::PathBuf;

use s1post_local::{EnvFile, SecretInfo};
use s1post_shared::{
    Error,
    import::{data, writer},
    presets,
    trash::{self, Thrown},
    values::secret_owner,
};
use s1post_store::{Doc, GLOBALS, HeaderPreset, Place, RunConfig, Tree, VariableDoc, Workspace};
use serde_json::Value;

use crate::manage::space::Space;

pub struct Desk<'a> {
    space: &'a mut Space,
    /// Trash for the replaced versions.
    bin: PathBuf,
    skip_secrets: bool,
    /// Secret variables whose value could not be stored: (where declared, name).
    pub skipped: Vec<(String, String)>,
    steps: Vec<Step>,
}

enum Step {
    Added(String),
    Replaced(Box<Thrown>, Option<String>),
    Variables(String, Vec<VariableDoc>),
    Runs(String, Vec<RunConfig>),
    /// IDs of the header presets that were added.
    Presets(Vec<String>),
    Written(PathBuf, String),
    Value {
        scope: String,
        name: String,
        plain: Option<Option<Value>>,
        secret: Option<String>,
    },
}

impl<'a> Desk<'a> {
    pub fn new(space: &'a mut Space, bin: PathBuf, skip_secrets: bool) -> Self {
        Self {
            space,
            bin,
            skip_secrets,
            skipped: vec![],
            steps: vec![],
        }
    }

    /// Undoes in reverse order. A step that cannot be undone does not stop the rest.
    pub fn revert(&mut self) -> Result<(), Error> {
        let mut failure = None;
        while let Some(step) = self.steps.pop() {
            if let Err(error) = self.revert_step(step) {
                failure.get_or_insert(error);
            }
        }
        failure.map_or(Ok(()), Err)
    }

    fn revert_step(&mut self, step: Step) -> Result<(), Error> {
        match step {
            Step::Added(id) => {
                let item = self.space.files.remove(&id, &self.bin)?;
                let _ = std::fs::remove_dir_all(item.path.parent().unwrap_or(&item.path));
            }
            Step::Replaced(thrown, record) => {
                let removed = &thrown.removed;
                self.space.files.restore(removed, &removed.place)?;
                if let (Some(record), Some(db)) = (record, self.space.db().map_err(wrap)?) {
                    db.remove_trash(&record)?;
                }
            }
            Step::Variables(id, before) => self.write_variables(&id, before)?,
            Step::Runs(id, before) => self.write_runs(&id, before)?,
            Step::Presets(ids) => {
                let files = &mut self.space.files;
                files.reload_manifest()?;
                let mut manifest = files.manifest().clone();
                manifest.header_presets.retain(|one| !ids.contains(&one.id));
                files.set_manifest(manifest)?;
            }
            Step::Written(place, text) => {
                data::remove(&place, &text).map_err(|error| Error::internal(error.to_string()))?
            }
            Step::Value {
                scope,
                name,
                plain,
                secret,
            } => {
                let db = self.space.keeper().map_err(wrap)?;
                let workspace = self.space.local_id(db).map_err(wrap)?;
                match &plain {
                    Some(value) => {
                        db.set_local_value(workspace, &scope, &name, value.as_ref())?;
                    }
                    None => db.forget_local_value(workspace, &scope, &name)?,
                }
                let owner = secret_owner(workspace, &scope);
                match &secret {
                    Some(text) => {
                        let info = SecretInfo::default();
                        db.put_secret(db.key()?, &owner, &name, text, &info)?;
                    }
                    None => db.remove_secret(&owner, &name)?,
                }
            }
        }
        Ok(())
    }

    /// Remembers the current local value before overwriting or dropping it.
    fn hold(&mut self, scope: &str, name: &str) -> Result<(), Error> {
        let Some(db) = self.space.db().map_err(wrap)? else {
            return Ok(());
        };
        let values = self.space.values(db).map_err(wrap)?;
        let step = Step::Value {
            scope: scope.to_owned(),
            name: name.to_owned(),
            plain: db.local_value(values.workspace, scope, name)?,
            secret: values.secret(scope, name)?,
        };
        self.steps.push(step);
        Ok(())
    }

    fn write_variables(&mut self, id: &str, variables: Vec<VariableDoc>) -> Result<(), Error> {
        let mut doc = self.space.files.get(id)?.doc.as_ref().clone();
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
        self.space.files.save(id, doc, None)?;
        Ok(())
    }

    fn write_runs(&mut self, id: &str, runs: Vec<RunConfig>) -> Result<(), Error> {
        let mut doc = self.space.files.get(id)?.doc.as_ref().clone();
        if let Doc::Collection(doc) = &mut doc {
            doc.runs = runs;
        }
        self.space.files.save(id, doc, None)?;
        Ok(())
    }
}

/// Errors of the shared commands go through `Writer`, which only knows the shared crate's errors.
fn wrap(error: anyhow::Error) -> Error {
    Error::refused(format!("{error:#}"))
}

impl writer::Desk for Desk<'_> {
    type Error = Error;

    fn files(&self) -> &Workspace {
        &self.space.files
    }

    fn insert(&mut self, tree: &Tree, place: &Place) -> Result<String, Error> {
        let id = self.space.files.insert(tree, place)?;
        self.steps.push(Step::Added(id.clone()));
        Ok(id)
    }

    fn replace(&mut self, id: &str, tree: &Tree) -> Result<String, Error> {
        let (mut thrown, failure) =
            trash::throw(&mut self.space.files, &[id.to_owned()], &self.bin);
        if let Some(error) = failure {
            return Err(error.into());
        }
        let record = match self.space.db().map_err(wrap)? {
            Some(db) => {
                let workspace = self.space.local_id(db).map_err(wrap)?;
                trash::record(db, workspace, &thrown)?.pop()
            }
            None => None,
        };
        let one = thrown.remove(0);
        let place = one.removed.place.clone();
        self.steps.push(Step::Replaced(Box::new(one), record));
        let tree = Tree {
            id: id.to_owned(),
            ..tree.clone()
        };
        self.insert(&tree, &place)
    }

    fn set_variables(&mut self, id: &str, after: Vec<VariableDoc>) -> Result<(), Error> {
        let before = self.variables(id)?;
        if before != after {
            self.write_variables(id, after)?;
            self.steps.push(Step::Variables(id.to_owned(), before));
        }
        Ok(())
    }

    fn add_runs(&mut self, id: &str, added: Vec<RunConfig>, from: &str) -> Result<(), Error> {
        let Doc::Collection(doc) = self.space.files.get(id)?.doc.as_ref() else {
            return Ok(());
        };
        if added.is_empty() {
            return Ok(());
        }
        let before = doc.runs.clone();
        let mut runs = before.clone();
        for mut run in added {
            if runs.iter().any(|one| one.name == run.name) {
                run.name = format!("{} ({from})", run.name);
            }
            runs.push(run);
        }
        self.write_runs(id, runs)?;
        self.steps.push(Step::Runs(id.to_owned(), before));
        Ok(())
    }

    fn add_presets(&mut self, incoming: &[HeaderPreset]) -> Result<usize, Error> {
        if incoming.is_empty() {
            return Ok(0);
        }
        let files = &mut self.space.files;
        files.reload_manifest()?;
        let mut manifest = files.manifest().clone();
        let added = presets::add_missing(&mut manifest.header_presets, incoming);
        let count = added.len();
        if count > 0 {
            files.set_manifest(manifest)?;
            self.steps.push(Step::Presets(added));
        }
        Ok(count)
    }

    fn set_value(
        &mut self,
        scope: &str,
        name: &str,
        value: &Value,
        secret: bool,
    ) -> Result<(), Error> {
        if secret && self.skip_secrets {
            let at = match scope {
                GLOBALS => "globals".to_owned(),
                id => self.space.files.get(id)?.doc.name().to_owned(),
            };
            self.skipped.push((at, name.to_owned()));
            return Ok(());
        }
        let db = self.space.keeper().map_err(wrap)?;
        self.space.remember(db).map_err(wrap)?;
        self.hold(scope, name)?;
        let db = self.space.keeper().map_err(wrap)?;
        let values = self.space.values(db).map_err(wrap)?;
        if secret {
            db.forget_local_value(values.workspace, scope, name)?;
        }
        values.set(scope, name, value, secret)?;
        Ok(())
    }

    fn own_value(
        &self,
        scope: &str,
        name: &str,
        secret: bool,
    ) -> Result<Option<Option<Value>>, Error> {
        let Some(db) = self.space.db().map_err(wrap)? else {
            return Ok(None);
        };
        let values = self.space.values(db).map_err(wrap)?;
        if secret {
            let found = values.secret(scope, name)?;
            return Ok(found.map(|text| Some(text.into())));
        }
        Ok(db.local_value(values.workspace, scope, name)?)
    }

    fn forget_value(&mut self, scope: &str, name: &str) -> Result<(), Error> {
        self.hold(scope, name)?;
        let Some(db) = self.space.db().map_err(wrap)? else {
            return Ok(());
        };
        let workspace = self.space.local_id(db).map_err(wrap)?;
        db.forget_local_value(workspace, scope, name)?;
        db.remove_secret(&secret_owner(workspace, scope), name)?;
        Ok(())
    }

    fn add_file(&mut self, path: &str, text: &str) -> Result<String, Error> {
        let (name, created) = data::add(self.space.files.root(), path, text)
            .map_err(|error| Error::refused(format!("cannot write file {path}: {error}")))?;
        if let Some(place) = created {
            self.steps.push(Step::Written(place, text.to_owned()));
        }
        Ok(name)
    }

    fn watch(&mut self, _: EnvFile, _: &[VariableDoc]) -> Result<(), Error> {
        Err(Error::refused("only the app can watch a .env file"))
    }
}
