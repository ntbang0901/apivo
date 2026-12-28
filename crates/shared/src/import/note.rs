use std::collections::HashMap;

use s1post_store::{Tree, Workspace};

/// Resolves a place mentioned in a note to the ID of the item just imported.
#[derive(Default)]
pub struct Places {
    paths: HashMap<String, Option<String>>,
    names: HashMap<String, Option<String>>,
}

impl Places {
    /// `name` is the item's name as it was in the file, because notes call it by that name.
    pub fn add(&mut self, id: &str, name: &str, files: &Workspace) {
        if let Ok(tree) = files.tree(id) {
            self.node(&tree, name, &mut vec![]);
        }
    }

    fn node(&mut self, tree: &Tree, name: &str, path: &mut Vec<String>) {
        path.push(name.to_owned());
        // Some notes start with the collection name and some do not.
        for from in 0..path.len().min(2) {
            note(&mut self.paths, path[from..].join(" / "), &tree.id);
        }
        note(&mut self.names, name.to_owned(), &tree.id);
        for child in &tree.children {
            self.node(child, child.doc.name(), path);
        }
        path.pop();
    }

    pub fn find(&self, place: &str) -> Option<String> {
        self.paths
            .get(place)
            .or_else(|| self.names.get(place))?
            .clone()
    }
}

/// When two items share a name, do not guess: linking to the wrong place is worse than no link.
fn note(map: &mut HashMap<String, Option<String>>, key: String, id: &str) {
    map.entry(key)
        .and_modify(|known| {
            if known.as_deref() != Some(id) {
                *known = None;
            }
        })
        .or_insert_with(|| Some(id.to_owned()));
}

#[cfg(test)]
mod tests {
    use s1post_store::{CollectionDoc, Doc, FolderDoc, Place, RequestDoc};

    use super::*;

    #[test]
    fn a_place_is_found_by_its_path_or_by_a_name_nobody_else_has() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = Workspace::create(dir.path().join("shop"), "Shop").unwrap();
        let request = |name: &str| {
            Tree::leaf(Doc::Request(Box::new(RequestDoc {
                name: name.into(),
                ..RequestDoc::default()
            })))
        };
        let folder = |name: &str, children| Tree {
            children,
            ..Tree::leaf(Doc::Folder(FolderDoc {
                name: name.into(),
                ..FolderDoc::default()
            }))
        };
        let shop = Tree {
            children: vec![
                folder("Orders", vec![request("View"), request("Cancel")]),
                folder("Customers", vec![request("View")]),
            ],
            ..Tree::leaf(Doc::Collection(CollectionDoc {
                name: "Shop".into(),
                ..CollectionDoc::default()
            }))
        };
        let id = files.insert(&shop, &Place::default()).unwrap();
        let mut places = Places::default();
        places.add(&id, "Shop", &files);
        let name = |place: &str| {
            let entry = files.get(&places.find(place)?).ok()?;
            let parent = entry
                .parent
                .as_deref()
                .map(|id| files.get(id).unwrap().doc.name().to_owned());
            Some((entry.doc.name().to_owned(), parent.unwrap_or_default()))
        };
        assert_eq!(name("Shop"), Some(("Shop".into(), String::new())));
        assert_eq!(
            name("Customers / View"),
            Some(("View".into(), "Customers".into()))
        );
        assert_eq!(
            name("Shop / Orders / View"),
            Some(("View".into(), "Orders".into()))
        );
        assert_eq!(name("Cancel"), Some(("Cancel".into(), "Orders".into())));
        assert_eq!(name("Xem"), None);
        assert_eq!(name(""), None);
    }
}
