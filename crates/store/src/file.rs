//! A single workspace file, read and written outside the tree: old versions in Git, history,
//! merging.

use crate::{
    Doc, Kind, Problem, StoreError,
    workspace::{carry, item_text, read_item},
};

/// The content of a file that was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub id: Option<String>,
    pub order: Option<i64>,
    pub doc: Doc,
}

/// Kind of item at this path, relative to the workspace root with `/`. `None` when the file is not
/// an item.
pub fn kind_of(path: &str) -> Option<Kind> {
    let parts: Vec<&str> = path.split('/').collect();
    let name = parts.last()?.strip_suffix(".yaml")?;
    if parts.iter().any(|part| part.starts_with('.')) {
        return None;
    }
    match parts.as_slice() {
        ["globals.yaml"] | ["environments", _] => Some(Kind::Environment),
        ["collections", _, _] if name == "collection" => Some(Kind::Collection),
        ["collections", _, .., _, _] if name == "folder" => Some(Kind::Folder),
        ["collections", _, .., _] if name != "collection" && name != "folder" => {
            Some(Kind::Request)
        }
        // Subfolders of `datasets/` only hold data files.
        ["datasets", _] => Some(Kind::Dataset),
        ["mocks", _, "mock.yaml"] => Some(Kind::Mock),
        _ => None,
    }
}

pub fn parse_file(kind: Kind, bytes: &[u8]) -> Result<Parsed, Problem> {
    let loaded = read_item(kind, bytes)?;
    Ok(Parsed {
        id: loaded.0,
        order: loaded.1,
        doc: loaded.2,
    })
}

/// The text that would be in the file, with secret values removed.
pub fn file_text(id: &str, order: i64, doc: &Doc) -> Result<String, StoreError> {
    item_text(id, order, doc)
}

/// [`file_text`] for a file replacing the versions `before`. Comments the user wrote by hand in a
/// dataset file are kept.
pub fn file_text_after(
    id: &str,
    order: i64,
    doc: &Doc,
    before: &[&str],
) -> Result<String, StoreError> {
    let text = file_text(id, order, doc)?;
    Ok(match doc {
        Doc::Dataset(_) => before.iter().fold(text, |text, old| carry(old, &text)),
        _ => text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_of_a_file_tells_what_it_is() {
        for (path, kind) in [
            ("collections/a/collection.yaml", Some(Kind::Collection)),
            ("collections/a/b/folder.yaml", Some(Kind::Folder)),
            ("collections/a/b/c.yaml", Some(Kind::Request)),
            ("collections/a/c.yaml", Some(Kind::Request)),
            ("collections/a/folder.yaml", None),
            ("collections/a/b/collection.yaml", None),
            ("collections/c.yaml", None),
            ("environments/test.yaml", Some(Kind::Environment)),
            ("globals.yaml", Some(Kind::Environment)),
            ("datasets/customers.yaml", Some(Kind::Dataset)),
            ("datasets/files/customers.yaml", None),
            ("datasets/files/customers.csv", None),
            ("mocks/orders/mock.yaml", Some(Kind::Mock)),
            ("mocks/orders/other.yaml", None),
            ("mocks/mock.yaml", None),
            ("s1post.yaml", None),
            ("collections/a/.s1post-1.yaml", None),
            ("collections/a/data.csv", None),
        ] {
            assert_eq!(kind_of(path), kind, "{path}");
        }
    }
}
