use std::collections::{BTreeSet, HashMap, HashSet};

use s1post_core::Variable;
use s1post_dynamic::expression::{Question, ResponseRef};
use s1post_model::{RequestDef, variable_names};
use serde_json::Value;

use super::{Variables, escape::unescape_all};
use crate::{comments::strip_json_comments, tokens::keep_used};

/// What is only learnt while substituting. The leading text is the whole segment between the braces.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// Every unanswered question, including those with a default.
    pub questions: Vec<(String, Question)>,
    pub wanted: Vec<(String, ResponseRef)>,
    /// Items still to be asked of the vault.
    pub items: Vec<(String, String)>,
    pub failed: HashMap<String, String>,
    /// Variables missing inside an expression.
    pub lacking: HashMap<String, Vec<String>>,
    /// Values computed by expressions, so they can be masked.
    pub derived: Vec<Variable>,
    /// Like `derived`, when a vault item is inside.
    pub unsealed: Vec<String>,
    /// Vault items that gave a value.
    pub given: BTreeSet<String>,
    pub escaped: bool,
}

/// A substituted request and what is missing in the parts really used.
pub(crate) struct Filled {
    pub def: RequestDef,
    pub missing: Vec<String>,
    /// Names of questions without an answer.
    pub unanswered: Vec<String>,
    /// Why each expression could not be evaluated.
    pub failed: Vec<String>,
    /// Responses to fetch before substituting again.
    pub wanted: Vec<ResponseRef>,
    /// Items to ask of the vault before substituting again.
    pub items: Vec<String>,
    pub questions: Vec<Question>,
    pub derived: Vec<Variable>,
    /// Values computed from vault items.
    pub unsealed: Vec<String>,
}

impl Variables<'_> {
    pub fn fill(self, def: &RequestDef, sends_body: impl Fn(&str) -> bool) -> Filled {
        let mut missing = vec![];
        let mut resolved = def.resolve(&self, &mut missing);
        let sends_body = sends_body(&resolved.method);
        if sends_body {
            strip_json_comments(&mut resolved);
        }
        let mut found = self.found.into_inner();
        // Before removing the guards, because `{{…}}` in outside text is not a variable.
        let missing = missing_in_use(&resolved, sends_body, missing);
        let mut filled = Filled {
            def: found.clean(resolved),
            missing: vec![],
            unanswered: vec![],
            failed: vec![],
            wanted: vec![],
            items: vec![],
            questions: vec![],
            derived: std::mem::take(&mut found.derived),
            unsealed: std::mem::take(&mut found.unsealed),
        };
        found.sort(missing, &mut filled);
        filled
    }
}

impl Found {
    /// Why this one is not replaced is already known, so no need to also report a missing variable.
    pub fn explains(&self, token: &str) -> bool {
        self.failed.contains_key(token)
            || self.lacking.contains_key(token)
            || self.wanted.iter().any(|(place, _)| place == token)
            || self.items.iter().any(|(place, _)| place == token)
            || self.questions.iter().any(|(place, _)| place == token)
    }

    /// Removes the guards inserted to keep outside text literal.
    fn clean(&self, def: RequestDef) -> RequestDef {
        if !self.escaped {
            return def;
        }
        let mut value = def.to_value();
        unescape_all(&mut value);
        RequestDef::from_value(&value).unwrap_or(def)
    }

    /// Every leftover name is missing, unanswered, not computable, or waiting on the vault or a response.
    fn sort(self, missing: Vec<String>, filled: &mut Filled) {
        let mut names = HashSet::new();
        for token in missing {
            let mut explained = false;
            for (_, item) in self.items.iter().filter(|(place, _)| *place == token) {
                explained = true;
                if !filled.items.contains(item) {
                    filled.items.push(item.clone());
                }
            }
            for (_, wanted) in self.wanted.iter().filter(|(place, _)| *place == token) {
                explained = true;
                if !filled.wanted.contains(wanted) {
                    filled.wanted.push(wanted.clone());
                }
            }
            if let Some(reason) = self.failed.get(&token) {
                explained = true;
                filled.failed.push(format!("{{{{{token}}}}}: {reason}"));
            }
            for (_, question) in self.questions.iter().filter(|(place, _)| *place == token) {
                explained = true;
                if names.insert(format!("?{}", question.name)) {
                    filled.unanswered.push(question.name.clone());
                }
            }
            let lacking = self.lacking.get(&token).cloned().unwrap_or_default();
            let lacking = if lacking.is_empty() && !explained {
                vec![token]
            } else {
                lacking
            };
            for name in lacking {
                if names.insert(name.clone()) {
                    filled.missing.push(name);
                }
            }
        }
        for (_, question) in self.questions {
            if !filled.questions.iter().any(|old| old.name == question.name) {
                filled.questions.push(question);
            }
        }
    }
}

/// Keeps the names still present in the parts really used.
fn missing_in_use(
    resolved: &RequestDef,
    sends_body: bool,
    mut missing: Vec<String>,
) -> Vec<String> {
    if missing.is_empty() {
        return missing;
    }
    let used = only_used(resolved, sends_body).to_value();
    let mut names = HashSet::new();
    collect_names(&used, &mut names);
    missing.retain(|name| names.contains(name.as_str()));
    missing
}

fn only_used(def: &RequestDef, sends_body: bool) -> RequestDef {
    let mut def = def.clone();
    def.description = None;
    def.extra.clear();
    if let Some(auth) = &mut def.auth {
        keep_used(auth);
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
