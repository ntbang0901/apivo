//! The collections, folders and requests of an import.

use std::{
    collections::HashSet,
    path::{Component, Path},
    slice,
    sync::Arc,
};

use apivo_store::{AuthDoc, CollectionDoc, CollectionSpec, Doc, FolderDoc, Place, Tree};
use serde_json::Value;

use super::{Desk, DoneNote, Take, Writer, take_secrets};
use crate::{
    Error,
    import::{doc_mut, same_collection},
    spec::is_share,
};

/// `source` as written from the workspace root, when it is a file inside it. One that is not absolute
/// came with a copied collection and is such a path already.
fn from_root(source: &str, root: &Path) -> String {
    let path = Path::new(source);
    let inside = if is_share(source) {
        // A copied collection may name any computer, so only the text is compared.
        let is_below = is_share(&root.to_string_lossy())
            && !path.components().any(|part| part == Component::ParentDir);
        is_below
            .then(|| path.strip_prefix(root).ok().map(Path::to_owned))
            .flatten()
    } else {
        path.is_absolute()
            .then(|| path.canonicalize().ok())
            .flatten()
            .zip(root.canonicalize().ok())
            .and_then(|(file, root)| file.strip_prefix(root).ok().map(Path::to_owned))
    };
    match inside {
        Some(inside) => inside
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        None => source.to_owned(),
    }
}

impl<D: Desk> Writer<'_, D> {
    pub(super) fn collection(
        &mut self,
        tree: &Tree,
        take: Take,
        place: Option<&str>,
        file: &str,
    ) -> Result<(), D::Error> {
        if take == Take::Skip {
            return Ok(());
        }
        let name = tree.doc.name();
        let mut tree = tree.clone();
        let Doc::Collection(doc) = doc_mut(&mut tree) else {
            return Err(Error::internal("the imported item is not a collection").into());
        };
        let secrets = take_secrets(&mut doc.variables);
        for run in &mut doc.runs {
            if let Some(name) = self.renamed.get(&run.data) {
                run.data.clone_from(name);
            }
        }
        doc.environments = doc
            .environments
            .iter()
            .filter_map(|id| self.environment_id(id))
            .collect();
        // A document inside the workspace is named from its root, so it travels with the folder.
        if let Some(mut record) = CollectionSpec::of(&doc.extra) {
            record.source = from_root(&record.source, self.desk.files().root());
            record.put(&mut doc.extra);
        }
        if let Some(place) = place {
            return self.folder(&tree, secrets, place, file);
        }
        let old = same_collection(&tree, self.desk.files());
        let id = match old {
            Some(old) if take == Take::Replace => self.desk.replace(&old, &tree)?,
            old => {
                let mut copy = name.to_owned();
                self.name_copy(&mut copy, old.as_deref())?;
                doc_mut(&mut tree).set_name(copy);
                let copies = match old {
                    Some(_) => Tree::with_new_ids(&[tree]),
                    None => vec![tree],
                };
                self.desk.insert(&copies[0], &Place::default())?
            }
        };
        self.fill_secrets(&id, secrets)?;
        self.imported(&id, name)
    }

    /// A whole collection becomes a folder in `place`. A folder has no variables, so its variables
    /// move up to the outermost collection.
    fn folder(
        &mut self,
        tree: &Tree,
        secrets: Vec<(String, Value)>,
        place: &str,
        file: &str,
    ) -> Result<(), D::Error> {
        let root = self
            .desk
            .files()
            .lineage(place)
            .last()
            .map(|entry| entry.id.clone());
        let root = root.ok_or_else(|| {
            Error::not_found(
                "the chosen place is no longer in the \
            workspace",
            )
        })?;
        // Run setups move to the outermost collection, so they have to point at the items about to
        // be added.
        let mut tree = Tree::with_new_ids(slice::from_ref(tree)).remove(0);
        let Doc::Collection(doc) = doc_mut(&mut tree).clone() else {
            return Err(Error::internal("the imported item is not a collection").into());
        };
        let mut variables = self.desk.variables(&root)?;
        let known: HashSet<String> = variables.iter().map(|one| one.name.clone()).collect();
        let (taken, fresh): (Vec<_>, Vec<_>) = doc
            .variables
            .into_iter()
            .partition(|one| known.contains(&one.name));
        variables.extend(fresh);
        self.desk.set_variables(&root, variables)?;
        let fresh = secrets
            .into_iter()
            .filter(|(name, _)| !known.contains(name));
        self.fill_secrets(&root, fresh.collect())?;
        for one in taken {
            self.done.notes.push(DoneNote {
                file: file.to_owned(),
                variable: Some(one.name.clone()),
                place: one.name,
                text: "the collection above already has this variable, so its current value was \
                    kept"
                    .into(),
                item: Some(root.clone()),
            });
        }
        let folder = FolderDoc {
            name: doc.name,
            description: doc.description,
            tags: doc.tags,
            headers: doc.headers,
            // On a collection, writing nothing means no authorization; on a folder it means
            // inheriting from the parent.
            auth: doc.auth.or_else(|| {
                Some(AuthDoc {
                    kind: "none".into(),
                    ..AuthDoc::default()
                })
            }),
            scripts: doc.scripts,
            checks: doc.checks,
            settings: doc.settings,
            grpc: doc.grpc,
            extra: {
                // Only a collection is compared with a document; its requests keep their own record.
                let mut extra = doc.extra;
                extra.shift_remove(apivo_store::SPEC_KEY);
                extra
            },
        };
        tree.doc = Arc::new(Doc::Folder(folder));
        let id = self.desk.insert(&tree, &inside(place))?;
        let mut runs = doc.runs;
        for run in &mut runs {
            // Listing no items means the whole collection, and the collection is now this folder.
            if run.items.is_empty() {
                run.items.push(id.clone());
            }
        }
        self.desk.add_runs(&root, runs, tree.doc.name())?;
        self.imported(&id, tree.doc.name())
    }

    pub(super) fn items(&mut self, items: Vec<Doc>, place: &str) -> Result<(), D::Error> {
        for doc in items {
            let name = doc.name().to_owned();
            let id = self.desk.insert(&Tree::leaf(doc), &inside(place))?;
            self.imported(&id, &name)?;
        }
        Ok(())
    }

    pub(super) fn group(&mut self, name: &str, items: Vec<Doc>) -> Result<(), D::Error> {
        if name.is_empty() {
            return Err(Error::invalid("a new collection needs a name").into());
        }
        let tree = Tree {
            children: items.into_iter().map(Tree::leaf).collect(),
            ..Tree::leaf(Doc::Collection(CollectionDoc {
                name: name.to_owned(),
                ..CollectionDoc::default()
            }))
        };
        let id = self.desk.insert(&tree, &Place::default())?;
        self.imported(&id, name)
    }
}

fn inside(parent: &str) -> Place {
    Place {
        parent: Some(parent.to_owned()),
        index: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_on_another_computer_is_not_looked_at() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        std::fs::write(root.join("api.yaml"), "").unwrap();
        let file = root.join("api.yaml").to_string_lossy().into_owned();
        assert_eq!(from_root(&file, &root), "api.yaml");
        // Recognizing the file through this spelling would take looking at it.
        let share = format!("/{file}");
        assert_eq!(from_root(&share, &root), share);
        // A workspace on a share still names its own files from its root.
        let root = Path::new("//files.test/team");
        assert_eq!(
            from_root("//files.test/team/a/api.yaml", root),
            "a/api.yaml"
        );
        for other in ["//else.test/team/api.yaml", "//files.test/team/../api.yaml"] {
            assert_eq!(from_root(other, root), other);
        }
    }
}
