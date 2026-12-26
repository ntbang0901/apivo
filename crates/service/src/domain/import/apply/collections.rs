//! Collection, folder và request của một lần nhập.

use std::{collections::HashSet, slice, sync::Arc};

use s1post_store::{AuthDoc, CollectionDoc, Doc, FolderDoc, Place, RequestDoc, Tree};
use serde_json::Value;

use super::{DoneNote, Take, Writer, take_secrets};
use crate::{
    ApiError,
    domain::import::{journal::doc_mut, view::same_collection},
};

impl Writer<'_, '_> {
    pub(super) fn collection(
        &mut self,
        tree: &Tree,
        take: Take,
        place: Option<&str>,
        file: &str,
    ) -> Result<(), ApiError> {
        if take == Take::Skip {
            return Ok(());
        }
        let name = tree.doc.name();
        let mut tree = tree.clone();
        let Doc::Collection(doc) = doc_mut(&mut tree) else {
            return Err(ApiError::internal("bản nhập không phải collection"));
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
        if let Some(place) = place {
            return self.folder(&tree, secrets, place, file);
        }
        let old = same_collection(&tree, self.desk.files);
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

    /// Cả một collection thành một folder trong `place`. Folder không có biến, nên biến của nó chuyển
    /// lên collection ngoài cùng.
    fn folder(
        &mut self,
        tree: &Tree,
        secrets: Vec<(String, Value)>,
        place: &str,
        file: &str,
    ) -> Result<(), ApiError> {
        let root = self
            .desk
            .files
            .lineage(place)
            .last()
            .map(|entry| entry.id.clone());
        let root =
            root.ok_or_else(|| ApiError::not_found("nơi đã chọn không còn trong workspace"))?;
        // Cách chạy chuyển lên collection ngoài cùng, nên phải trỏ đúng những phần tử sắp thêm.
        let mut tree = Tree::with_new_ids(slice::from_ref(tree)).remove(0);
        let Doc::Collection(doc) = doc_mut(&mut tree).clone() else {
            return Err(ApiError::internal("bản nhập không phải collection"));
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
                place: one.name,
                text: "collection chứa nó đã có biến này nên giá trị đang có được giữ nguyên"
                    .into(),
                item: Some(root.clone()),
            });
        }
        let folder = FolderDoc {
            name: doc.name,
            description: doc.description,
            tags: doc.tags,
            headers: doc.headers,
            // Ở collection, không ghi gì là không xác thực; ở folder thì lại là lấy của cấp trên.
            auth: doc.auth.or_else(|| {
                Some(AuthDoc {
                    kind: "none".into(),
                    ..AuthDoc::default()
                })
            }),
            scripts: doc.scripts,
            settings: doc.settings,
            extra: doc.extra,
        };
        tree.doc = Arc::new(Doc::Folder(folder));
        let id = self.desk.insert(&tree, &inside(place))?;
        let mut runs = doc.runs;
        for run in &mut runs {
            // Không kê phần tử nào nghĩa là cả collection, mà collection giờ là folder này.
            if run.items.is_empty() {
                run.items.push(id.clone());
            }
        }
        self.desk.add_runs(&root, runs, tree.doc.name())?;
        self.imported(&id, tree.doc.name())
    }

    pub(super) fn requests(
        &mut self,
        requests: &[RequestDoc],
        place: &str,
    ) -> Result<(), ApiError> {
        for doc in requests {
            let id = self.desk.insert(
                &Tree::leaf(Doc::Request(Box::new(doc.clone()))),
                &inside(place),
            )?;
            self.imported(&id, &doc.name)?;
        }
        Ok(())
    }

    pub(super) fn group(&mut self, name: &str, requests: Vec<&RequestDoc>) -> Result<(), ApiError> {
        if name.is_empty() {
            return Err(ApiError::invalid("collection mới phải có tên"));
        }
        let leaf = |doc: &RequestDoc| Tree::leaf(Doc::Request(Box::new(doc.clone())));
        let tree = Tree {
            children: requests.into_iter().map(leaf).collect(),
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
