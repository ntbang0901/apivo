use std::collections::HashMap;

use s1post_core::{Scopes, value_to_text};
use s1post_model::{Lookup, Param, RequestDef};

/// Biến môi trường của hệ điều hành dùng dạng `{{env:TÊN}}`.
const ENV_PREFIX: &str = "env:";

/// Tra biến cho một request: các phạm vi của Postman, rồi tới `env:` và biến động.
pub(crate) struct Variables<'a> {
    pub scopes: &'a Scopes,
    pub environment: &'a HashMap<String, String>,
}

impl Lookup for Variables<'_> {
    fn get(&self, name: &str) -> Option<String> {
        if let Some(value) = self.scopes.get(name) {
            return Some(value_to_text(value));
        }
        if let Some(name) = name.strip_prefix(ENV_PREFIX) {
            return self.environment.get(name).cloned();
        }
        if name.starts_with('$') {
            return s1post_dynamic::generate(name);
        }
        None
    }
}

/// Giữ lại những tên còn nằm trong phần thật sự được gửi, bỏ những tên chỉ có ở dòng đã tắt.
pub(crate) fn missing_in_use(resolved: &RequestDef, missing: Vec<String>) -> Vec<String> {
    if missing.is_empty() {
        return missing;
    }
    let text = without_disabled(resolved).to_value().to_string();
    missing
        .into_iter()
        .filter(|name| text.contains(&format!("{{{{{name}}}}}")))
        .collect()
}

fn without_disabled(def: &RequestDef) -> RequestDef {
    let enabled = |params: &mut Vec<Param>| params.retain(|param| !param.disabled);
    let mut def = def.clone();
    def.description = None;
    def.extra.clear();
    enabled(&mut def.headers);
    enabled(&mut def.url.query);
    if let Some(body) = &mut def.body {
        enabled(&mut body.urlencoded);
        body.formdata.retain(|part| !part.disabled);
    }
    if def.body.as_ref().is_some_and(|body| body.disabled) {
        def.body = None;
    }
    def
}
