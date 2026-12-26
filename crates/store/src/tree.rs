use std::{collections::HashMap, sync::Arc};

use crate::{Doc, LinkDoc};

/// Một phần tử cùng mọi thứ bên trong nó, đã tách khỏi thư mục trên đĩa.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    pub id: String,
    pub doc: Arc<Doc>,
    pub children: Vec<Tree>,
}

impl Tree {
    pub fn leaf(doc: Doc) -> Self {
        Self {
            id: new_id(),
            doc: Arc::new(doc),
            children: vec![],
        }
    }

    /// Đi qua mọi phần tử, cha trước con.
    pub fn visit(&self, look: &mut impl FnMut(&Tree)) {
        look(self);
        self.children.iter().for_each(|child| child.visit(look));
    }

    /// Bản sao với ID mới cho mọi phần tử, để đặt cạnh bản gốc.
    pub fn with_new_ids(trees: &[Self]) -> Vec<Self> {
        Self::with_ids(trees, &mut |_| new_id())
    }

    /// Bản sao mà mọi request đều theo request tương ứng ở đây.
    pub fn as_links(&self) -> Self {
        let mut doc = self.doc.as_ref().clone();
        if let Doc::Request(request) = &mut doc {
            request.link = Some(LinkDoc {
                to: self.id.clone(),
                own: vec![],
            });
        }
        Self {
            id: new_id(),
            doc: Arc::new(doc),
            children: self.children.iter().map(Self::as_links).collect(),
        }
    }

    /// Đặt lại ID. Những phần tử nhắc tới nhau trong các cây này thì sau khi đổi vẫn nhắc đúng nhau.
    pub(crate) fn with_ids(trees: &[Self], choose: &mut impl FnMut(&str) -> String) -> Vec<Self> {
        let mut changed = HashMap::new();
        let mut trees: Vec<Self> = trees
            .iter()
            .map(|tree| tree.relabel(choose, &mut changed))
            .collect();
        if !changed.is_empty() {
            trees.iter_mut().for_each(|tree| tree.retarget(&changed));
        }
        trees
    }

    fn relabel(
        &self,
        choose: &mut impl FnMut(&str) -> String,
        changed: &mut HashMap<String, String>,
    ) -> Self {
        let id = choose(&self.id);
        if id != self.id {
            changed.insert(self.id.clone(), id.clone());
        }
        let mut doc = self.doc.clone();
        if id != self.id
            && let Doc::Request(request) = doc.as_ref()
            && !request.examples.is_empty()
        {
            // Ví dụ được tìm theo ID trong cả workspace, nên hai bản sao không được trùng.
            if let Doc::Request(request) = Arc::make_mut(&mut doc) {
                request.renew_examples();
            }
        }
        Self {
            id,
            doc,
            children: self
                .children
                .iter()
                .map(|child| child.relabel(choose, changed))
                .collect(),
        }
    }

    fn retarget(&mut self, changed: &HashMap<String, String>) {
        let is_stale = |id: &String| changed.contains_key(id);
        let must_change = match self.doc.as_ref() {
            Doc::Request(doc) => doc.link.as_ref().is_some_and(|link| is_stale(&link.to)),
            Doc::Environment(doc) => doc.extends.as_ref().is_some_and(is_stale),
            Doc::Collection(doc) => doc.environments.iter().any(is_stale),
            Doc::Folder(_) => false,
        };
        if must_change {
            let renew = |id: &mut String| {
                if let Some(new) = changed.get(id) {
                    id.clone_from(new);
                }
            };
            match Arc::make_mut(&mut self.doc) {
                Doc::Request(doc) => doc.link.iter_mut().for_each(|link| renew(&mut link.to)),
                Doc::Environment(doc) => doc.extends.iter_mut().for_each(renew),
                Doc::Collection(doc) => doc.environments.iter_mut().for_each(renew),
                Doc::Folder(_) => {}
            }
        }
        for child in &mut self.children {
            child.retarget(changed);
        }
    }
}

/// ID không đổi khi phần tử được đổi tên hay chuyển chỗ, nên script và các phần khác bám vào nó.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// ID suy ra từ một chuỗi: cùng chuỗi thì lần nào cũng ra cùng ID.
pub fn id_from(text: &str) -> String {
    uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, text.as_bytes()).to_string()
}
