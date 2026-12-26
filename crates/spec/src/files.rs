//! Các file của một đặc tả, và cách đi theo `$ref` từ chỗ này sang chỗ khác.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, hash_map::Entry},
};

use percent_encoding::percent_decode_str;
use s1post_exchange::{Beside, Unreadable, decode};

use crate::read::{self, At, Node, Value, line_and_column};

/// Đặc tả thật chia nhiều nhất vài nghìn file. Hơn thế thì có lẽ là các file nhắc lẫn nhau mãi.
const MOST_FILES: usize = 10_000;
const LONGEST_CHAIN: usize = 50;

/// Một chỗ sai trong đặc tả, đã bỏ qua để đọc tiếp phần còn lại.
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
    /// Theo đường dẫn tính từ file chính. Lỗi là lý do không đọc được, để nói khi có chỗ cần tới nó.
    known: HashMap<String, Result<u16, String>>,
    /// Đặc tả đã đổi sang hình dạng của OpenAPI, khi file gốc viết bằng ngôn ngữ khác.
    converted: Option<Node>,
    address: Option<String>,
}

struct File {
    /// Trống với file chính.
    path: String,
    text: String,
    root: Node,
    /// Chữ nằm trong một file khác, ví dụ JSON Schema viết trong chuỗi, thì báo lỗi ở chỗ chứa nó.
    within: Option<At>,
}

impl Files {
    /// Đọc file chính và mọi file nó nhắc tới, trực tiếp hay qua file khác.
    pub fn load(bytes: &[u8], beside: &dyn Beside) -> Result<Self, Unreadable> {
        let mut files = Self::alone(bytes, beside)?;
        files.open_mentioned(0, beside);
        Ok(files)
    }

    /// Chỉ đọc file chính.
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

    /// Đọc mọi file được nhắc tới bằng `$ref` trong file thứ `next` và các file sau nó.
    pub fn open_mentioned(&mut self, mut next: usize, beside: &dyn Beside) {
        while next < self.files.len() {
            let mut wanted = vec![];
            outside_references(&self.files[next].root, &mut wanted);
            let base = self.files[next].path.clone();
            for reference in wanted {
                // Hỏng thì chỗ cần tới file đó sẽ nói lý do.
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
                // Đuôi lạ, ví dụ file nhạc làm ví dụ, thì không đòi nó phải có cú pháp gì.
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
            root,
            within: None,
        });
        Ok(file)
    }

    /// Đọc một file nằm cạnh file chính. Đã đọc rồi thì thôi.
    pub fn open(&mut self, path: &str, beside: &dyn Beside) -> Result<u16, String> {
        if let Some(known) = self.known.get(path) {
            return known.clone();
        }
        let opened = if self.files.len() >= MOST_FILES {
            Err(format!("đặc tả này nhắc tới hơn {MOST_FILES} file"))
        } else {
            beside
                .read(path)
                .map_err(|error| error.to_string())
                .and_then(|bytes| {
                    self.add(path.to_owned(), decode(&bytes).into_owned())
                        .map_err(|error| match error.at {
                            Some((line, _)) => format!("dòng {line} của file đó, {error}"),
                            None => error.to_string(),
                        })
                })
        };
        self.known.insert(path.to_owned(), opened.clone());
        opened
    }

    /// Thêm một phần chữ có cú pháp riêng, ví dụ JSON Schema nằm trong một chuỗi của file khác.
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

    /// "dòng 12", kèm tên file khi chỗ đó không nằm trong file chính.
    pub fn describe(&self, at: At) -> String {
        let file = &self.files[usize::from(at.file)];
        if let Some(within) = file.within {
            return self.describe(within);
        }
        let (line, column) = line_and_column(&file.text, at.offset as usize);
        // Cả file nằm trên một dòng thì số dòng không giúp được gì.
        let place = if line == 1 && !file.text.trim_end().contains('\n') {
            format!("cột {column}")
        } else {
            format!("dòng {line}")
        };
        match file.path.as_str() {
            "" => place,
            path => format!("{path}, {place}"),
        }
    }

    /// JSON Schema nằm trong đặc tả viết bằng ngôn ngữ khác vẫn tính `#/…` từ gốc của chính nó.
    fn is_converted(&self, file: u16) -> bool {
        self.converted.is_some() && !self.is_json(file)
    }

    pub fn is_json(&self, file: u16) -> bool {
        let text = &self.files[usize::from(file)].text;
        text.trim_start().starts_with('{')
    }
}

/// Đi theo `$ref`. Mỗi chỗ chỉ tìm một lần, vì một đặc tả lớn nhắc lại cùng một chỗ hàng nghìn lần.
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

    /// Chỗ mà `node` trỏ tới, hoặc chính nó khi nó không trỏ đi đâu.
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
            format!("{} trỏ vòng về chính nó", reference(node).unwrap_or("$ref")),
        ))
    }

    /// Nơi `reference` trỏ tới khi nó được viết trong `file`.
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
                        .ok_or_else(|| format!("{reference} không có trong đặc tả"));
                }
                Some(Err(reason)) => return Err(format!("không đọc được {path}: {reason}")),
                None => return Err(format!("{reference} không có trong đặc tả")),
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
        found.ok_or_else(|| format!("{reference} không có trong đặc tả"))
    }
}

impl Files {
    /// `$ref: Pet` là cách viết sai chuẩn nhưng hay gặp.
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

fn is_data(end: &str) -> bool {
    matches!(end, "json" | "yaml" | "yml" | "raml")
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

/// `#tên` trỏ tới phần có `$anchor: tên`.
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

/// Phần chỉ file của mọi `$ref` trỏ ra ngoài.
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

/// Đường dẫn tính từ file chính của một file được nhắc tới trong `base`.
pub fn join(base: &str, reference: &str) -> String {
    if reference.contains("://") {
        return reference.to_owned();
    }
    if base.contains("://") {
        let whole = url::Url::parse(base).and_then(|base| base.join(reference));
        return whole.map_or_else(|_| reference.to_owned(), Into::into);
    }
    let reference = percent_decode_str(reference).decode_utf8_lossy();
    // Đường dẫn tính từ gốc của máy chủ, chỉ có nghĩa khi đặc tả được tải từ web.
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
            "#/không có không có trong đặc tả (dòng 1)"
        );
        assert!(
            follow(&files, "y")
                .unwrap_err()
                .starts_with("không đọc được b.yaml: ")
        );
        assert!(follow(&files, "z").unwrap_err().contains("trỏ vòng"));
        let cut = follow(&files, "w").unwrap_err();
        assert!(
            cut.starts_with("không đọc được c.yaml: dòng 2 của file đó, "),
            "{cut}"
        );
    }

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
