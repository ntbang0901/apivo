//! Collection nhập vào trong một collection khác phải dùng chung bảng biến với nó. Biến trùng tên mà
//! khác giá trị thì biến vừa nhập mang tên khác, không thì request của nó đi tới server của bản cũ.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};

use s1post_exchange::{
    Bundle, rename_collection_variables,
    uses::{Scopes, in_template, renamed},
};
use s1post_store::{Doc, Tree, VariableDoc};
use serde_json::Value;

use super::{Desk, DoneNote, Job, Take, Writer};
use crate::import::environment_variables;

/// Tên biến và giá trị của nó ở collection ngoài cùng. `None` là không biết chắc giá trị.
type Known = HashMap<String, Option<String>>;

impl<D: Desk> Writer<'_, D> {
    /// Bản đọc của từng file, đã đổi tên những biến không được dùng chung với nơi nhập vào. Phải làm
    /// trước khi ghi environment, vì environment đi cùng file cũng đổi theo.
    pub(super) fn keep_values_apart<'p>(
        &mut self,
        jobs: &[Job<'p>],
    ) -> Result<Vec<Cow<'p, Bundle>>, D::Error> {
        let mut roots: HashMap<String, Known> = HashMap::new();
        let environments = environment_variables(self.desk.files());
        let incoming_environment_names: HashSet<String> = jobs
            .iter()
            .flat_map(|(_, bundle, _)| &bundle.environments)
            .flat_map(|one| one.variables.iter().map(|one| one.name.clone()))
            .collect();
        let mut bundles = vec![];
        let mut all: Vec<(String, String)> = vec![];
        for (row, bundle, choice) in jobs {
            let mut bundle = Cow::Borrowed(*bundle);
            let root = choice.place.as_deref().and_then(|place| {
                let lineage = self.desk.files().lineage(place);
                lineage.last().map(|entry| entry.id.clone())
            });
            let Some(root) = root else {
                // Không có chỗ này thì bước ghi sẽ báo lỗi.
                bundles.push(bundle);
                continue;
            };
            if !roots.contains_key(&root) {
                let known = self.known_values(&root)?;
                roots.insert(root.clone(), known);
            }
            let known = roots.get_mut(&root).expect("vừa thêm ở trên");
            for (at, take) in choice.collections.iter().enumerate() {
                if *take == Take::Skip || at >= bundle.collections.len() {
                    continue;
                }
                let mut taken: HashSet<String> = environments.iter().cloned().collect();
                taken.extend(incoming_environment_names.iter().cloned());
                let renames = new_names(&bundle.collections[at], known, &taken);
                if !renames.is_empty() {
                    rename_in_collection(&mut bundle.to_mut().collections[at], &renames);
                    all.extend(renames.iter().cloned());
                    for (old, new) in &renames {
                        let mut text = format!(
                            "this name already holds another value here, so the imported \
                             variable is now {new}"
                        );
                        if environments.contains(old) {
                            text += &format!(". Your environments that set {old} don't reach it");
                        }
                        self.done.notes.push(DoneNote {
                            file: row.name.clone(),
                            place: old.clone(),
                            text,
                            item: Some(root.clone()),
                        });
                    }
                }
                if let Doc::Collection(doc) = bundle.collections[at].doc.as_ref() {
                    for one in &doc.variables {
                        known
                            .entry(one.name.clone())
                            .or_insert_with(|| incoming(one));
                    }
                }
            }
            bundles.push(bundle);
        }
        follow_in_environments(&mut bundles, &all);
        Ok(bundles)
    }

    /// Giá trị mà một request trong collection `root` đang nhận được từ từng biến của nó.
    fn known_values(&self, root: &str) -> Result<Known, D::Error> {
        let mut known = Known::new();
        for one in self.desk.variables(root)? {
            let value = if !one.enabled {
                None
            } else {
                match self.desk.own_value(root, &one.name, one.secret)? {
                    Some(own) => own.map(|value| s1post_core::value_to_text(&value)),
                    None if one.secret => one.vault_item().and_then(|_| incoming(&one)),
                    None => incoming(&one),
                }
            };
            // Hai biến cùng tên thì biến đang bật mới là giá trị được dùng.
            if one.enabled || !known.contains_key(&one.name) {
                known.insert(one.name, value);
            }
        }
        Ok(known)
    }
}

/// Giá trị ghi trong khai báo. Biến bí mật để trống là app cũ không xuất nó ra, nên không biết.
fn incoming(variable: &VariableDoc) -> Option<String> {
    let value = variable.value.as_ref().filter(|value| !value.is_null());
    let text = value.map(s1post_core::value_to_text).unwrap_or_default();
    (!variable.secret || !text.is_empty()).then_some(text)
}

fn rename_in_collection(tree: &mut Tree, renames: &[(String, String)]) {
    // Script đặt biến môi trường cùng tên rồi đọc lại bằng `{{tên}}`, nên đổi cả chỗ đó.
    let scopes = Scopes {
        collection: true,
        environment: true,
        ..Scopes::default()
    };
    rename_collection_variables(tree, &mut [], renames, scopes);
}

/// Environment nhập cùng lượt được làm ra để đè lên biến của collection, nên phải đè được cả tên mới.
/// Tên cũ giữ nguyên vì những thứ khác vẫn có thể dùng environment đó.
fn follow_in_environments(bundles: &mut [Cow<Bundle>], renames: &[(String, String)]) {
    if renames.is_empty() {
        return;
    }
    for bundle in bundles {
        if bundle.environments.is_empty() {
            continue;
        }
        for environment in &mut bundle.to_mut().environments {
            for (old, new) in renames {
                let aliases: Vec<VariableDoc> = environment
                    .variables
                    .iter()
                    .filter(|one| one.name == *old)
                    .map(|one| VariableDoc {
                        name: new.clone(),
                        ..one.clone()
                    })
                    .collect();
                environment.variables.extend(aliases);
                for one in &mut environment.variables {
                    if let Some(Value::String(text)) = &mut one.value {
                        *text = renamed(text, &in_template(text, old), new);
                    }
                }
            }
        }
    }
}

/// Những biến của `tree` phải mang tên khác: (tên cũ, tên mới).
fn new_names(tree: &Tree, known: &Known, taken: &HashSet<String>) -> Vec<(String, String)> {
    let Doc::Collection(doc) = tree.doc.as_ref() else {
        return vec![];
    };
    // Mỗi tên một lần, và lấy giá trị của biến đang bật.
    let mut own: Vec<&VariableDoc> = vec![];
    for one in &doc.variables {
        match own.iter_mut().find(|other| other.name == one.name) {
            Some(other) if one.enabled => *other = one,
            Some(_) => {}
            None => own.push(one),
        }
    }
    let used: HashSet<&str> = own.iter().map(|one| one.name.as_str()).collect();
    let mut renames: Vec<(String, String)> = vec![];
    loop {
        let before = renames.len();
        for one in &own {
            if renames.iter().any(|(old, _)| *old == one.name) {
                continue;
            }
            let Some(existing) = known.get(&one.name) else {
                continue;
            };
            // Giá trị gọi tới biến vừa đổi tên thì nghĩa của nó cũng đã khác.
            let value = incoming(one).map(|value| {
                renames.iter().fold(value, |value, (old, new)| {
                    renamed(&value, &in_template(&value, old), new)
                })
            });
            if value.is_some() && *existing == value {
                continue;
            }
            let free = (2..)
                .map(|number| format!("{} {number}", one.name))
                .find(|name| {
                    let shared = value.is_some() && known.get(name) == Some(&value);
                    let is_new = !known.contains_key(name)
                        && !taken.contains(name)
                        && !used.contains(name.as_str())
                        && !renames.iter().any(|(_, other)| other == name);
                    shared || is_new
                });
            renames.extend(free.map(|name| (one.name.clone(), name)));
        }
        if renames.len() == before {
            return renames;
        }
    }
}
