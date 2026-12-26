//! Giá trị của `{{tên}}` trong câu SQL và tham số của dataset. App và dòng lệnh dùng chung.

use s1post_core::{Scopes, value_in_request};
use s1post_model::substitute;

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
