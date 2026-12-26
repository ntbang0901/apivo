use std::collections::HashMap;

use s1post_store::{Tree, Workspace};

/// Tra chỗ được nhắc trong một lời chú ra ID của phần tử vừa nhập.
#[derive(Default)]
pub(super) struct Places {
    paths: HashMap<String, Option<String>>,
    names: HashMap<String, Option<String>>,
}

impl Places {
    /// `name` là tên của phần tử lúc còn trong file, vì lời chú gọi nó bằng tên đó.
    pub fn add(&mut self, id: &str, name: &str, files: &Workspace) {
        if let Ok(tree) = files.tree(id) {
            self.node(&tree, name, &mut vec![]);
        }
    }

    fn node(&mut self, tree: &Tree, name: &str, path: &mut Vec<String>) {
        path.push(name.to_owned());
        // Nơi viết lời chú có khi kể tên collection ở đầu, có khi không.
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

/// Hai phần tử trùng tên thì không đoán: dẫn tới nhầm chỗ còn tệ hơn không dẫn.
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
        let mut files = Workspace::create(dir.path().join("kho"), "Kho").unwrap();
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
                folder("Đơn", vec![request("Xem"), request("Hủy")]),
                folder("Khách", vec![request("Xem")]),
            ],
            ..Tree::leaf(Doc::Collection(CollectionDoc {
                name: "Cửa hàng".into(),
                ..CollectionDoc::default()
            }))
        };
        let id = files.insert(&shop, &Place::default()).unwrap();
        let mut places = Places::default();
        places.add(&id, "Cửa hàng", &files);
        let name = |place: &str| {
            let entry = files.get(&places.find(place)?).ok()?;
            let parent = entry
                .parent
                .as_deref()
                .map(|id| files.get(id).unwrap().doc.name().to_owned());
            Some((entry.doc.name().to_owned(), parent.unwrap_or_default()))
        };
        assert_eq!(name("Cửa hàng"), Some(("Cửa hàng".into(), String::new())));
        assert_eq!(name("Khách / Xem"), Some(("Xem".into(), "Khách".into())));
        assert_eq!(
            name("Cửa hàng / Đơn / Xem"),
            Some(("Xem".into(), "Đơn".into()))
        );
        assert_eq!(name("Hủy"), Some(("Hủy".into(), "Đơn".into())));
        assert_eq!(name("Xem"), None);
        assert_eq!(name(""), None);
    }
}
