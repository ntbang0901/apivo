//! Những biến mà một script đã đổi. Biến không nằm ở đây thì giữ nguyên bản gốc.

use std::collections::{HashMap, HashSet};

use s1post_core::{Scope, Scopes, Variable};
use serde::{Deserialize, Serialize};

/// Kiểu của biến cục bộ mang giá trị undefined, thứ mà JSON không chứa được.
const UNDEFINED: &str = "undefined";

/// Tên biến và các biến đang bật còn lại dưới tên đó. Danh sách rỗng nghĩa là biến đã bị xóa.
type Changes = Vec<(String, Vec<Variable>)>;

/// `pm.iterationData` không có ở đây: Postman chỉ cho script thấy phần nó tự sửa, còn dòng dữ liệu thì giữ nguyên.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct ChangedScopes {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    local: Changes,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    environment: Changes,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    collection: Changes,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    globals: Changes,
}

impl ChangedScopes {
    /// Phần khác nhau, trừ biến cục bộ vì chúng không ra khỏi request.
    pub(crate) fn between(before: &Scopes, after: &Scopes) -> Self {
        Self {
            local: vec![],
            environment: difference(&before.environment, &after.environment),
            collection: difference(&before.collection, &after.collection),
            globals: difference(&before.globals, &after.globals),
        }
    }

    pub(crate) fn apply(self, scopes: &mut Scopes) {
        apply(&mut scopes.local, self.local);
        apply(&mut scopes.environment, self.environment);
        apply(&mut scopes.collection, self.collection);
        apply(&mut scopes.globals, self.globals);
    }
}

fn difference(before: &Scope, after: &Scope) -> Changes {
    if before == after {
        return vec![];
    }
    let old = active(before);
    let new = active(after);
    let names = before.values.iter().chain(&after.values);
    let mut seen = HashSet::new();
    names
        .map(|variable| &*variable.key)
        .filter(|key| seen.insert(*key) && old.get(key) != new.get(key))
        .map(|key| {
            let left = new.get(key).into_iter().flatten().copied().cloned();
            (key.to_owned(), left.collect())
        })
        .collect()
}

fn active(scope: &Scope) -> HashMap<&str, Vec<&Variable>> {
    let mut out = HashMap::<&str, Vec<&Variable>>::new();
    for variable in scope.values.iter().filter(|variable| !variable.disabled) {
        out.entry(&variable.key).or_default().push(variable);
    }
    out
}

/// Biến còn lại thì giữ chỗ và các khóa lạ của nó trong file. Biến bị tắt thì script không đụng tới được.
fn apply(scope: &mut Scope, changes: Changes) {
    if changes.is_empty() {
        return;
    }
    // File xuất từ Postman ghi kiểu "any" cho mọi biến; biến mới cũng ghi thế cho đều. Script không đổi được kiểu đã
    // lưu, trừ biến cục bộ là undefined.
    let has_any = |variable: &Variable| variable.kind.as_deref() == Some("any");
    let usual = scope.values.iter().any(has_any).then(|| "any".to_owned());
    let order: Vec<String> = changes.iter().map(|(key, _)| key.clone()).collect();
    let mut left: HashMap<String, std::vec::IntoIter<Variable>> = changes
        .into_iter()
        .map(|(key, variables)| (key, variables.into_iter()))
        .collect();
    scope.values.retain_mut(|variable| {
        let Some(changed) = left.get_mut(&variable.key).filter(|_| !variable.disabled) else {
            return true;
        };
        let Some(new) = changed.next() else {
            return false;
        };
        variable.value = new.value;
        if new.kind.is_some() || variable.kind.as_deref() == Some(UNDEFINED) {
            variable.kind = new.kind;
        }
        true
    });
    for key in order {
        for mut variable in left.remove(&key).into_iter().flatten() {
            variable.kind = variable.kind.or_else(|| usual.clone());
            scope.values.push(variable);
        }
    }
}
