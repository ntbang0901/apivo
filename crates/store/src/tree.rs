use std::sync::Arc;

use crate::Doc;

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
    pub fn with_new_ids(&self) -> Self {
        Self {
            id: new_id(),
            doc: self.doc.clone(),
            children: self.children.iter().map(Self::with_new_ids).collect(),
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
