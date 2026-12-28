//! Hoppscotch: exported REST collections, GraphQL collections and environments.

mod legacy;
mod request;

use std::collections::{BTreeSet, HashSet};

use s1post_store::{
    CollectionDoc, EnvironmentDoc, FolderDoc, RequestDoc, Scripts, Tree, VariableDoc,
};
use serde_json::Value;

use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable,
    foreign::{self, Sample, field_of, list_of},
    script::{Dialect, translate_scripts},
    text::{decode, top_keys},
};

pub struct Hoppscotch;

/// The first element of an array, or the whole content when it is not an array.
fn first_item(text: &str) -> &str {
    let text = text.trim_start();
    let Some(inside) = text.strip_prefix('[').map(str::trim_start) else {
        return text;
    };
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    for (at, byte) in inside.bytes().enumerate() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = in_string,
            b'"' => in_string = !in_string,
            b'{' if !in_string => depth += 1,
            b'}' if !in_string => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return &inside[..=at];
                }
            }
            _ => {}
        }
    }
    inside
}

fn is_collection(keys: &[&str]) -> bool {
    let has = |key: &str| keys.contains(&key);
    has("v") && has("folders") && has("requests")
}

fn is_environment(keys: &[&str], text: &str) -> bool {
    let has = |key: &str| keys.contains(&key);
    // First-generation environments have no `v`; `client` belongs to Thunder Client.
    has("name")
        && has("variables")
        && ![
            "folders", "requests", "item", "client", "_type", "values", "info",
        ]
        .iter()
        .any(|key| has(key))
        && text.contains("\"key\"")
}

impl Format for Hoppscotch {
    fn id(&self) -> &'static str {
        "hoppscotch"
    }

    fn name(&self) -> &'static str {
        "Hoppscotch"
    }

    fn recognizes(&self, source: &Source) -> bool {
        let text = decode(source.bytes);
        let first = first_item(&text);
        if !first.starts_with('{') {
            return false;
        }
        let keys = top_keys(first);
        is_collection(&keys) || is_environment(&keys, &text)
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let file = foreign::json(source.bytes)?;
        let items = match &file {
            Value::Array(list) => list.as_slice(),
            one => std::slice::from_ref(one),
        };
        let mut bundle = Bundle::default();
        for item in items {
            if item.get("requests").is_some() || item.get("folders").is_some() {
                collection(item, beside, &mut bundle);
            } else if item.get("variables").is_some() {
                environment(item, &mut bundle);
            } else {
                bundle.note(
                    "",
                    "an item that is neither a collection nor an environment was skipped",
                );
            }
        }
        foreign::unique_notes(&mut bundle);
        Ok(bundle)
    }
}

fn environment(value: &Value, bundle: &mut Bundle) {
    let name = field_of(value, "name");
    let variables = variables(value);
    let empty: Vec<&str> = variables
        .iter()
        .filter(|one| one.secret && one.value.as_ref().is_none_or(|value| value == ""))
        .map(|one| one.name.as_str())
        .collect();
    if !empty.is_empty() {
        bundle.note(
            &name,
            format!(
                "secret variable {} has no value because Hoppscotch does not export it. Enter it again",
                empty.join(", ")
            ),
        );
    }
    let mut doc = EnvironmentDoc {
        name,
        variables,
        ..EnvironmentDoc::default()
    };
    for variable in &mut doc.variables {
        if let Some(Value::String(text)) = &mut variable.value {
            *text = request::variables_in(text);
        }
    }
    bundle.environments.push(doc);
}

/// New versions write `initialValue` and `currentValue`, old ones `value`.
fn variables(value: &Value) -> Vec<VariableDoc> {
    list_of(value, "variables")
        .iter()
        .filter_map(|row| {
            let name = field_of(row, "key");
            let text = ["currentValue", "value", "initialValue"]
                .iter()
                .map(|key| field_of(row, key))
                .find(|text| !text.is_empty())
                .unwrap_or_default();
            let mut doc = foreign::variable(&name, text);
            doc.secret |= row["secret"] == Value::Bool(true);
            (!name.is_empty()).then_some(doc)
        })
        .collect()
}

struct Collection<'a> {
    bundle: &'a mut Bundle,
    variables: Vec<VariableDoc>,
    /// Names of the variables that folder scripts set over collection variables.
    overridden: BTreeSet<String>,
}

fn collection(value: &Value, beside: &dyn Beside, bundle: &mut Bundle) {
    let name = field_of(value, "name");
    let mut build = Collection {
        bundle,
        variables: variables(value),
        overridden: BTreeSet::new(),
    };
    let scripts = build.scripts(value, &name);
    let auth = request::auth(&value["auth"], &name, build.bundle);
    let children = build.children(value, "");
    let doc = CollectionDoc {
        name,
        description: field_of(value, "description"),
        headers: request::fields(value, "headers"),
        auth,
        scripts,
        variables: build.variables,
        ..CollectionDoc::default()
    };
    let mut tree = foreign::collection(doc, children);
    foreign::clear_between_requests(&mut tree, &build.overridden);
    foreign::each_doc(&mut tree, &mut |_, doc| {
        foreign::each_text(doc, &mut |text| {
            if text.contains("<<") {
                *text = request::variables_in(text);
            }
        });
    });
    foreign::hide_secrets(&mut tree, beside, bundle);
    bundle.collections.push(tree);
}

impl Collection<'_> {
    /// Hoppscotch exports no separate WebSocket, so a request to `ws://` is how people keep one here.
    fn socket(&mut self, doc: RequestDoc, at: &str) -> Tree {
        if !doc.scripts.before_request.is_empty() || !doc.scripts.after_response.is_empty() {
            let lost = "WebSocket has no scripts, so the scripts were left out";
            self.bundle.note(at, lost);
        }
        let sample = Sample {
            name: String::new(),
            mime: String::new(),
            text: doc.body.text.clone(),
        };
        foreign::socket(doc, vec![sample])
    }

    fn scripts(&mut self, value: &Value, at: &str) -> Scripts {
        let mut scripts = request::scripts(value);
        translate_scripts(&mut scripts, Dialect::Hoppscotch, at, self.bundle);
        scripts
    }

    fn children(&mut self, group: &Value, place: &str) -> Vec<Tree> {
        let mut found = vec![];
        for folder in list_of(group, "folders") {
            let name = field_of(folder, "name");
            let at = foreign::place(place, &name);
            let mut own = variables(folder);
            for variable in &mut own {
                if let Some(Value::String(text)) = &mut variable.value {
                    *text = request::variables_in(text);
                }
            }
            let mut scripts = self.scripts(folder, &at);
            foreign::folder_variables(
                own,
                &mut self.variables,
                // In Hoppscotch folder variables always beat environment variables, and environments are in
                // other files, so which names collide is not known up front.
                &HashSet::new(),
                &mut self.overridden,
                &mut scripts.before_request,
                &at,
                self.bundle,
            );
            let doc = FolderDoc {
                description: field_of(folder, "description"),
                headers: request::fields(folder, "headers"),
                auth: request::auth(&folder["auth"], &at, self.bundle),
                scripts,
                name,
                ..FolderDoc::default()
            };
            found.push(foreign::folder(doc, self.children(folder, &at)));
        }
        for raw in list_of(group, "requests") {
            let at = foreign::place(place, &field_of(raw, "name"));
            match request::read(raw, &at, self.bundle) {
                Some(doc) if doc.url.starts_with("ws://") || doc.url.starts_with("wss://") => {
                    found.push(self.socket(doc, &at));
                }
                Some(doc) => found.push(foreign::request(doc)),
                None => self
                    .bundle
                    .note(&at, "a request without an address was skipped"),
            }
        }
        found
    }
}

#[cfg(test)]
mod tests;
