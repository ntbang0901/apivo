//! Read a project from one file, or assemble it from the files of a composite project.

use crate::{
    Beside, Source, Unreadable,
    xml::{self, Document, Element, Node},
};

pub struct Files {
    root: Document,
    /// Files of a composite project, by path relative to the project folder.
    parts: Vec<(String, Document)>,
    /// Files of a composite project that could not be read, with the reason.
    pub broken: Vec<String>,
}

pub struct Project<'a> {
    pub root: &'a Element,
    pub interfaces: Vec<&'a Element>,
    pub suites: Vec<Suite<'a>>,
    /// The rest of a composite project, such as load tests.
    pub loose: Vec<&'a Element>,
    pub broken: &'a [String],
}

pub struct Suite<'a> {
    pub node: &'a Element,
    pub cases: Vec<&'a Element>,
}

pub fn load(source: &Source, beside: &dyn Beside) -> Result<Files, Unreadable> {
    let root = xml::parse(source.bytes)?;
    let mut files = Files {
        parts: vec![],
        broken: vec![],
        root,
    };
    let top = &files.root.root;
    if top.child("encryptedContent").is_some() {
        return Err(Unreadable::new(
            "this project is password protected. Open it in SoapUI, remove the password and export it again",
        ));
    }
    let is_inline = top.child("interface").is_some() || top.child("testSuite").is_some();
    if !is_inline && source.name == "settings.xml" {
        for path in beside.list() {
            let is_part = path.ends_with(".xml") && path != source.name;
            if !is_part {
                continue;
            }
            let read = beside
                .read(&path)
                .map_err(|error| error.to_string())
                .and_then(|bytes| xml::parse(&bytes).map_err(|error| error.to_string()));
            match read {
                Ok(document) => files.parts.push((path, document)),
                Err(reason) => files.broken.push(format!("{path}: {reason}")),
            }
        }
        // `element.order` records the order of parts in each folder.
        order(&mut files.parts, beside);
        join_interfaces(&mut files.parts);
    }
    Ok(files)
}

/// A composite project splits each resource and operation of an interface into its own file.
fn join_interfaces(parts: &mut Vec<(String, Document)>) {
    fn folder(path: &str) -> &str {
        path.rsplit_once('/').map_or("", |(dir, _)| dir)
    }
    let (calls, mut rest): (Vec<_>, Vec<_>) = std::mem::take(parts)
        .into_iter()
        .partition(|(_, one)| matches!(one.root.name.as_str(), "resource" | "operation"));
    for (path, call) in calls {
        let owner = rest
            .iter_mut()
            .find(|(other, one)| one.root.name == "interface" && folder(other) == folder(&path));
        if let Some((_, owner)) = owner {
            owner.root.children.push(Node::Element(call.root));
        }
    }
    *parts = rest;
}

/// Order files by the `element.order` of their folder, unlisted ones by name.
fn order(parts: &mut [(String, Document)], beside: &dyn Beside) {
    let rank = |path: &str, name: &str| {
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
        let list = match dir {
            "" => "element.order".to_owned(),
            dir => format!("{dir}/element.order"),
        };
        let text = beside
            .read(&list)
            .map(|bytes| crate::decode(&bytes).into_owned());
        let text = text.unwrap_or_default();
        let stem = file.trim_end_matches(".xml");
        text.lines()
            .map(str::trim)
            .position(|line| line == name || line == stem || line == file)
            .unwrap_or(usize::MAX)
    };
    // Test suites (`<folder>/settings.xml`) are ordered by folder name in the project's list.
    parts.sort_by_cached_key(|(path, document)| {
        let name = document.root.value("name").to_owned();
        match path.rsplit_once('/') {
            Some((dir, "settings.xml")) => (rank(dir, &name), path.clone()),
            _ => (rank(path, &name), path.clone()),
        }
    });
}

impl Files {
    pub fn project(&self) -> Result<Project<'_>, Unreadable> {
        let root = &self.root.root;
        let mut project = Project {
            root,
            interfaces: root.children_named("interface").collect(),
            suites: root
                .children_named("testSuite")
                .map(|node| Suite {
                    node,
                    cases: node.children_named("testCase").collect(),
                })
                .collect(),
            loose: vec![],
            broken: &self.broken,
        };
        for (path, document) in &self.parts {
            let node = &document.root;
            match node.name.as_str() {
                "interface" => project.interfaces.push(node),
                "testSuite" => {
                    let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
                    let cases = self
                        .parts
                        .iter()
                        .filter(|(other, part)| {
                            other
                                .rsplit_once('/')
                                .is_some_and(|(parent, _)| parent == dir)
                                && part.root.name == "testCase"
                        })
                        .map(|(_, part)| &part.root)
                        .collect();
                    project.suites.push(Suite { node, cases });
                }
                "testCase" => {}
                _ => project.loose.push(node),
            }
        }
        if project.interfaces.is_empty() && project.suites.is_empty() {
            let message = if self.parts.is_empty() && root.child("interface").is_none() {
                "this project has no interfaces or test suites. For a composite project, pick \
                the whole project folder"
            } else {
                "this project has no interfaces or test suites"
            };
            return Err(Unreadable::new(message));
        }
        Ok(project)
    }
}
