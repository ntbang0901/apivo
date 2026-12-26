use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap, HashSet},
};

use s1post_core::Scopes;
pub(crate) use s1post_core::value_in_request as text;
use s1post_model::{Lookup, RequestDef, variable_names};
use serde_json::Value;

use crate::vault::{Taken, VAULT_PREFIX};

/// Biến môi trường của hệ điều hành dùng dạng `{{env:TÊN}}`.
const ENV_PREFIX: &str = "env:";

/// Tra biến cho một request: các phạm vi của Postman, rồi tới `env:` và biến động.
pub(crate) struct Variables<'a> {
    pub scopes: &'a Scopes,
    pub environment: &'a HashMap<String, String>,
    /// `None` khi lần chạy này không có két.
    pub vault: Option<Asked<'a>>,
}

/// Phần đã hỏi két, và những mục còn phải hỏi.
pub(crate) struct Asked<'a> {
    pub taken: &'a Taken,
    pub wanted: RefCell<BTreeSet<String>>,
}

impl Lookup for Variables<'_> {
    fn get(&self, name: &str) -> Option<String> {
        // Mục trong két thắng biến trùng tên của collection, nên phải hỏi két trước.
        if let Some(vault) = &self.vault
            && let Some(name) = name.strip_prefix(VAULT_PREFIX)
        {
            match vault.taken.get(name) {
                None => {
                    vault.wanted.borrow_mut().insert(name.to_owned());
                    return None;
                }
                Some(Some(secret)) => return Some(secret.value.clone()),
                Some(None) => {}
            }
        }
        if let Some(value) = self.scopes.get(name) {
            return Some(text(value));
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

/// Các tham số OAuth 2 có mặt trong request.
const OAUTH2_SENT: [&str; 4] = ["accessToken", "headerPrefix", "addTokenTo", "tokenType"];

/// Giữ lại những tên còn nằm trong phần thật sự được gửi.
pub(crate) fn missing_in_use(
    resolved: &RequestDef,
    sends_body: bool,
    mut missing: Vec<String>,
) -> Vec<String> {
    if missing.is_empty() {
        return missing;
    }
    let sent = only_sent(resolved, sends_body).to_value();
    let mut used = HashSet::new();
    collect_names(&sent, &mut used);
    missing.retain(|name| used.contains(name.as_str()));
    missing
}

fn only_sent(def: &RequestDef, sends_body: bool) -> RequestDef {
    let mut def = def.clone();
    def.description = None;
    def.extra.clear();
    if let Some(auth) = &mut def.auth
        && auth.kind == "oauth2"
    {
        // Client secret chỉ dùng lúc xin token, không đi theo request này.
        auth.params
            .retain(|name, _| OAUTH2_SENT.contains(&name.as_str()));
    }
    def.headers
        .retain(|header| !header.disabled && !header.key.trim().is_empty());
    def.url.query.retain(|param| !param.disabled);
    def.url.hash = None;
    def.body = def.body.filter(|body| sends_body && !body.disabled);
    if let Some(body) = &mut def.body {
        body.urlencoded.retain(|param| !param.disabled);
        body.formdata.retain(|part| !part.disabled);
    }
    def
}

fn collect_names<'a>(value: &'a Value, found: &mut HashSet<&'a str>) {
    match value {
        Value::String(text) => found.extend(variable_names(text)),
        Value::Array(items) => items.iter().for_each(|item| collect_names(item, found)),
        Value::Object(map) => map.iter().for_each(|(key, value)| {
            found.extend(variable_names(key));
            collect_names(value, found);
        }),
        _ => {}
    }
}
