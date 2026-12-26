//! Giá trị của `{{tên}}` trong câu SQL và tham số của dataset. App và dòng lệnh dùng chung.

use s1post_core::{Scopes, value_in_request};
use s1post_model::substitute;

use crate::{Cell, sql::Bound};

/// Câu này có mang giá trị của một biến bí mật không. Kết quả của nó thì không được ghi ra đĩa.
pub fn carries_secret(scopes: &Scopes, bound: &Bound) -> bool {
    let params: Vec<String> = bound.params.iter().map(Cell::to_text).collect();
    let all = [
        &scopes.local,
        &scopes.data,
        &scopes.environment,
        &scopes.collection,
        &scopes.globals,
    ];
    (all.into_iter())
        .flat_map(|scope| &scope.values)
        .filter(|variable| variable.kind.as_deref() == Some("secret") && !variable.disabled)
        .map(|variable| value_in_request(&variable.value))
        .filter(|secret| !secret.is_empty())
        .any(|secret| {
            // Giá trị ghép vào giữa hai dấu nháy thì dấu nháy của nó được viết đôi.
            let forms = [
                secret.replace('\'', "''"),
                secret.replace('"', "\"\""),
                secret,
            ];
            forms.iter().any(|form| bound.sql.contains(form))
                || params.iter().any(|param| param.contains(&forms[2]))
        })
}

/// Biến trong `scopes`, `{{env:TÊN}}` lấy qua `env`, rồi tới biến động. Giá trị được thay biến.
pub fn variable(
    scopes: &Scopes,
    env: &dyn Fn(&str) -> Option<String>,
    name: &str,
) -> Option<String> {
    let known = |name: &str| lookup(scopes, env, name);
    Some(substitute(&known(name)?, &known, &mut vec![]))
}

/// Như [`variable`] nhưng chưa thay biến nằm trong giá trị.
pub fn lookup(scopes: &Scopes, env: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    if let Some(found) = scopes.find(name) {
        return Some(value_in_request(&found.value));
    }
    if let Some(name) = name.strip_prefix("env:") {
        return env(name);
    }
    if name.starts_with('$') {
        return s1post_dynamic::generate(name);
    }
    None
}
