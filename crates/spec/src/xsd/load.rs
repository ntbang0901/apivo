//! Read a WSDL or WADL with every file it `import`s or `include`s, and gather their schemas.

use std::collections::HashSet;

use s1post_exchange::{
    Beside, Unreadable,
    xml::{self, Document, Element},
};

use super::{Schemas, XSD};
use crate::files::join;

pub const WSDL_11: &str = "http://schemas.xmlsoap.org/wsdl/";
pub const WSDL_20: &str = "http://www.w3.org/ns/wsdl";
/// Every generation of WADL has this text in its namespace.
pub const WADL: &str = "wadl";

const MOST_FILES: usize = 500;
/// Standard schemas every tool references, already known to the app so there is no need to read them.
const BUILT_IN: [&str; 2] = [
    "http://schemas.xmlsoap.org/soap/encoding/",
    "http://www.w3.org/XML/1998/namespace",
];

pub struct Loaded {
    pub document: Document,
    /// Namespace of the file that `include`s it, for a schema that declares none.
    pub inherited: String,
}

pub struct Sources {
    /// The root file comes first.
    pub files: Vec<Loaded>,
    /// Referenced files that could not be read, with the reason shown to the user.
    pub missing: Vec<String>,
}

struct Wanted {
    path: String,
    inherited: String,
}

pub fn load(bytes: &[u8], beside: &dyn Beside) -> Result<Sources, Unreadable> {
    let mut sources = Sources {
        files: vec![Loaded {
            document: xml::parse(bytes)?,
            inherited: String::new(),
        }],
        missing: vec![],
    };
    let mut seen = HashSet::from([String::new()]);
    let mut waiting = vec![];
    mentioned("", &sources.files[0], &mut waiting);
    while let Some(Wanted { path, inherited }) = waiting.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        if seen.len() > MOST_FILES {
            sources.missing.push(format!(
                "This file references more than {MOST_FILES} other files, the rest were skipped"
            ));
            break;
        }
        match read(&path, bytes, beside) {
            Ok(None) => {}
            Ok(Some(document)) => {
                let loaded = Loaded {
                    document,
                    inherited,
                };
                mentioned(&path, &loaded, &mut waiting);
                sources.files.push(loaded);
            }
            Err(reason) => sources.missing.push(reason),
        }
    }
    Ok(sources)
}

impl Sources {
    pub fn schemas(&self) -> Schemas<'_> {
        let mut schemas = Schemas::default();
        for file in &self.files {
            let root = &file.document.root;
            let mut all = vec![root];
            all.extend(root.descendants());
            let is_schema =
                |element: &&Element| element.name == "schema" && &*element.namespace == XSD;
            for schema in all.into_iter().filter(is_schema) {
                schemas.add(schema, &file.inherited);
            }
        }
        schemas
    }

    /// Every prefix declared anywhere in the files.
    pub fn prefixes(&self) -> Vec<(String, String)> {
        let mut found = vec![];
        for file in &self.files {
            let root = &file.document.root;
            let mut all = vec![root];
            all.extend(root.descendants());
            for element in all {
                for (prefix, namespace) in element.namespaces() {
                    found.push((prefix.to_owned(), namespace.to_owned()));
                }
            }
        }
        found
    }
}

/// `None` when that is the root file `root`: two files including each other do not read it again.
fn read(path: &str, root: &[u8], beside: &dyn Beside) -> Result<Option<Document>, String> {
    if path.contains("://") && beside.address().is_none() {
        return Err(format!(
            "{path} was not read because it is on the network. Paste the address of the description file so the app can download this one too"
        ));
    }
    let bytes = beside
        .read(path)
        .map_err(|error| format!("Could not read {path}: {error}"))?;
    if bytes == root {
        return Ok(None);
    }
    xml::parse(&bytes).map(Some).map_err(|error| {
        let line = error.at.map_or(0, |(line, _)| line);
        format!("Could not read {path}, line {line}: {error}")
    })
}

/// The files that `file` references.
fn mentioned(path: &str, file: &Loaded, into: &mut Vec<Wanted>) {
    let root = &file.document.root;
    let mut all = vec![root];
    all.extend(root.descendants());
    // Push in reverse so they come out in file order.
    for element in all.iter().rev() {
        let is_wsdl = [WSDL_11, WSDL_20].contains(&&*element.namespace);
        let location = match (element.name.as_str(), &*element.namespace) {
            ("import" | "include", _) if is_wsdl => element.value("location"),
            ("import" | "include" | "redefine", XSD) => element.value("schemaLocation"),
            ("include", space) if space.contains(WADL) => element.value("href"),
            _ => continue,
        };
        if location.is_empty() || BUILT_IN.contains(&element.value("namespace")) {
            continue;
        }
        let inherited = match element.name.as_str() {
            "import" => String::new(),
            _ => including(root, element, &file.inherited),
        };
        into.push(Wanted {
            path: join(path, location),
            inherited,
        });
    }
}

/// Namespace of the schema that holds the `include` element.
fn including(root: &Element, include: &Element, inherited: &str) -> String {
    let mut schemas = vec![root];
    schemas.extend(root.descendants());
    let owner = schemas.into_iter().find(|element| {
        element.name == "schema" && element.elements().any(|child| std::ptr::eq(child, include))
    });
    match owner.map(|schema| schema.value("targetNamespace")) {
        Some(namespace) if !namespace.is_empty() => namespace.to_owned(),
        _ => inherited.to_owned(),
    }
}
