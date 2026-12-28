//! Reads exactly the selected items from the files, together with what has to go with them.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

use s1post_exchange::write::{Environment, Export, Omission, OmissionNote};
use s1post_store::{Doc, GLOBALS, Kind, StoreError, Tree, Workspace, id_from};

pub struct Title {
    pub name: String,
    /// Original IDs of the collections, in the order of `Export`. Variable values are stored under
    /// this ID, while a partially exported collection gets another one.
    pub layers: Vec<String>,
}

/// What was read from the files, before this machine's values are merged in.
pub struct Picked {
    pub export: Export,
    pub(super) title: Title,
    pub paths: HashMap<String, String>,
    /// Selected things that cannot go into a file: broken files, mocks, datasets, monitors and
    /// header presets.
    pub left_out: Vec<Omission>,
}

impl Picked {
    /// A tree read straight from another app's file, not in any workspace yet.
    pub fn loose(export: Export, title: String) -> Self {
        let collections = export.collections.iter();
        let collections = collections.map(|tree| (tree.id.clone(), tree.doc.name().to_owned()));
        let environments = export.environments.iter();
        let environments = environments.map(|one| (one.id.clone(), one.doc.name.clone()));
        let paths = collections.chain(environments).collect();
        let layers = export.collections.iter().map(|tree| tree.id.clone());
        let title = Title {
            name: title,
            layers: layers.collect(),
        };
        Self {
            export,
            title,
            paths,
            left_out: vec![],
        }
    }

    pub fn read(files: &Workspace, items: Option<&[String]>) -> Result<Self, StoreError> {
        let every;
        let is_everything = items.is_none();
        let items = match items {
            Some(items) => items,
            None => {
                let ids = files.collections().iter().chain(files.environments());
                every = ids.cloned().chain([GLOBALS.to_owned()]).collect::<Vec<_>>();
                &every
            }
        };
        let mut wanted: HashSet<&str> = HashSet::new();
        // In tree order rather than selection order, so exporting again gives the same output.
        let mut roots = BTreeMap::new();
        let mut chosen = vec![];
        let mut wants_globals = false;
        for id in items {
            if id == GLOBALS {
                wants_globals = true;
                continue;
            }
            let entry = files.get(id)?;
            if entry.kind == Kind::Environment {
                chosen.push(entry.id.clone());
                continue;
            }
            let root = files.lineage(id).last().map_or(id.as_str(), |top| &top.id);
            let at = files.collections().iter().position(|one| one == root);
            roots.insert(at.unwrap_or(usize::MAX), root.to_owned());
            wanted.insert(&entry.id);
        }
        chosen.sort_by_key(|id| files.environments().iter().position(|one| one == id));
        chosen.dedup();

        let mut paths = HashMap::new();
        let mut left_out = vec![];
        let mut export = Export {
            workspace: files.manifest().name.clone(),
            ..Export::default()
        };
        let mut layers = vec![];
        let mut names = vec![];
        for root in roots.values() {
            let whole = files.tree(root)?;
            let Some(mut tree) = prune(&whole, &wanted) else {
                continue;
            };
            let name = whole.doc.name().to_owned();
            walk(files, root, "", &wanted, false, &mut paths, &mut left_out);
            if wanted.contains(root.as_str()) {
                names.push(name);
            } else {
                names.push(narrow(&mut tree, files, &wanted));
            }
            layers.push(root.clone());
            export.collections.push(tree);
        }
        for id in &chosen {
            let mut next = Some(id.clone());
            let mut is_chosen = true;
            while let Some(id) = next.take() {
                if export.environments.iter().any(|one| one.id == id) {
                    break;
                }
                let Ok(entry) = files.get(&id) else {
                    break;
                };
                let Doc::Environment(doc) = entry.doc.as_ref() else {
                    break;
                };
                paths.insert(id.clone(), doc.name.clone());
                if let Some(problem) = &entry.problem {
                    left_out.push(broken(&id, &entry.path.display(), &problem.message));
                    break;
                }
                next = doc.extends.clone();
                export.environments.push(Environment {
                    id,
                    doc: doc.clone(),
                    chosen: is_chosen || chosen.contains(&entry.id),
                });
                is_chosen = false;
            }
        }
        let chosen = export.environments.iter().filter(|one| one.chosen);
        names.extend(chosen.map(|one| one.doc.name.clone()));
        if wants_globals
            && let Ok(entry) = files.get(GLOBALS)
            && let Doc::Environment(doc) = entry.doc.as_ref()
        {
            paths.insert(GLOBALS.into(), doc.name.clone());
            match &entry.problem {
                Some(problem) => {
                    left_out.push(broken(GLOBALS, &entry.path.display(), &problem.message));
                }
                None => export.globals = Some(doc.clone()),
            }
        }
        let presets = &files.manifest().header_presets;
        if is_everything && !presets.is_empty() {
            let names: Vec<&str> = presets.iter().map(|one| one.name.as_str()).collect();
            left_out.push(Omission {
                item: String::new(),
                note: OmissionNote::HeaderPresets {
                    names: names.join(", "),
                },
            });
        }
        // TODO: remove once the s1post format can hold mocks, datasets and monitors.
        let homeless = files.mocks().iter().chain(files.datasets());
        for id in homeless.filter(|_| is_everything) {
            let entry = files.get(id)?;
            paths.insert(id.clone(), entry.doc.name().to_owned());
            left_out.push(Omission {
                item: id.clone(),
                note: OmissionNote::ItemNotWritten {
                    kind: entry.kind.title().to_owned(),
                },
            });
        }
        for entry in files.monitors().iter().filter(|_| is_everything) {
            paths.insert(entry.id.clone(), entry.doc.name.clone());
            left_out.push(Omission {
                item: entry.id.clone(),
                note: OmissionNote::ItemNotWritten {
                    kind: "monitor".to_owned(),
                },
            });
        }
        let name = match names.as_slice() {
            [only] => only.clone(),
            _ => export.workspace.clone(),
        };
        Ok(Self {
            export,
            title: Title { name, layers },
            paths,
            left_out,
        })
    }
}

/// Keeps the selected items and the path to them, because variables, authorization and scripts sit
/// on that path.
fn prune(tree: &Tree, wanted: &HashSet<&str>) -> Option<Tree> {
    if wanted.contains(tree.id.as_str()) {
        return Some(tree.clone());
    }
    let children: Vec<Tree> = tree
        .children
        .iter()
        .filter_map(|child| prune(child, wanted))
        .collect();
    (!children.is_empty()).then(|| Tree {
        id: tree.id.clone(),
        doc: tree.doc.clone(),
        children,
    })
}

/// A partially exported collection gets its own ID, so importing it does not overwrite the full
/// one. Returns its name.
fn narrow(tree: &mut Tree, files: &Workspace, wanted: &HashSet<&str>) -> String {
    let mut inside: Vec<&str> = wanted
        .iter()
        .filter(|id| files.lineage(id).iter().any(|one| one.id == tree.id))
        .copied()
        .collect();
    inside.sort_unstable();
    let mut name = tree.doc.name().to_owned();
    if let [only] = inside.as_slice()
        && let Ok(entry) = files.get(only)
    {
        name = format!("{name} - {}", entry.doc.name());
    }
    tree.id = id_from(&format!("{} {}", tree.id, inside.join(" ")));
    Arc::make_mut(&mut tree.doc).set_name(name.clone());
    name
}

/// Records the path to each exported item, and names the broken files inside them.
fn walk(
    files: &Workspace,
    id: &str,
    above: &str,
    wanted: &HashSet<&str>,
    is_inside: bool,
    paths: &mut HashMap<String, String>,
    left_out: &mut Vec<Omission>,
) {
    let Ok(entry) = files.get(id) else {
        return;
    };
    let name = match above {
        "" => entry.doc.name().to_owned(),
        above => format!("{above} / {}", entry.doc.name()),
    };
    let is_inside = is_inside || wanted.contains(id);
    let is_taken = is_inside
        || wanted
            .iter()
            .any(|one| files.lineage(one).iter().any(|line| line.id == id));
    // The name of a broken file cannot be read, so all that is known is that it sits inside the
    // item being exported.
    if !is_taken && entry.problem.is_none() {
        return;
    }
    if let Some(problem) = &entry.problem {
        if is_inside {
            paths.insert(id.to_owned(), name);
            left_out.push(broken(id, &entry.path.display(), &problem.message));
        }
        return;
    }
    paths.insert(id.to_owned(), name.clone());
    for child in &entry.children {
        walk(files, child, &name, wanted, is_inside, paths, left_out);
    }
}

fn broken(id: &str, path: &impl std::fmt::Display, why: &str) -> Omission {
    Omission {
        item: id.to_owned(),
        note: OmissionNote::Broken {
            path: path.to_string(),
            why: why.to_owned(),
        },
    }
}
