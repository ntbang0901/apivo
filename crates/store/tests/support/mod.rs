#![allow(dead_code, reason = "each test file only uses a part")]

use std::path::{Path, PathBuf};

use s1post_store::{CollectionDoc, Doc, FolderDoc, Place, RequestDoc, Workspace};
use tempfile::TempDir;

/// A workspace holding one collection, "Cửa hàng". Names have accents on purpose: users name things
/// that way.
pub struct Shop {
    pub workspace: Workspace,
    collection: String,
    _dir: TempDir,
}

impl Shop {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::create(dir.path().join("project"), "Dự án").unwrap();
        let collection = workspace
            .add(collection("Cửa hàng"), &Place::default())
            .unwrap();
        Self {
            workspace,
            collection,
            _dir: dir,
        }
    }

    pub fn root(&self) -> Place {
        self.inside(&self.collection)
    }

    pub fn inside(&self, id: &str) -> Place {
        Place {
            parent: Some(id.to_owned()),
            index: None,
        }
    }

    pub fn at(&self, id: &str, index: usize) -> Place {
        Place {
            parent: Some(id.to_owned()),
            index: Some(index),
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.workspace.root().join("collections/cua-hang")
    }

    pub fn trash(&self) -> PathBuf {
        self._dir.path().join("trash")
    }

    pub fn add(&mut self, doc: Doc) -> String {
        let place = self.root();
        self.workspace.add(doc, &place).unwrap()
    }

    pub fn request(&self, id: &str) -> RequestDoc {
        match self.workspace.get(id).unwrap().doc.as_ref() {
            Doc::Request(doc) => RequestDoc::clone(doc),
            other => panic!("not a request: {other:?}"),
        }
    }

    /// Names of the children, in the order the tree shows them.
    pub fn names(&self, id: &str) -> Vec<String> {
        let entry = self.workspace.get(id).unwrap();
        let name = |id: &String| self.workspace.get(id).unwrap().doc.name().to_owned();
        entry.children.iter().map(name).collect()
    }

    pub fn top(&self) -> Vec<String> {
        self.names(&self.collection)
    }

    pub fn child(&self, name: &str) -> String {
        let entry = self.workspace.get(&self.collection).unwrap();
        entry
            .children
            .iter()
            .find(|id| self.workspace.get(id).unwrap().doc.name() == name)
            .unwrap_or_else(|| panic!("no {name}"))
            .clone()
    }

    pub fn collection(&self) -> &str {
        &self.collection
    }
}

pub fn collection(name: &str) -> Doc {
    Doc::Collection(CollectionDoc {
        name: name.into(),
        ..CollectionDoc::default()
    })
}

pub fn folder(name: &str) -> Doc {
    Doc::Folder(FolderDoc {
        name: name.into(),
        ..FolderDoc::default()
    })
}

pub fn request(name: &str) -> Doc {
    Doc::Request(Box::new(RequestDoc {
        name: name.into(),
        url: "https://a.test".into(),
        ..RequestDoc::default()
    }))
}

pub fn text_of(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}
