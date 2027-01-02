//! The plan: what was read from each file, with the workspace not touched yet.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use apivo_exchange::{Bundle, Chosen, DOTENV, Format, Source, Unreadable};
use apivo_store::{CollectionSpec, Doc, EnvironmentDoc, VariableDoc};
use serde_json::{Map, Value};

use super::{
    Stop, diagnose, doc_mut,
    files::{Copies, FileSet, Near, base_of},
    formats,
    gather::{Found, Gathered, explain},
};
use crate::Error;

pub struct Plan {
    pub space: String,
    pub rows: Vec<Arc<Row>>,
    /// Files in a folder that no format accepts.
    pub ignored: Vec<String>,
    /// Variable names of every environment in the workspace.
    environment_variables: BTreeSet<String>,
}

/// One row of the import list.
pub struct Row {
    pub id: String,
    pub name: String,
    pub format: Option<&'static dyn Format>,
    pub options: Map<String, Value>,
    pub outcome: Result<Bundle, Unreadable>,
    /// A `.env` file whose variables the collection next to it already holds: that collection's
    /// name.
    pub covered_by: Option<String>,
    origin: Option<Origin>,
}

/// Which format to read as, with which options.
type ReadAs = (&'static dyn Format, Map<String, Value>);

#[derive(Clone)]
struct Origin {
    set: Arc<FileSet>,
    path: String,
}

impl Row {
    pub fn is_dotenv(&self) -> bool {
        self.format.is_some_and(|format| format.id() == DOTENV)
    }

    pub fn disk_path(&self) -> Option<PathBuf> {
        let origin = self.origin.as_ref()?;
        origin.set.disk_path(&origin.path)
    }

    /// Whether this is an OpenAPI or Swagger document.
    pub fn is_spec(&self) -> bool {
        self.format.is_some_and(is_spec)
    }

    /// What the collection built from this document remembers about it. `None` for a file that
    /// carries the record of another document, which whoever made the file wrote.
    fn spec(&self) -> Option<CollectionSpec> {
        if !self.is_spec() {
            return None;
        }
        let tree = self.outcome.as_ref().ok()?.collections.first()?;
        match tree.doc.as_ref() {
            Doc::Collection(doc) => CollectionSpec::of(&doc.extra),
            _ => None,
        }
    }

    /// Where the specification this was read from can be read again. `None` for anything else.
    pub fn spec_address(&self) -> Option<String> {
        self.spec()?;
        let origin = self.origin.as_ref()?;
        origin.set.address_of(&origin.path)
    }

    fn environments(&self) -> &[EnvironmentDoc] {
        let bundle = self.outcome.as_ref();
        bundle.map_or(&[], |bundle| &bundle.environments)
    }

    fn environment_variables(&self) -> impl Iterator<Item = &str> {
        let variables = self.environments().iter().flat_map(|doc| &doc.variables);
        variables.map(|one| &*one.name)
    }

    /// The collection has a secret variable with such a name.
    fn hides_under(&self, is_taken: impl Fn(&str) -> bool) -> bool {
        let is_known = |one: &VariableDoc| one.secret && is_taken(&one.name);
        let bundle = self.outcome.as_ref().ok();
        let collections = bundle.into_iter().flat_map(|bundle| &bundle.collections);
        collections.into_iter().any(|tree| match tree.doc.as_ref() {
            Doc::Collection(doc) => doc.variables.iter().any(is_known),
            _ => false,
        })
    }

    /// The collection the environments go with; without one, the folder holding the file.
    fn owner(&self) -> &str {
        let bundle = self.outcome.as_ref().ok();
        let collection = bundle.and_then(|bundle| bundle.collections.first());
        collection.map_or_else(
            || self.name.rsplit('/').nth(1).unwrap_or(&self.name),
            |tree| tree.doc.name(),
        )
    }
}

impl Plan {
    /// `before` is the previous version of the same import; files still present keep the chosen way
    /// of reading. `environment_variables` are the environment variable names the workspace
    /// currently has.
    pub fn read(
        space: String,
        environment_variables: BTreeSet<String>,
        gathered: Vec<Found>,
        before: Option<&Self>,
        stop: &Stop,
    ) -> Result<Self, Error> {
        let mut plan = Self {
            space,
            rows: vec![],
            ignored: vec![],
            environment_variables,
        };
        for (index, one) in gathered {
            match one {
                Gathered::Failed { name, message } => plan.rows.push(Arc::new(Row {
                    id: index.to_string(),
                    name,
                    format: None,
                    options: Map::new(),
                    outcome: Err(Unreadable::new(message)),
                    covered_by: None,
                    origin: None,
                })),
                Gathered::Set(set) => plan.read_set(index, &Arc::new(set), before, stop)?,
            }
        }
        plan.avoid_environments(stop)?;
        Ok(plan)
    }

    /// Environments may be in other files of the same import, so all names are only known after
    /// reading everything. A row that happened to give a secret the same name as an environment
    /// variable is read again, or the environment's value would be sent in its place.
    fn avoid_environments(&mut self, stop: &Stop) -> Result<(), Error> {
        // How many rows each environment variable name appears in.
        let mut holders: HashMap<String, usize> = HashMap::new();
        for row in &self.rows {
            for name in row.environment_variables().collect::<HashSet<_>>() {
                *holders.entry(name.to_owned()).or_default() += 1;
            }
        }
        let copies = Copies::default();
        for index in 0..self.rows.len() {
            if stop.is_stopped() {
                return Err(Error::refused("cancelled"));
            }
            let row = &self.rows[index];
            let own: HashSet<&str> = row.environment_variables().collect();
            let is_elsewhere = |name: &str| {
                let count = holders.get(name).copied().unwrap_or_default();
                count > usize::from(own.contains(name))
                    && !self.environment_variables.contains(name)
            };
            if !row.hides_under(is_elsewhere) {
                continue;
            }
            let (Some(origin), Some(format)) = (row.origin.clone(), row.format) else {
                continue;
            };
            let chosen = Some((format, row.options.clone()));
            let names = self.names_around(&row.id);
            let again = read_file(row.id.clone(), origin, chosen, &names, &copies);
            if let Some((again, _)) = again {
                self.rows[index] = Arc::new(again);
            }
        }
        Ok(())
    }

    /// Environment variable names that can override the variables of row `id`: those of the
    /// workspace and of the other rows. The file's own reader knows about environments in the same
    /// file, because some file types mean the environment to override.
    fn names_around(&self, id: &str) -> BTreeSet<String> {
        let others = self.rows.iter().filter(|row| row.id != id);
        let names = others.flat_map(|row| row.environment_variables());
        let known = self.environment_variables.iter().cloned();
        known.chain(names.map(str::to_owned)).collect()
    }

    fn read_set(
        &mut self,
        index: usize,
        set: &Arc<FileSet>,
        before: Option<&Self>,
        stop: &Stop,
    ) -> Result<(), Error> {
        let depth = |path: &str| {
            base_of(path)
                .split('/')
                .filter(|part| !part.is_empty())
                .count()
        };
        let mut paths = set.picked.clone();
        // A file that describes a whole folder sits one level up, so read it first to know which
        // files belong to it.
        paths.sort_by_key(|path| depth(path));
        let mut found: Vec<(String, Row)> = vec![];
        let mut used: BTreeSet<String> = BTreeSet::new();
        let mut ignored = set.skipped.clone();
        let copies = Copies::default();
        for path in paths {
            if stop.is_stopped() {
                return Err(Error::refused("cancelled"));
            }
            if used.contains(&path) {
                continue;
            }
            let id = format!("{index}/{path}");
            let origin = Origin {
                set: set.clone(),
                path: path.clone(),
            };
            let names = &self.environment_variables;
            let Some(first) = read_file(id, origin.clone(), None, names, &copies) else {
                ignored.push(path);
                continue;
            };
            let (row, taken) = match before.and_then(|before| before.chosen_for(&first.0)) {
                Some(chosen) => {
                    let id = first.0.id.clone();
                    read_file(id, origin, Some(chosen), names, &copies).unwrap_or(first)
                }
                None => first,
            };
            found.push((path.clone(), row));
            used.extend(taken.into_iter().filter(|other| *other != path));
        }
        // An earlier file may belong to a later one, for example a request next to the file
        // describing the collection.
        found.retain(|(path, _)| !used.contains(path));
        // The folder is sorted by file name, while the user remembers the order of the tree.
        found.sort_by_key(|(_, row)| {
            let bundle = row.outcome.as_ref().ok();
            bundle.and_then(|bundle| bundle.order).unwrap_or(i64::MAX)
        });
        ignored.retain(|path| !used.contains(path) && !is_known_leftover(path));
        mark_covered(&mut found);
        self.rows
            .extend(found.into_iter().map(|(_, row)| Arc::new(row)));
        self.ignored.extend(ignored);
        Ok(())
    }

    /// Environment names of each row. When two collections each have a `Local` environment, the
    /// name has to say which is which.
    pub fn environment_names(&self) -> HashMap<&str, Vec<String>> {
        let mut sources: HashMap<&str, usize> = HashMap::new();
        for row in self.rows.iter().filter(|row| !row.is_dotenv()) {
            let names = row.environments().iter().map(|doc| &*doc.name);
            for name in names.collect::<HashSet<_>>() {
                *sources.entry(name).or_default() += 1;
            }
        }
        let name = |row: &Row, doc: &EnvironmentDoc| {
            // The user names a `.env` file before importing it.
            match !row.is_dotenv() && sources[&*doc.name] > 1 {
                true => format!("{} ({})", doc.name, row.owner()),
                false => doc.name.clone(),
            }
        };
        self.rows
            .iter()
            .map(|row| {
                let docs = row.environments().iter();
                (&*row.id, docs.map(|doc| name(row, doc)).collect())
            })
            .collect()
    }

    fn chosen_for(&self, row: &Row) -> Option<ReadAs> {
        let format = row.format?;
        let is_same = |old: &&Arc<Row>| {
            old.id == row.id
                && old.name == row.name
                && old.format.is_some_and(|old| old.id() == format.id())
        };
        let old = self.rows.iter().find(is_same)?;
        (!old.options.is_empty()).then(|| (format, old.options.clone()))
    }

    /// Where the collections of these files came from, for those that remember it.
    pub fn spec_sources<'a>(&self, files: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let rows = files
            .into_iter()
            .filter_map(|file| self.rows.iter().find(|row| row.id == file));
        rows.filter_map(|row| row.spec())
            .map(|record| record.source)
            .filter(|source| !source.is_empty())
            .collect()
    }

    /// Reads a file again with a new option.
    pub fn reread(&self, file: &str, options: Map<String, Value>) -> Result<Row, Error> {
        let old = self.rows.iter().find(|row| row.id == file);
        let format = old.and_then(|row| row.format).ok_or_else(gone)?;
        self.reread_as(file, format, options)
    }

    /// Reads a file again as a given format, including a file not recognized yet.
    pub fn reread_as(
        &self,
        file: &str,
        format: &'static dyn Format,
        options: Map<String, Value>,
    ) -> Result<Row, Error> {
        let old = self.rows.iter().find(|row| row.id == file);
        let old = old.ok_or_else(gone)?;
        let origin = old.origin.clone().ok_or_else(gone)?;
        let chosen = Some((format, options));
        let names = self.names_around(file);
        let row = read_file(old.id.clone(), origin, chosen, &names, &Copies::default());
        row.map(|(row, _)| row).ok_or_else(gone)
    }

    /// The plan with one row replaced.
    pub fn with_row(&self, row: Row) -> Result<Self, Error> {
        let at = self.rows.iter().position(|old| old.id == row.id);
        let mut rows = self.rows.clone();
        rows[at.ok_or_else(gone)?] = Arc::new(row);
        Ok(Self {
            space: self.space.clone(),
            rows,
            ignored: self.ignored.clone(),
            environment_variables: self.environment_variables.clone(),
        })
    }
}

/// Bruno and `.http` files copy `.env` values into collection variables, so importing that file as
/// an environment too would keep two copies of the same secret. A file with any other variable is
/// not marked.
fn mark_covered(found: &mut [(String, Row)]) {
    for index in 0..found.len() {
        let (path, row) = &found[index];
        if !row.is_dotenv() {
            continue;
        }
        let Ok(env) = &row.outcome else { continue };
        let variables: Vec<_> = env
            .environments
            .iter()
            .flat_map(|one| &one.variables)
            .collect();
        let holder = found
            .iter()
            .filter(|(other, row)| base_of(other) == base_of(path) && !row.is_dotenv())
            .filter_map(|(_, row)| row.outcome.as_ref().ok())
            .flat_map(|bundle| &bundle.collections)
            .find(|tree| match tree.doc.as_ref() {
                Doc::Collection(doc) => variables.iter().all(|variable| {
                    let holds = |known: &VariableDoc| {
                        known.name == variable.name && known.value == variable.value
                    };
                    doc.variables.iter().any(holds)
                }),
                _ => false,
            })
            .filter(|_| !variables.is_empty())
            .map(|tree| tree.doc.name().to_owned());
        found[index].1.covered_by = holder;
    }
}

fn gone() -> Error {
    Error::not_found("this file is no longer part of the import")
}

/// The index of a Postman backup and the root file of a workspace: there is nothing to import, and
/// reporting "skipped" would make the user think data was lost.
fn is_known_leftover(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "archive.json" || apivo_store::is_manifest_path(name)
}

/// `None` when a file inside a folder is not recognized. A file named directly always has a row.
fn read_file(
    id: String,
    origin: Origin,
    chosen: Option<ReadAs>,
    environment_variables: &BTreeSet<String>,
    copies: &Copies,
) -> Option<(Row, BTreeSet<String>)> {
    let Origin { set, path } = &origin;
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = match (set.label.as_str(), path.as_str()) {
        ("", path) => path.to_owned(),
        (label, path) => format!("{label}/{path}"),
    };
    let row = |format, options, outcome, origin| Row {
        id,
        name,
        format,
        options,
        outcome,
        covered_by: None,
        origin,
    };
    let bytes = match set.read(path) {
        Ok(bytes) => bytes,
        Err(_) if !set.is_exact => return None,
        Err(error) => {
            let outcome = Err(Unreadable::new(explain(&error)));
            return Some((row(None, Map::new(), outcome, None), BTreeSet::new()));
        }
    };
    let source = Source {
        name: file,
        bytes: &bytes,
    };
    let (format, options) = match chosen {
        Some((format, options)) => (Some(format), options),
        None if !set.is_exact && is_binary(&bytes) => (None, Map::new()),
        None => (
            formats().find(|format| format.recognizes(&source)),
            Map::new(),
        ),
    };
    let Some(format) = format else {
        let outcome = Err(diagnose::unknown(&bytes));
        let unknown = set.is_exact;
        return unknown.then(|| {
            (
                row(None, options, outcome, Some(origin.clone())),
                BTreeSet::new(),
            )
        });
    };
    let near = Near::new(set, path, environment_variables, copies);
    let mut outcome = format.read(&source, &Chosen::new(format.options(), &options), &near);
    if let Ok(bundle) = &mut outcome
        && format.id() == DOTENV
        && file == ".env"
    {
        name_after_folder(bundle, &set.folder_of(path));
    }
    if let Ok(bundle) = &mut outcome {
        name_unnamed(bundle, file);
        if is_spec(format) {
            record_source(bundle, set.source_of(path), set.drops_a_secret());
        }
    }
    let used = near.used();
    Some((row(Some(format), options, outcome, Some(origin)), used))
}

fn is_spec(format: &dyn Format) -> bool {
    matches!(format.id(), "openapi" | "swagger")
}

/// A collection built from an API specification remembers where the document can be read again.
fn record_source(bundle: &mut Bundle, source: Option<String>, is_stripped: bool) {
    let (Some(source), Some(tree)) = (source, bundle.collections.first_mut()) else {
        return;
    };
    let Doc::Collection(doc) = doc_mut(tree) else {
        return;
    };
    if let Some(mut record) = CollectionSpec::of(&doc.extra) {
        record.source = source;
        record.put(&mut doc.extra);
        if is_stripped {
            bundle.note("", "the account or token in the address is not saved");
        }
    }
}

/// Every project has a file called `.env`, so use the folder name to tell them apart.
fn name_after_folder(bundle: &mut Bundle, folder: &str) {
    if let Some(environment) = bundle
        .environments
        .first_mut()
        .filter(|_| !folder.is_empty())
    {
        environment.name = folder.to_owned();
    }
}

/// A collection or environment without a name would show as a blank row, with no clue what it is.
fn name_unnamed(bundle: &mut Bundle, file: &str) {
    let stem = file.split('.').find(|part| !part.is_empty());
    let name = stem.unwrap_or("Untitled");
    for tree in &mut bundle.collections {
        if tree.doc.name().trim().is_empty() {
            doc_mut(tree).set_name(name.to_owned());
        }
    }
    let unnamed = |one: &&mut EnvironmentDoc| one.name.trim().is_empty();
    for environment in bundle.environments.iter_mut().filter(unnamed) {
        name.clone_into(&mut environment.name);
    }
}

/// Enough to skip images and program files in a folder without trying every format.
fn is_binary(bytes: &[u8]) -> bool {
    let is_utf16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
    !is_utf16 && bytes[..bytes.len().min(1024)].contains(&0)
}
