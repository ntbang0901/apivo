//! Biến này được thấy ở những đâu, và nơi nào khác có biến cùng tên.

use std::collections::HashMap;

use s1post_exchange::uses::Scopes;
use s1post_store::{Doc, GLOBALS, Kind, StoreError, VariableDoc, Workspace};

use crate::values::Layer;

/// Bản đang sửa thay cho bản trong file.
pub(super) type Drafts = HashMap<String, (Doc, Option<String>)>;

/// Một phần tử cần xem xét.
pub(super) struct Spot {
    pub id: String,
    pub kind: Kind,
    /// Tên các cấp chứa phần tử, collection đứng đầu.
    pub path: Vec<String>,
    /// `false` khi `{{tên}}` ở đây chỉ tới một biến khác cùng tên.
    pub sees: bool,
    /// Chính là một trong những nơi khai báo sẽ đổi tên.
    pub declares: bool,
}

/// Một nơi khác cũng khai báo biến cùng tên, và có chung chỗ dùng.
#[derive(Clone, Debug)]
pub(super) struct Twin {
    pub id: String,
    pub name: String,
    pub kind: Kind,
}

pub(super) struct Reach {
    pub scopes: Scopes,
    pub spots: Vec<Spot>,
    pub twins: Vec<Twin>,
    /// Tên những nơi đang đổi mà đã có biến mang tên mới.
    pub taken: Vec<String>,
    /// Tên những nơi khác đã có biến mang tên mới và có chung chỗ dùng.
    pub clashes: Vec<String>,
}

pub(super) struct Asked<'a> {
    /// Nơi khai báo, rồi tới những nơi khác người dùng chọn đổi cùng.
    pub scopes: &'a [String],
    pub name: &'a str,
    pub to: Option<&'a str>,
    /// Những nơi trong `scopes` đang giữ một giá trị khác dưới tên mới, chỉ có trên máy này.
    pub held: &'a [String],
    pub drafts: &'a Drafts,
}

fn variables(doc: &Doc) -> &[VariableDoc] {
    match doc {
        Doc::Collection(doc) => &doc.variables,
        Doc::Environment(doc) => &doc.variables,
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::Dataset(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Mock(_) => &[],
    }
}

impl Asked<'_> {
    fn doc<'d>(&'d self, files: &'d Workspace, id: &str) -> Option<&'d Doc> {
        match self.drafts.get(id) {
            Some((doc, _)) => Some(doc),
            None => files.get(id).ok().map(|entry| entry.doc.as_ref()),
        }
    }

    fn declares(&self, files: &Workspace, id: &str, name: &str) -> bool {
        let doc = self.doc(files, id);
        doc.is_some_and(|doc| variables(doc).iter().any(|one| one.name == name))
    }

    fn is_chosen(&self, id: &str) -> bool {
        self.scopes.iter().any(|scope| scope == id)
    }

    pub fn reach(&self, files: &Workspace) -> Result<Reach, StoreError> {
        let environments: Vec<&String> = files.environments().iter().collect();
        let first = self.scopes.first().map(String::as_str).unwrap_or_default();
        let has_environment = environments.iter().any(|id| self.is_chosen(id));
        let has_globals = self.is_chosen(GLOBALS);
        let mut scopes = Scopes {
            environment: has_environment,
            collection: false,
            globals: has_globals,
        };
        let mut spots = vec![];
        for root in files.collections() {
            let chosen = self.is_chosen(root);
            scopes.collection |= chosen;
            // Biến của collection che biến toàn cục cùng tên, còn environment thì che cả hai.
            let sees = has_environment
                || chosen
                || (has_globals && !self.declares(files, root, self.name));
            let mut waiting = vec![(root.clone(), vec![])];
            while let Some((id, path)) = waiting.pop() {
                let entry = files.get(&id)?;
                let mut below: Vec<String> = path.clone();
                below.push(entry.doc.name().to_owned());
                let children = entry.children.iter().rev();
                waiting.extend(children.map(|child| (child.clone(), below.clone())));
                spots.push(Spot {
                    sees,
                    declares: chosen && id == *root,
                    kind: entry.kind,
                    path,
                    id,
                });
            }
        }
        for id in &environments {
            // Cái gốc đứng đầu, nên biến gần nhất là ở cuối.
            let chain = Layer::environments(files, id);
            let nearest = chain
                .iter()
                .rev()
                .find(|layer| self.declares(files, &layer.id, self.name));
            spots.push(Spot {
                id: (*id).clone(),
                kind: Kind::Environment,
                path: vec![],
                sees: match nearest {
                    Some(layer) => self.is_chosen(&layer.id),
                    None => has_globals,
                },
                declares: self.is_chosen(id),
            });
        }
        if files.get(GLOBALS).is_ok() && !environments.iter().any(|id| *id == GLOBALS) {
            let own = self.declares(files, GLOBALS, self.name);
            spots.push(Spot {
                id: GLOBALS.to_owned(),
                kind: Kind::Environment,
                path: vec![],
                sees: has_globals || (has_environment && !own),
                declares: has_globals,
            });
        }
        // Câu SQL của dataset lấy biến của lần chạy nào thì không biết trước, chỉ environment và biến
        // toàn cục là luôn có.
        for id in files.datasets() {
            spots.push(Spot {
                id: id.clone(),
                kind: Kind::Dataset,
                path: vec![],
                sees: has_environment || has_globals,
                declares: false,
            });
        }
        // Request chưa lưu nằm ở đâu thì thấy biến như ở đó.
        for (id, (doc, parent)) in self.drafts {
            if files.get(id).is_ok() {
                continue;
            }
            let near = parent
                .as_ref()
                .and_then(|parent| spots.iter().find(|spot| spot.id == *parent));
            let path = near.map(|spot| {
                let name = files.get(&spot.id).map(|entry| entry.doc.name().to_owned());
                [spot.path.clone(), name.into_iter().collect()].concat()
            });
            spots.push(Spot {
                id: id.clone(),
                kind: doc.kind(),
                sees: near.map_or(has_environment || has_globals, |spot| spot.sees),
                path: path.unwrap_or_default(),
                declares: false,
            });
        }
        let overlapping = |id: &str| {
            let is_first_environment = environments.iter().any(|one| *one == first);
            if environments.iter().any(|one| *one == id) {
                return true;
            }
            // Hai collection không dùng chung chỗ nào; biến toàn cục bị collection che hẳn.
            is_first_environment
                && (id == GLOBALS || files.collections().iter().any(|one| one == id))
        };
        let every = files
            .collections()
            .iter()
            .chain(files.environments())
            .map(String::as_str)
            .chain(Some(GLOBALS).filter(|_| !environments.iter().any(|id| *id == GLOBALS)));
        let every: Vec<&str> = every.collect();
        let title = |id: &str| {
            let name = self.doc(files, id).map(|doc| doc.name().to_owned());
            name.unwrap_or_default()
        };
        let twins = every
            .iter()
            .filter(|id| **id != first && overlapping(id) && self.declares(files, id, self.name))
            .filter_map(|id| {
                Some(Twin {
                    id: (*id).to_owned(),
                    name: title(id),
                    kind: self.doc(files, id)?.kind(),
                })
            })
            .collect();
        let has_new = |id: &str| {
            let held = self.held.iter().any(|one| one == id);
            held || self.to.is_some_and(|to| self.declares(files, id, to))
        };
        let (taken, clashes) = every
            .iter()
            .filter(|id| has_new(id))
            .filter(|id| self.is_chosen(id) || overlapping(id) || **id == GLOBALS)
            .partition::<Vec<&str>, _>(|id| self.is_chosen(id));
        Ok(Reach {
            scopes,
            spots,
            twins,
            taken: taken.into_iter().map(title).collect(),
            clashes: clashes.into_iter().map(title).collect(),
        })
    }
}
