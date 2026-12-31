//! The files of a spec.

use std::{cell::OnceCell, collections::HashMap};

use apivo_exchange::{Beside, Unreadable, decode};
use percent_encoding::percent_decode_str;
use sha2::{Digest, Sha256};

use crate::read::{self, At, Node, Value, line_and_column};

/// Real specs have at most a few thousand files. More than that probably means files that reference each other forever.
const MOST_FILES: usize = 10_000;

/// A problem in the spec that was skipped so the rest could be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub text: String,
    pub at: At,
}

impl Issue {
    pub fn new(at: At, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            at,
        }
    }
}

pub struct Files {
    files: Vec<File>,
    /// By path relative to the root file. The error says why it could not be read, to report where it is needed.
    pub known: HashMap<String, Result<u16, String>>,
    /// The spec converted to the shape of OpenAPI, when the source is written in another language.
    converted: Option<Node>,
    address: Option<String>,
}

struct File {
    /// Empty for the root file.
    path: String,
    text: String,
    /// Start of each line, computed at the first diagnostic.
    lines: OnceCell<Vec<usize>>,
    root: Node,
    /// Text living inside another file, such as a JSON Schema written in a string, reports errors where it is held.
    within: Option<At>,
}

impl File {
    fn line_and_column(&self, offset: usize) -> (usize, usize) {
        let lines = self.lines.get_or_init(|| {
            let ends = self.text.match_indices('\n').map(|(at, _)| at + 1);
            std::iter::once(0).chain(ends).collect()
        });
        let line = lines.partition_point(|start| *start <= offset);
        let start = lines[line - 1];
        let (_, column) = line_and_column(&self.text[start..], offset - start);
        (line, column)
    }
}

impl Files {
    /// Changes when the text of any of the files does.
    pub fn fingerprint(&self) -> String {
        let mut all = Sha256::new();
        for file in &self.files {
            all.update(file.path.as_bytes());
            all.update([0]);
            all.update(file.text.as_bytes());
            all.update([0]);
        }
        let digest = all.finalize();
        digest[..8]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// Read the root file and every file it references, directly or through other files.
    pub fn load(bytes: &[u8], beside: &dyn Beside) -> Result<Self, Unreadable> {
        let mut files = Self::alone(bytes, beside)?;
        files.open_mentioned(0, beside);
        Ok(files)
    }

    /// Read the root file only.
    pub fn alone(bytes: &[u8], beside: &dyn Beside) -> Result<Self, Unreadable> {
        let mut files = Self {
            files: vec![],
            known: HashMap::new(),
            converted: None,
            address: beside.address().map(str::to_owned),
        };
        files.add(String::new(), decode(bytes).into_owned())?;
        files.known.insert(String::new(), Ok(0));
        Ok(files)
    }

    /// Read every file referenced by `$ref` in file number `next` and the files after it.
    pub fn open_mentioned(&mut self, mut next: usize, beside: &dyn Beside) {
        while next < self.files.len() {
            let mut wanted = vec![];
            outside_references(&self.files[next].root, &mut wanted);
            let base = self.files[next].path.clone();
            for reference in wanted {
                // If broken, the place that needs the file will say why.
                let _ = self.open(&join(&base, &reference), beside);
            }
            next += 1;
        }
    }

    fn add(&mut self, path: String, text: String) -> Result<u16, Unreadable> {
        let file = self.files.len() as u16;
        let root = match path.rsplit_once('.') {
            Some((_, "md" | "txt" | "xml" | "xsd" | "html")) => {
                Node::text_at(At { file, offset: 0 }, &text)
            }
            end => match read::parse(&text, file) {
                Ok(root) => root,
                // Unknown extensions, such as a music file used as an example, need not have any syntax.
                Err(_) if end.is_some_and(|(_, end)| !is_data(end)) => {
                    let is_binary = text.contains(['\0', '\u{fffd}']);
                    let at = At { file, offset: 0 };
                    if is_binary {
                        Node::new(at, Value::Null)
                    } else {
                        Node::text_at(at, &text)
                    }
                }
                Err(broken) => {
                    return Err(Unreadable {
                        at: Some(line_and_column(&text, broken.offset)),
                        message: broken.reason,
                    });
                }
            },
        };
        self.files.push(File {
            path,
            text,
            lines: OnceCell::new(),
            root,
            within: None,
        });
        Ok(file)
    }

    /// Read a file next to the root file. Does nothing if already read.
    pub fn open(&mut self, path: &str, beside: &dyn Beside) -> Result<u16, String> {
        if let Some(known) = self.known.get(path) {
            return known.clone();
        }
        let opened = if self.files.len() >= MOST_FILES {
            Err(format!("this spec references more than {MOST_FILES} files"))
        } else {
            beside
                .read(path)
                .map_err(|error| error.to_string())
                .and_then(|bytes| {
                    self.add(path.to_owned(), decode(&bytes).into_owned())
                        .map_err(|error| match error.at {
                            Some((line, _)) => format!("line {line} of that file, {error}"),
                            None => error.to_string(),
                        })
                })
        };
        self.known.insert(path.to_owned(), opened.clone());
        opened
    }

    /// Add a piece of text with its own syntax, such as a JSON Schema inside a string of another file.
    pub fn open_text(&mut self, text: &str, within: At) -> Result<u16, Issue> {
        let file = self
            .add(String::new(), text.to_owned())
            .map_err(|error| Issue::new(within, error.to_string()))?;
        self.files[usize::from(file)].within = Some(within);
        Ok(file)
    }

    pub fn convert(&mut self, node: Node) {
        self.converted = Some(node);
    }

    pub fn root(&self) -> &Node {
        self.converted.as_ref().unwrap_or(&self.files[0].root)
    }

    pub fn file(&self, file: u16) -> &Node {
        &self.files[usize::from(file)].root
    }

    pub fn text(&self, file: u16) -> &str {
        &self.files[usize::from(file)].text
    }

    pub fn path(&self, file: u16) -> &str {
        &self.files[usize::from(file)].path
    }

    pub fn address(&self) -> Option<&str> {
        self.address.as_deref()
    }

    /// "line 12", with the file name when the place is not in the root file.
    pub fn describe(&self, at: At) -> String {
        let file = &self.files[usize::from(at.file)];
        if let Some(within) = file.within {
            return self.describe(within);
        }
        let (line, column) = file.line_and_column(at.offset as usize);
        // With the whole file on one line, a line number does not help.
        let place = if line == 1 && !file.text.trim_end().contains('\n') {
            format!("column {column}")
        } else {
            format!("line {line}")
        };
        match file.path.as_str() {
            "" => place,
            path => format!("{path}, {place}"),
        }
    }

    /// A JSON Schema inside a spec written in another language still resolves `#/…` from its own root.
    pub fn is_converted(&self, file: u16) -> bool {
        self.converted.is_some() && !self.is_json(file)
    }

    pub fn is_json(&self, file: u16) -> bool {
        let text = &self.files[usize::from(file)].text;
        text.trim_start().starts_with('{')
    }
}

fn is_data(end: &str) -> bool {
    matches!(end, "json" | "yaml" | "yml" | "raml")
}

/// The file part of every `$ref` pointing outside.
fn outside_references(node: &Node, wanted: &mut Vec<String>) {
    for (key, value) in node.entries() {
        if matches!(&**key, "$ref" | "externalValue")
            && let Some(reference) = value.text()
        {
            let path = reference.split('#').next().unwrap_or_default();
            if !path.is_empty() {
                wanted.push(path.to_owned());
            }
        }
        outside_references(value, wanted);
    }
    for item in node.list() {
        outside_references(item, wanted);
    }
}

/// Path relative to the root file of a file referenced from `base`.
pub fn join(base: &str, reference: &str) -> String {
    if reference.contains("://") {
        return reference.to_owned();
    }
    if base.contains("://") {
        let whole = url::Url::parse(base).and_then(|base| base.join(reference));
        return whole.map_or_else(|_| reference.to_owned(), Into::into);
    }
    let reference = percent_decode_str(reference).decode_utf8_lossy();
    // A path from the server root only means something when the spec was downloaded from the web.
    let from_root = reference.starts_with('/');
    let base = if from_root { "" } else { base };
    let start = if from_root || base.starts_with('/') {
        "/"
    } else {
        ""
    };
    let dir = base.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut parts: Vec<&str> = vec![];
    for part in dir.split('/').chain(reference.split(['/', '\\'])) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    format!("{start}{}", parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_joined_like_links() {
        for (base, reference, expected) in [
            ("", "./a.yaml", "a.yaml"),
            ("x/y.yaml", "../z/a%20b.yaml", "z/a b.yaml"),
            ("x/y.yaml", "../../a.yaml", "../a.yaml"),
            ("x/y.yaml", "/z/a.yaml", "/z/a.yaml"),
            ("/z/a.yaml", "b.yaml", "/z/b.yaml"),
            ("https://a.vn/x/y.yaml", "../b.yaml", "https://a.vn/b.yaml"),
            ("x.yaml", "https://a.vn/b.yaml", "https://a.vn/b.yaml"),
        ] {
            assert_eq!(join(base, reference), expected, "{base} {reference}");
        }
    }
}
