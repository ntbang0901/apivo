//! Follow `$ref` from one place to another, across files too.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, hash_map::Entry},
};

use percent_encoding::percent_decode_str;

use crate::{
    files::{Files, Issue, join},
    read::Node,
};

const LONGEST_CHAIN: usize = 50;

/// Follow `$ref`. Each target is looked up once, since a large spec repeats the same one thousands of times.
pub struct Refs<'a> {
    pub files: &'a Files,
    found: RefCell<Found<'a>>,
}

type Found<'a> = HashMap<(u16, &'a str), Result<&'a Node, String>>;

impl<'a> Refs<'a> {
    pub fn new(files: &'a Files) -> Self {
        Self {
            files,
            found: RefCell::default(),
        }
    }

    /// Where `node` points, or itself when it points nowhere.
    pub fn follow(&self, node: &'a Node) -> Result<&'a Node, Issue> {
        let mut here = node;
        for _ in 0..LONGEST_CHAIN {
            let Some(reference) = reference(here) else {
                return Ok(here);
            };
            here = self
                .target(here.at.file, reference)
                .map_err(|reason| Issue::new(node.at, reason))?;
        }
        Err(Issue::new(
            node.at,
            format!(
                "{} refers back to itself",
                reference(node).unwrap_or("$ref")
            ),
        ))
    }

    /// Where `reference` points when written in `file`.
    pub fn target(&self, file: u16, reference: &'a str) -> Result<&'a Node, String> {
        match self.found.borrow_mut().entry((file, reference)) {
            Entry::Occupied(known) => known.get().clone(),
            Entry::Vacant(slot) => slot.insert(self.search(file, reference)).clone(),
        }
    }

    fn search(&self, file: u16, reference: &str) -> Result<&'a Node, String> {
        let files = self.files;
        let (outside, inside) = reference.split_once('#').unwrap_or((reference, ""));
        let file = if outside.is_empty() {
            file
        } else {
            let path = join(files.path(file), outside);
            match files.known.get(&path) {
                Some(Ok(file)) => *file,
                Some(Err(_)) if is_bare_name(reference) => {
                    return files
                        .component(reference)
                        .ok_or_else(|| format!("{reference} is not in the spec"));
                }
                Some(Err(reason)) => return Err(format!("could not read {path}: {reason}")),
                None => return Err(format!("{reference} is not in the spec")),
            }
        };
        let root = if files.is_converted(file) {
            files.root()
        } else {
            files.file(file)
        };
        let found = match inside.strip_prefix('/') {
            Some(pointer) => pointer
                .split('/')
                .try_fold(root, |node, key| step(node, key)),
            None if inside.is_empty() => Some(root),
            None => named(root, inside),
        };
        found.ok_or_else(|| format!("{reference} is not in the spec"))
    }
}

impl Files {
    /// `$ref: Pet` is non-standard but common.
    fn component(&self, name: &str) -> Option<&Node> {
        let root = self.root();
        let places = [
            root.get("components")
                .and_then(|components| components.get("schemas")),
            root.get("definitions"),
        ];
        places.into_iter().flatten().find_map(|one| one.get(name))
    }
}

pub fn reference(node: &Node) -> Option<&str> {
    if !node.is_map() {
        return None;
    }
    let key = node.get("$ref").or_else(|| node.get("$dynamicRef"));
    key.and_then(Node::text)
}

fn is_bare_name(reference: &str) -> bool {
    !reference.contains(['/', '.', '#', ':'])
}

fn step<'n>(node: &'n Node, key: &str) -> Option<&'n Node> {
    let plain = key.replace("~1", "/").replace("~0", "~");
    let decoded: Cow<str> = percent_decode_str(&plain).decode_utf8_lossy();
    if node.is_map() {
        return node.get(&plain).or_else(|| node.get(&decoded));
    }
    node.list().get(key.parse::<usize>().ok()?)
}

/// `#name` points at the part with `$anchor: name`.
fn named<'n>(node: &'n Node, name: &str) -> Option<&'n Node> {
    let keys = ["$anchor", "$dynamicAnchor", "$id"];
    if keys
        .iter()
        .any(|key| node.get(key).and_then(Node::text) == Some(name))
    {
        return Some(node);
    }
    let inside = node.entries().iter().map(|(_, node)| node);
    inside
        .chain(node.list())
        .find_map(|child| named(child, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn load(files: &[(&'static str, &str)]) -> Files {
        let folder = Folder::new(files);
        Files::load(folder.bytes(files[0].0), &folder).unwrap()
    }

    fn follow(files: &Files, key: &str) -> Result<String, String> {
        let refs = Refs::new(files);
        let found = refs.follow(files.root().get(key).unwrap());
        found
            .map(|node| node.to_json().to_string())
            .map_err(|issue| format!("{} ({})", issue.text, files.describe(issue.at)))
    }

    #[test]
    fn references_reach_other_files_and_come_back() {
        let files = load(&[
            (
                "a.yaml",
                "x: {$ref: 'sâu/b.yaml#/một~1hai'}\ny: {$ref: '#/z'}\nz: 1\n",
            ),
            ("sâu/b.yaml", "một/hai: {$ref: '../c.json'}\n"),
            ("c.json", "{\"$ref\": \"a.yaml#/y\"}"),
        ]);
        assert_eq!(follow(&files, "x").unwrap(), "1");
        assert_eq!(follow(&files, "y").unwrap(), "1");
    }

    #[test]
    fn a_broken_reference_says_why_and_where() {
        let files = load(&[
            (
                "a.yaml",
                "x: {$ref: '#/không có'}\ny: {$ref: b.yaml}\nz: {$ref: '#/z'}\nw: {$ref: c.yaml}\n",
            ),
            ("c.yaml", "\n{a: 1"),
        ]);
        assert_eq!(
            follow(&files, "x").unwrap_err(),
            "#/không có is not in the spec (line 1)"
        );
        assert!(
            follow(&files, "y")
                .unwrap_err()
                .starts_with("could not read b.yaml: ")
        );
        assert!(follow(&files, "z").unwrap_err().contains("refers back"));
        let cut = follow(&files, "w").unwrap_err();
        assert!(
            cut.starts_with("could not read c.yaml: line 2 of that file, "),
            "{cut}"
        );
    }

    #[test]
    fn names_and_encoded_pointers_are_understood() {
        let files = load(&[(
            "a.yaml",
            "x: {$ref: '#/components/schemas/Th%C3%BA'}\ny: {$ref: Thú}\nz: {$ref: '#neo'}\n\
             components: {schemas: {Thú: {$anchor: neo, type: object}}}\n",
        )]);
        for key in ["x", "y", "z"] {
            assert!(follow(&files, key).unwrap().contains("neo"), "{key}");
        }
    }
}
