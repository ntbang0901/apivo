//! Biến đi vào dòng `@tên = giá trị` đầu mỗi file hay vào `http-client.env.json`. Bí mật chỉ nằm trong
//! `http-client.private.env.json`, file mà người ta không đưa lên Git.

use std::collections::HashSet;

use s1post_core::{Variable, value_to_text};
use s1post_model::Collection;
use s1post_store::{VariableDoc, scope_from_environment};
use serde_json::{Map, Value};

use super::{PRIVATE, PUBLIC};
use crate::write::{Export, OutFile, environments::flattened};

/// Môi trường dựng ra khi có biến cần ghi mà người dùng không chọn môi trường nào.
const DEFAULT: &str = "default";

/// Dòng `@tên = giá trị` không chứa được tên có khoảng trắng hay dấu `=`, và giá trị nhiều dòng.
fn fits_a_line(name: &str, value: &str) -> bool {
    !name.contains(|c: char| c.is_whitespace() || c == '=') && !value.contains(['\r', '\n'])
}

pub(super) struct Variables {
    /// Dòng `@` đầu file của từng collection.
    heads: Vec<String>,
    public: Map<String, Value>,
    private: Map<String, Value>,
}

impl Variables {
    pub fn of(export: &Export, collections: &[Collection], inline: bool) -> Self {
        let environments: Vec<(String, Vec<Variable>)> = flattened(export)
            .into_iter()
            .map(|(_, doc, _)| {
                let values = scope_from_environment(None, &doc).values;
                (doc.name, values)
            })
            .collect();
        // Dòng `@` thắng môi trường, nên biến mà môi trường cũng có thì không được ghi ở đó.
        let taken: HashSet<&str> = environments
            .iter()
            .flat_map(|(_, values)| values)
            .filter(|variable| !variable.disabled)
            .map(|variable| variable.key.as_str())
            .collect();
        let globals = export.globals.iter().flat_map(|doc| {
            let variable = |one: &VariableDoc| {
                let mut plain = Variable::new(&one.name, one.value.clone().unwrap_or_default());
                plain.kind = one.secret.then(|| "secret".into());
                plain.disabled = !one.enabled;
                plain
            };
            doc.variables.iter().map(variable)
        });
        let globals: Vec<Variable> = globals.collect();

        let mut shared = Map::new();
        let mut secrets = Map::new();
        let mut heads = vec![];
        let none = Collection::default();
        let scopes = collections
            .iter()
            .chain(collections.is_empty().then_some(&none));
        for collection in scopes {
            let mut head = String::new();
            // Biến của collection thắng biến toàn cục cùng tên.
            let mut seen: Vec<&Variable> = vec![];
            for variable in globals.iter().chain(&collection.variables) {
                if variable.disabled {
                    continue;
                }
                match seen.iter_mut().find(|old| old.key == variable.key) {
                    Some(old) => *old = variable,
                    None => seen.push(variable),
                }
            }
            for variable in seen {
                let (name, value) = (variable.key.clone(), value_to_text(&variable.value));
                if variable.kind.as_deref() == Some("secret") {
                    secrets.insert(name, value.into());
                } else if inline && fits_a_line(&name, &value) && !taken.contains(name.as_str()) {
                    head += &format!("@{name} = {value}\n");
                } else {
                    shared.insert(name, value.into());
                }
            }
            if !head.is_empty() {
                head.push('\n');
            }
            heads.push(head);
        }

        let mut public = Map::new();
        let mut private = Map::new();
        for (name, values) in &environments {
            let mut open = shared.clone();
            let mut closed = secrets.clone();
            for variable in values.iter().filter(|variable| !variable.disabled) {
                let value = Value::from(value_to_text(&variable.value));
                let (into, other) = match variable.kind.as_deref() {
                    Some("secret") => (&mut closed, &mut open),
                    _ => (&mut open, &mut closed),
                };
                other.shift_remove(&variable.key);
                into.insert(variable.key.clone(), value);
            }
            public.insert(name.clone(), open.into());
            private.insert(name.clone(), closed.into());
        }
        if environments.is_empty() {
            if !shared.is_empty() {
                public.insert(DEFAULT.into(), shared.into());
            }
            if !secrets.is_empty() {
                private.insert(DEFAULT.into(), secrets.into());
            }
        }
        Self {
            heads,
            public,
            private,
        }
    }

    pub fn head(&self, collection: usize) -> &str {
        &self.heads[collection]
    }

    pub fn files(&self) -> Result<Vec<OutFile>, String> {
        let mut files = vec![];
        for (path, content) in [(PUBLIC, &self.public), (PRIVATE, &self.private)] {
            let holds = |value: &Value| value.as_object().is_some_and(|map| !map.is_empty());
            if !content.values().any(holds) {
                continue;
            }
            let mut text =
                serde_json::to_string_pretty(content).map_err(|error| error.to_string())?;
            text.push('\n');
            files.push(OutFile {
                path: path.into(),
                bytes: text.into_bytes(),
            });
        }
        Ok(files)
    }
}
