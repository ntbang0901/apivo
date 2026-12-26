//! Đọc WSDL hay WADL cùng mọi file nó `import` hay `include`, và gom các schema trong đó.

use std::collections::HashSet;

use s1post_exchange::{
    Beside, Unreadable,
    xml::{self, Document, Element},
};

use super::{Schemas, XSD};
use crate::files::join;

pub const WSDL_11: &str = "http://schemas.xmlsoap.org/wsdl/";
pub const WSDL_20: &str = "http://www.w3.org/ns/wsdl";
/// Mọi đời của WADL đều có chữ này trong không gian tên.
pub const WADL: &str = "wadl";

const MOST_FILES: usize = 500;
/// Schema chuẩn mà công cụ nào cũng nhắc tới, app đã hiểu sẵn nên không cần đọc.
const BUILT_IN: [&str; 2] = [
    "http://schemas.xmlsoap.org/soap/encoding/",
    "http://www.w3.org/XML/1998/namespace",
];

pub struct Loaded {
    pub document: Document,
    /// Không gian tên của file `include` nó, cho schema không tự khai.
    pub inherited: String,
}

pub struct Sources {
    /// File chính đứng đầu.
    pub files: Vec<Loaded>,
    /// Những file nhắc tới mà không đọc được, kèm lý do cho người dùng.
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
                "File này nhắc tới hơn {MOST_FILES} file khác, phần còn lại bị bỏ"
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

    /// Mọi tiền tố khai ở bất cứ đâu trong các file.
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

/// `None` khi đó lại là file gốc `root`: hai file nhắc lẫn nhau thì không đọc nó lần nữa.
fn read(path: &str, root: &[u8], beside: &dyn Beside) -> Result<Option<Document>, String> {
    if path.contains("://") && beside.address().is_none() {
        return Err(format!(
            "Chưa đọc {path} vì nó ở trên mạng. Dán địa chỉ của file mô tả vào để app tải được cả file này"
        ));
    }
    let bytes = beside
        .read(path)
        .map_err(|error| format!("Không đọc được {path}: {error}"))?;
    if bytes == root {
        return Ok(None);
    }
    xml::parse(&bytes).map(Some).map_err(|error| {
        let line = error.at.map_or(0, |(line, _)| line);
        format!("Không đọc được {path}, dòng {line}: {error}")
    })
}

/// Những file mà `file` nhắc tới.
fn mentioned(path: &str, file: &Loaded, into: &mut Vec<Wanted>) {
    let root = &file.document.root;
    let mut all = vec![root];
    all.extend(root.descendants());
    // Đẩy ngược để lấy ra theo đúng thứ tự trong file.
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

/// Không gian tên của schema chứa thẻ `include`.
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
