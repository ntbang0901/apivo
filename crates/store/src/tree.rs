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

    /// Đặt lại ID. Hai request theo nhau trong những cây này thì vẫn theo nhau sau khi đổi.
    pub(crate) fn with_ids(trees: &[Self], choose: &mut impl FnMut(&str) -> String) -> Vec<Self> {
        let mut changed = HashMap::new();
        let mut trees: Vec<Self> = trees
            .iter()
            .map(|tree| tree.relabel(choose, &mut changed))
            .collect();
        trees.iter_mut().for_each(|tree| tree.retarget(&changed));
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
        Self {
            id,
            doc: self.doc.clone(),
            children: self
                .children
                .iter()
                .map(|child| child.relabel(choose, changed))
                .collect(),
        }
    }

    fn retarget(&mut self, changed: &HashMap<String, String>) {
        let next = match self.doc.as_ref() {
            Doc::Request(doc) => doc.link.as_ref().and_then(|link| changed.get(&link.to)),
            _ => None,
        };
        if let Some(next) = next
            && let Doc::Request(doc) = Arc::make_mut(&mut self.doc)
            && let Some(link) = &mut doc.link
        {
            link.to.clone_from(next);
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
