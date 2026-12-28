//! Puts what was read into the workspace according to the user's choices.

mod clashes;
mod collections;
mod environments;

use std::collections::{BTreeMap, HashMap};

use s1post_exchange::{Bundle, DataFile, Note};
use s1post_local::EnvFile;
use s1post_store::{
    Doc, HeaderPreset, Kind, Place, RunConfig, StoreError, Tree, VariableDoc, Workspace,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

pub use environments::{EnvValue, fill};

use super::{
    note::Places,
    plan::{Plan, Row},
};
use crate::{Error, names::copy_name};

/// Where the changes of one import go through. The app remembers each step so it can be undone; the
/// command line writes directly.
pub trait Desk {
    type Error: From<Error> + From<StoreError>;

    fn files(&self) -> &Workspace;
    fn insert(&mut self, tree: &Tree, place: &Place) -> Result<String, Self::Error>;
    /// Replaces an item with a new version that keeps the old one's ID and position.
    fn replace(&mut self, id: &str, tree: &Tree) -> Result<String, Self::Error>;
    fn set_variables(&mut self, id: &str, after: Vec<VariableDoc>) -> Result<(), Self::Error>;
    /// Adds run setups to an existing collection. When a name is taken, `from` is added to it.
    fn add_runs(&mut self, id: &str, added: Vec<RunConfig>, from: &str) -> Result<(), Self::Error>;
    /// Returns the number of header presets added.
    fn add_presets(&mut self, incoming: &[HeaderPreset]) -> Result<usize, Self::Error>;
    /// Values that belong to this machine only. Secret variables go to the encrypted store.
    fn set_value(
        &mut self,
        scope: &str,
        name: &str,
        value: &Value,
        secret: bool,
    ) -> Result<(), Self::Error>;
    fn forget_value(&mut self, scope: &str, name: &str) -> Result<(), Self::Error>;
    /// The value this machine keeps for a variable: `None` is none, `Some(None)` removed by a script.
    fn own_value(
        &self,
        scope: &str,
        name: &str,
        secret: bool,
    ) -> Result<Option<Option<Value>>, Self::Error>;
    /// Adds a data file to the workspace. Returns its path from the workspace root, which may
    /// differ from `path`.
    fn add_file(&mut self, path: &str, text: &str) -> Result<String, Self::Error>;
    /// Watches the `.env` file this environment takes its values from.
    fn watch(&mut self, file: EnvFile, seen: &[VariableDoc]) -> Result<(), Self::Error>;

    /// Variables declared in an environment or a collection.
    fn variables(&self, id: &str) -> Result<Vec<VariableDoc>, Self::Error> {
        Ok(match self.files().get(id)?.doc.as_ref() {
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
}

/// What to import from one file and where to put it. A file missing from the list is not imported.
#[derive(Deserialize, TS)]
#[serde(default)]
#[ts(optional_fields)]
#[derive(Default)]
pub struct FileChoice {
    pub file: String,
    /// In the order of the collections in the plan.
    pub collections: Vec<Take>,
    pub environments: Vec<Take>,
    pub requests: bool,
    pub globals: TakeGlobals,
    /// The collection or folder that holds what is imported. A collection placed here becomes a
    /// folder.
    pub place: Option<String>,
    /// Name of the new collection that holds loose requests, when no existing place is chosen.
    pub group: Option<String>,
    pub dotenv: Option<DotenvChoice>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Take {
    #[default]
    Skip,
    /// Put next to the existing version, if there is one.
    Add,
    Replace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TakeGlobals {
    #[default]
    Skip,
    /// Only add variables that are not there yet.
    Missing,
    Overwrite,
}

/// A `.env` file after the user has looked at it and edited it.
#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub struct DotenvChoice {
    /// Name of the new environment, used when there is no `into`.
    pub name: String,
    pub into: Option<String>,
    pub variables: Vec<EnvValue>,
    pub watch: bool,
}

#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportDone {
    /// What was just added or replaced, in the order of the plan.
    pub items: Vec<ImportedItem>,
    /// Number of global variables added or changed.
    pub globals: usize,
    /// Number of header presets added.
    pub header_presets: usize,
    pub notes: Vec<DoneNote>,
    /// Number of notes left out of `notes` because there were too many.
    pub unlisted: usize,
}

#[derive(Serialize, TS)]
pub struct ImportedItem {
    pub id: String,
    pub kind: Kind,
    pub name: String,
}

#[derive(Serialize, TS)]
pub struct DoneNote {
    pub file: String,
    pub place: String,
    pub text: String,
    /// The item mentioned, when it is certain which one it is.
    pub item: Option<String>,
    /// The variable of `item` this is about, under the name it has now.
    pub variable: Option<String>,
}

/// Entries standing alone in the source, not in any collection.
fn lone(bundle: &Bundle) -> Vec<Doc> {
    let requests = bundle.requests.iter().cloned().map(Box::new);
    let requests = requests.map(Doc::Request);
    requests.chain(bundle.others.iter().cloned()).collect()
}

/// Whether this import stores any secret value, which means an encryption key is needed.
pub fn needs_key(plan: &Plan, choices: &[FileChoice]) -> bool {
    choices.iter().any(|choice| {
        let asked = choice
            .dotenv
            .as_ref()
            .is_some_and(|dotenv| dotenv.watch || dotenv.variables.iter().any(|one| one.secret));
        let row = plan.rows.iter().find(|row| row.id == choice.file);
        let bundle = row.and_then(|row| row.outcome.as_ref().ok());
        asked || bundle.is_some_and(has_secrets)
    })
}

fn has_secrets(bundle: &Bundle) -> bool {
    let is_secret = |variable: &VariableDoc| variable.secret;
    let in_collection = |tree: &Tree| match tree.doc.as_ref() {
        Doc::Collection(doc) => doc.variables.iter().any(is_secret),
        _ => false,
    };
    bundle.globals.iter().any(is_secret)
        || bundle
            .environments
            .iter()
            .any(|one| one.variables.iter().any(is_secret))
        || bundle.collections.iter().any(in_collection)
}

pub struct Writer<'d, D: Desk> {
    desk: &'d mut D,
    pub done: ImportDone,
    /// New IDs of the environments just imported, by old ID and by name within each file.
    environments: HashMap<String, String>,
    landed: Vec<Landed>,
    /// The file being imported, `None` for a collection gathering requests from several files.
    job: Option<usize>,
    /// Data files of the current file that had to be written under another name: name as read, name
    /// on disk.
    renamed: HashMap<String, String>,
}

/// An item that is now in the workspace, and the name it had in the file.
struct Landed {
    id: String,
    name: String,
    job: Option<usize>,
}

type Job<'p> = (&'p Row, &'p Bundle, &'p FileChoice);

impl<'d, D: Desk> Writer<'d, D> {
    pub fn new(desk: &'d mut D) -> Self {
        Self {
            desk,
            done: ImportDone::default(),
            environments: HashMap::new(),
            landed: vec![],
            job: None,
            renamed: HashMap::new(),
        }
    }

    pub fn write(&mut self, plan: &Plan, choices: &[FileChoice]) -> Result<(), D::Error> {
        let mut jobs: Vec<Job> = vec![];
        for choice in choices {
            let row = plan.rows.iter().find(|row| row.id == choice.file);
            let row =
                row.ok_or_else(|| Error::invalid("this file is no longer part of the import"))?;
            let bundle = row.outcome.as_ref();
            let bundle =
                bundle.map_err(|error| Error::refused(format!("{}: {error}", row.name)))?;
            jobs.push((row, bundle, choice));
        }
        let bundles = self.keep_values_apart(&jobs)?;
        let jobs: Vec<Job> = jobs
            .into_iter()
            .zip(&bundles)
            .map(|((row, _, choice), bundle)| (row, &**bundle, choice))
            .collect();
        // Collections refer to environments, including ones in other files, so environments go in
        // first.
        self.environments(&jobs, &plan.environment_names())?;
        let mut groups: BTreeMap<&str, Vec<Doc>> = BTreeMap::new();
        for (job, (row, bundle, choice)) in jobs.iter().enumerate() {
            self.job = Some(job);
            if choice.collections.iter().any(|take| *take != Take::Skip) {
                self.data_files(&row.name, &bundle.files)?;
            }
            for (tree, take) in bundle.collections.iter().zip(&choice.collections) {
                self.collection(tree, *take, choice.place.as_deref(), &row.name)?;
            }
            if choice.requests {
                match (&choice.place, &choice.group) {
                    (Some(place), _) => self.items(lone(bundle), place)?,
                    (None, Some(name)) => {
                        groups.entry(name.trim()).or_default().extend(lone(bundle));
                    }
                    (None, None) => {
                        return Err(Error::invalid("choose where to put the requests").into());
                    }
                }
            }
            self.globals(&bundle.globals, choice.globals)?;
            self.done.header_presets += self.desk.add_presets(&bundle.header_presets)?;
            if let Some(dotenv) = &choice.dotenv {
                self.dotenv(row, bundle, dotenv)?;
            }
        }
        self.job = None;
        for (name, requests) in groups {
            self.group(name, requests)?;
        }
        for (job, (row, bundle, _)) in jobs.iter().enumerate() {
            self.notes(job, &row.name, &bundle.notes);
            self.done.unlisted += bundle.unlisted;
        }
        Ok(())
    }

    /// A copy with the same name as the existing one gets "(copy)" so they can be told apart.
    fn name_copy(&self, name: &mut String, old: Option<&str>) -> Result<(), D::Error> {
        if let Some(old) = old
            && self.desk.files().get(old)?.doc.name() == name
        {
            *name = copy_name(self.desk.files(), old, None)?;
        }
        Ok(())
    }

    fn data_files(&mut self, file: &str, data: &[DataFile]) -> Result<(), D::Error> {
        self.renamed.clear();
        for one in data {
            let name = self.desk.add_file(&one.path, &one.text)?;
            if name != one.path {
                self.done.notes.push(DoneNote {
                    file: file.to_owned(),
                    place: one.path.clone(),
                    text: format!(
                        "the workspace already has a file with that name, so the data \
                        was written to {name}"
                    ),
                    item: None,
                    variable: None,
                });
                self.renamed.insert(one.path.clone(), name);
            }
        }
        Ok(())
    }

    fn fill_secrets(&mut self, scope: &str, secrets: Vec<(String, Value)>) -> Result<(), D::Error> {
        for (name, value) in secrets {
            self.desk.set_value(scope, &name, &value, true)?;
        }
        Ok(())
    }

    /// `name` is the name in the file, which may differ from the workspace name for a copy.
    fn imported(&mut self, id: &str, name: &str) -> Result<(), D::Error> {
        let entry = self.desk.files().get(id)?;
        self.landed.push(Landed {
            id: id.to_owned(),
            name: name.to_owned(),
            job: self.job,
        });
        self.done.items.push(ImportedItem {
            id: entry.id.clone(),
            kind: entry.kind,
            name: entry.doc.name().to_owned(),
        });
        Ok(())
    }

    fn notes(&mut self, job: usize, file: &str, notes: &[Note]) {
        if notes.is_empty() {
            return;
        }
        let is_mine = |one: &&Landed| one.job.is_none_or(|from| from == job);
        let landed: Vec<&Landed> = self.landed.iter().filter(is_mine).collect();
        let mut places = Places::default();
        for one in &landed {
            places.add(&one.id, &one.name, self.desk.files());
        }
        // A note may be about a variable, which is only visible when the item holding it is opened.
        let only = match landed[..] {
            [one] => Some(&one.id),
            _ => None,
        };
        self.done.notes.extend(notes.iter().map(|note| {
            DoneNote {
                file: file.to_owned(),
                place: note.place.clone(),
                text: note.text.clone(),
                item: places
                    .find(&note.place)
                    .or_else(|| only.filter(|_| !note.place.is_empty()).cloned()),
                variable: None,
            }
        }));
    }
}

/// Takes secret values out of variables before the variables are written to file. An empty value
/// means the old app did not export it, so it must not overwrite the existing one.
fn take_secrets(variables: &mut [VariableDoc]) -> Vec<(String, Value)> {
    let secrets = variables.iter_mut().filter(|variable| variable.secret);
    let mut found: Vec<(bool, String, Value)> = secrets
        .filter_map(|variable| {
            Some((
                variable.enabled,
                variable.name.clone(),
                variable.value.take()?,
            ))
        })
        .filter(|(_, _, value)| !value.is_null() && value != "")
        .collect();
    // With two variables of the same name, the enabled one provides the value.
    found.sort_by_key(|(enabled, _, _)| *enabled);
    found
        .into_iter()
        .map(|(_, name, value)| (name, value))
        .collect()
}
