//! JSON as a user writes it in a body, read with the place of every value so one can be changed
//! without rewriting the rest. A `{{variable}}` may stand where a value goes.

/// Deeper than this is not a sample body anyone edits.
const DEEPEST: usize = 64;

#[derive(Debug)]
pub(super) struct Node {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

#[derive(Debug)]
pub(super) enum Kind {
    /// Members: name, where the name starts, where it ends, value.
    Object(Vec<(String, usize, usize, Node)>),
    Array(Vec<Node>),
    String,
    Number,
    Bool,
    Null,
    Variable,
}

impl Node {
    pub fn letter(&self) -> char {
        match self.kind {
            Kind::Object(_) => 'o',
            Kind::Array(_) => 'a',
            Kind::String => 's',
            Kind::Number => 'n',
            Kind::Bool => 'b',
            Kind::Null => '0',
            Kind::Variable => 'v',
        }
    }

    pub fn member(&self, name: &str) -> Option<&Node> {
        match &self.kind {
            Kind::Object(members) => members.iter().find(|one| one.0 == name).map(|one| &one.3),
            _ => None,
        }
    }

    /// The value written the one way, so layout and member order do not count as a change. Numbers
    /// stay as written: past 2^53 they would not survive being read.
    pub fn canonical(&self, text: &str) -> String {
        match &self.kind {
            Kind::Object(members) => {
                let mut all: Vec<String> = members
                    .iter()
                    .map(|one| format!("{:?}:{}", one.0, one.3.canonical(text)))
                    .collect();
                all.sort();
                format!("{{{}}}", all.join(","))
            }
            Kind::Array(items) => {
                let all: Vec<String> = items.iter().map(|one| one.canonical(text)).collect();
                format!("[{}]", all.join(","))
            }
            Kind::String => {
                let raw = &text[self.start..self.end];
                serde_json::from_str::<String>(raw)
                    .map_or_else(|_| raw.to_owned(), |read| format!("{read:?}"))
            }
            _ => text[self.start..self.end].to_owned(),
        }
    }
}

/// `None` when the text is not JSON this can safely change: broken, or a name written twice.
pub(super) fn parse(text: &str) -> Option<Node> {
    let mut reader = Reader { text, at: 0 };
    let node = reader.value(0)?;
    reader.space();
    (reader.at == text.len()).then_some(node)
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start_matches([' ', '\t', '\r', '\n']).len();
    }

    fn take(&mut self, wanted: char) -> bool {
        self.space();
        let found = self.rest().starts_with(wanted);
        if found {
            self.at += wanted.len_utf8();
        }
        found
    }

    fn value(&mut self, depth: usize) -> Option<Node> {
        if depth > DEEPEST {
            return None;
        }
        self.space();
        let start = self.at;
        let kind = if self.rest().starts_with("{{") {
            self.at += self.rest().find("}}")? + 2;
            Kind::Variable
        } else if self.take('{') {
            Kind::Object(self.members(depth)?)
        } else if self.take('[') {
            let mut items = vec![];
            while !self.take(']') {
                if !items.is_empty() && !self.take(',') {
                    return None;
                }
                items.push(self.value(depth + 1)?);
            }
            Kind::Array(items)
        } else if self.rest().starts_with('"') {
            self.string()?;
            Kind::String
        } else {
            let rest = self.rest();
            let end = rest
                .find([',', '}', ']', ' ', '\t', '\r', '\n'])
                .unwrap_or(rest.len());
            let kind = match &rest[..end] {
                "true" | "false" => Kind::Bool,
                "null" => Kind::Null,
                word if word.parse::<f64>().is_ok() => Kind::Number,
                _ => return None,
            };
            self.at += end;
            kind
        };
        Some(Node {
            start,
            end: self.at,
            kind,
        })
    }

    fn members(&mut self, depth: usize) -> Option<Vec<(String, usize, usize, Node)>> {
        let mut members: Vec<(String, usize, usize, Node)> = vec![];
        while !self.take('}') {
            if !members.is_empty() && !self.take(',') {
                return None;
            }
            self.space();
            let start = self.at;
            if !self.rest().starts_with('"') {
                return None;
            }
            self.string()?;
            let end = self.at;
            let name = serde_json::from_str::<String>(&self.text[start..end]).ok()?;
            if !self.take(':') || members.iter().any(|one| one.0 == name) {
                return None;
            }
            members.push((name, start, end, self.value(depth + 1)?));
        }
        Some(members)
    }

    fn string(&mut self) -> Option<()> {
        let bytes = self.text.as_bytes();
        let mut at = self.at + 1;
        while at < bytes.len() {
            match bytes[at] {
                b'\\' => at += 2,
                b'"' => {
                    self.at = at + 1;
                    return Some(());
                }
                _ => at += 1,
            }
        }
        None
    }
}

/// One step from the root to a value.
#[derive(Clone, Debug)]
pub(super) enum Step {
    Name(String),
    Item(usize),
}

#[derive(Debug)]
pub(super) enum Edit {
    Replace(Vec<Step>, String),
    Remove(Vec<Step>),
    /// A member added to the object at the path.
    Insert(Vec<Step>, String, String),
}

fn find<'n>(node: &'n Node, path: &[Step]) -> Option<&'n Node> {
    path.iter()
        .try_fold(node, |node, step| match (step, &node.kind) {
            (Step::Name(name), Kind::Object(_)) => node.member(name),
            (Step::Item(at), Kind::Array(items)) => items.get(*at),
            _ => None,
        })
}

/// Changes the text one edit at a time, keeping indentation, member order and everything else.
pub(super) fn apply(text: &str, edits: &[Edit]) -> String {
    let mut text = text.to_owned();
    for edit in edits {
        if let Some(next) = parse(&text).and_then(|root| apply_one(&text, &root, edit)) {
            text = next;
        }
    }
    text
}

fn apply_one(text: &str, root: &Node, edit: &Edit) -> Option<String> {
    let mut next = text.to_owned();
    match edit {
        Edit::Replace(path, raw) => {
            let node = find(root, path)?;
            next.replace_range(node.start..node.end, &indented(raw, text, node.start));
        }
        Edit::Remove(path) => {
            let (Step::Name(name), holder) = path.split_last()? else {
                return None;
            };
            let holder = find(root, holder)?;
            let Kind::Object(members) = &holder.kind else {
                return None;
            };
            let at = members.iter().position(|one| one.0 == *name)?;
            let range = match (members.get(at + 1), at.checked_sub(1)) {
                (Some(after), _) => members[at].1..after.1,
                (None, Some(before)) => members[before].3.end..members[at].3.end,
                (None, None) => holder.start + 1..holder.end - 1,
            };
            next.replace_range(range, "");
        }
        Edit::Insert(path, name, raw) => {
            let holder = find(root, path)?;
            let Kind::Object(members) = &holder.kind else {
                return None;
            };
            let name = serde_json::Value::String(name.clone()).to_string();
            let Some((_, start, end, value)) = members.last() else {
                let outer = indent_at(text, holder.start);
                let inner = format!("{outer}  ");
                let raw = raw.replace('\n', &format!("\n{inner}"));
                let made = format!("{{\n{inner}{name}: {raw}\n{outer}}}");
                next.replace_range(holder.start..holder.end, &made);
                return Some(next);
            };
            let before = match members.len().checked_sub(2) {
                Some(at) => text[members[at].3.end..*start].to_owned(),
                None => format!(",{}", &text[holder.start + 1..*start]),
            };
            let colon = &text[*end..value.start];
            let raw = match before.contains('\n') {
                true => indented(raw, text, *start),
                false => compact(raw),
            };
            next.insert_str(value.end, &format!("{before}{name}{colon}{raw}"));
        }
    }
    Some(next)
}

fn indent_at(text: &str, at: usize) -> &str {
    let line = &text[text[..at].rfind('\n').map_or(0, |found| found + 1)..at];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

fn indented(raw: &str, text: &str, at: usize) -> String {
    raw.replace('\n', &format!("\n{}", indent_at(text, at)))
}

/// A value written over several lines, put on one.
fn compact(raw: &str) -> String {
    match raw.contains('\n') {
        true => raw.lines().map(str::trim).collect::<Vec<_>>().join(""),
        false => raw.to_owned(),
    }
}

/// The text of a value taken out of its document, with the indentation it had there removed.
pub(super) fn lifted(node: &Node, text: &str) -> String {
    let indent = indent_at(text, node.start);
    text[node.start..node.end].replace(&format!("\n{indent}"), "\n")
}
