//! Biến đi vào dòng `@tên = giá trị` đầu mỗi file hay vào `http-client.env.json`. Bí mật chỉ nằm trong
//! `http-client.private.env.json`, file mà người ta không đưa lên Git.

use std::collections::{HashMap, HashSet};

use s1post_core::{Variable, value_to_text};
use s1post_model::Collection;
use s1post_store::{GLOBALS, VariableDoc, scope_from_environment};
use serde_json::{Map, Value};

use super::{PRIVATE, PUBLIC};
use crate::write::{Export, OutFile, environments::flattened};

/// Môi trường dựng ra khi có biến cần ghi mà người dùng không chọn môi trường nào.
const DEFAULT: &str = "default";

/// Dòng `@tên = giá trị` không chứa được tên có khoảng trắng hay dấu `=`, và giá trị nhiều dòng.
fn fits_a_line(name: &str, value: &str) -> bool {
    !name.contains(|c: char| c.is_whitespace() || c == '=') && !value.contains(['\r', '\n'])
}

/// Những biến một collection nhìn thấy: của nó thắng biến toàn cục cùng tên. Kèm ID nơi chứa biến.
fn visible<'a>(
    globals: &'a [Variable],
    id: &'a str,
    own: &'a [Variable],
) -> Vec<(&'a str, &'a Variable)> {
    let mut seen: Vec<(&str, &Variable)> = vec![];
    let all = globals.iter().map(|one| (GLOBALS, one));
    for (from, variable) in all.chain(own.iter().map(|one| (id, one))) {
        if variable.disabled {
            continue;
        }
        match seen.iter_mut().find(|(_, old)| old.key == variable.key) {
            Some(old) => *old = (from, variable),
            None => seen.push((from, variable)),
        }
    }
    seen
}

/// Biến của một môi trường chồng lên các biến chung, chia thành phần công khai và phần bí mật.
fn laid_over(
    shared: &Map<String, Value>,
    secrets: &Map<String, Value>,
    values: &[Variable],
) -> (Map<String, Value>, Map<String, Value>) {
    let (mut open, mut closed) = (shared.clone(), secrets.clone());
    for variable in values.iter().filter(|variable| !variable.disabled) {
        let value = Value::from(value_to_text(&variable.value));
        let (into, other) = match variable.kind.as_deref() {
            Some("secret") => (&mut closed, &mut open),
            _ => (&mut open, &mut closed),
        };
        other.shift_remove(&variable.key);
        into.insert(variable.key.clone(), value);
    }
    (open, closed)
}

pub(super) struct Variables {
    /// Dòng `@` đầu file của từng collection.
    heads: Vec<String>,
    public: Map<String, Value>,
    private: Map<String, Value>,
    /// Id của những nơi có giá trị nằm trong file env.
    filed: Vec<String>,
    /// Hai collection cần hai giá trị khác nhau dưới cùng một tên trong file env.
    clashes: bool,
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

        let mut filed: Vec<String> = vec![];
        let mut shared = Map::new();
        let mut secrets = Map::new();
        let mut heads = vec![];
        // Môi trường nào cũng có biến này thì giá trị của collection không còn vai trò gì.
        let is_overridden = |name: &str| {
            let has = |(_, values): &(String, Vec<Variable>)| {
                let mut enabled = values.iter().filter(|variable| !variable.disabled);
                enabled.any(|variable| variable.key == name)
            };
            !environments.is_empty() && environments.iter().all(has)
        };
        let mut owners: HashMap<String, (&str, String)> = HashMap::new();
        let mut clashes = false;
        let none = Collection::default();
        let scopes = collections
            .iter()
            .chain(collections.is_empty().then_some(&none));
        for (index, collection) in scopes.enumerate() {
            let id = export.collections.get(index).map(|tree| tree.id.as_str());
            let mut head = String::new();
            let own = &collection.variables;
            for (from, variable) in visible(&globals, id.unwrap_or_default(), own) {
                let (name, value) = (variable.key.clone(), value_to_text(&variable.value));
                let is_secret = variable.kind.as_deref() == Some("secret");
                if !is_secret
                    && inline
                    && fits_a_line(&name, &value)
                    && !taken.contains(name.as_str())
                {
                    head += &format!("@{name} = {value}\n");
                    continue;
                }
                filed.push(from.to_owned());
                let old = owners.insert(name.clone(), (from, value.clone()));
                // Hai bí mật để trống vẫn là hai giá trị, người nhận sẽ điền khác nhau.
                clashes |= old.is_some_and(|(owner, old)| {
                    owner != from && (is_secret || old != value) && !is_overridden(&name)
                });
                match is_secret {
                    true => secrets.insert(name, value.into()),
                    false => shared.insert(name, value.into()),
                };
            }
            if !head.is_empty() {
                head.push('\n');
            }
            heads.push(head);
        }

        for ((environment, _, _), (_, values)) in flattened(export).iter().zip(&environments) {
            if values.iter().any(|variable| !variable.disabled) {
                filed.push(environment.id.clone());
            }
        }
        let mut told = HashSet::new();
        filed.retain(|id| told.insert(id.clone()));

        let mut public = Map::new();
        let mut private = Map::new();
        for (name, values) in &environments {
            let (open, closed) = laid_over(&shared, &secrets, values);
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
            filed,
            clashes,
        }
    }

    pub fn filed(&self) -> &[String] {
        &self.filed
    }

    pub fn head(&self, collection: usize) -> &str {
        &self.heads[collection]
    }

    pub fn clashes(&self) -> bool {
        self.clashes
    }

    /// `folder` là thư mục chứa chúng, trống hoặc có `/` ở cuối.
    pub fn files(&self, folder: &str) -> Result<Vec<OutFile>, String> {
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
                path: format!("{folder}{path}"),
                bytes: text.into_bytes(),
            });
        }
        Ok(files)
    }
}
