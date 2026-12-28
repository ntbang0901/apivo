use super::Converter;
use crate::{
    files::join,
    read::{Node, Value},
};

const DEEPEST: usize = 60;
/// A small file that references itself many times can expand enormously.
const MOST_INCLUDES: usize = 20_000;

impl Converter<'_> {
    /// A copy of a file with every `!include` and `uses` replaced by the real content.
    pub(super) fn expanded_file(&mut self, file: u16, depth: usize) -> Node {
        let mut root = self.files.file(file).clone();
        let mut count = 0;
        self.expand(&mut root, depth, &mut count);
        root
    }

    fn expand(&mut self, node: &mut Node, depth: usize, count: &mut usize) {
        if depth > DEEPEST || *count > MOST_INCLUDES {
            if *count <= MOST_INCLUDES || !matches!(node.value, Value::Null) {
                node.value = Value::Null;
            }
            return;
        }
        match &mut node.value {
            Value::Include(path) => {
                let path = path.to_string();
                *count += 1;
                if let Some(included) = self.included(node, &path) {
                    *node = included;
                    self.expand(node, depth + 1, count);
                    if let Some(scope) = self.scopes.get(&node.at.file).cloned()
                        && let Some(uses) = node.get("uses").cloned()
                    {
                        self.collect(&Node::map_at(node.at, vec![("uses", uses)]), &scope);
                    }
                } else {
                    node.value = Value::Null;
                }
            }
            Value::List(items) => {
                for item in items {
                    self.expand(item, depth + 1, count);
                }
            }
            Value::Map(entries) => {
                for (key, value) in entries {
                    if **key == *"uses" {
                        self.libraries(value, depth, count);
                    } else {
                        self.expand(value, depth + 1, count);
                    }
                }
            }
            _ => {}
        }
    }

    fn included(&mut self, node: &Node, path: &str) -> Option<Node> {
        let from = node.at.file;
        let whole = join(self.files.path(from), path);
        match self.files.open(&whole, self.beside) {
            Ok(file) => {
                let mut scope = self.scopes.get(&from).cloned().unwrap_or_default();
                let root = self.files.file(file).clone();
                // A fragment with its own `uses` is the only one that understands its library names.
                if root.has("uses") {
                    scope += &format!("#{file}.");
                }
                self.scopes.entry(file).or_insert(scope);
                Some(root)
            }
            Err(reason) => {
                self.issue(node.at, format!("could not read {whole}: {reason}"));
                None
            }
        }
    }

    /// `uses: {name: path}` becomes `uses: {name: content}`.
    fn libraries(&mut self, uses: &mut Node, depth: usize, count: &mut usize) {
        let Value::Map(entries) = &mut uses.value else {
            return;
        };
        for (_, library) in entries {
            let Some(path) = library.text().map(str::to_owned) else {
                continue;
            };
            *count += 1;
            let found = self.included(library, &path);
            *library = found.unwrap_or_default();
            // Each library level counts as several plain ones, so two libraries using each other stop early.
            self.expand(library, depth + 8, count);
        }
    }
}
