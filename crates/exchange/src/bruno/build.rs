//! Build collections and environments from an OpenCollection document.

use std::collections::{BTreeSet, HashSet};

use s1post_store::{CollectionDoc, EnvironmentDoc, FolderDoc, Scripts, Tree, VariableDoc};
use serde_json::Value;

use super::{auth, request, run};
use crate::{
    Beside, Bundle,
    foreign::{self, field_of, list_of},
    script::{Dialect, translate_scripts},
    text::decode,
};

pub(super) struct Build<'a> {
    pub bundle: &'a mut Bundle,
    pub variables: Vec<VariableDoc>,
    /// Names of the environment variables, which shadow collection variables of the same name.
    pub elsewhere: HashSet<String>,
    /// Names of the variables that folder or request scripts set over the shared ones.
    pub overridden: BTreeSet<String>,
    /// Names of the environment variables the scripts read.
    pub from_process: Vec<String>,
}

pub(super) fn collection(document: &Value, beside: &dyn Beside, bundle: &mut Bundle) {
    let name = field_of(&document["info"], "name");
    let defaults = &document["request"];
    let mut build = Build {
        bundle,
        variables: vec![],
        elsewhere: list_of(document, "environments")
            .iter()
            .flat_map(|environment| list_of(environment, "variables"))
            .map(|row| field_of(row, "name"))
            .collect(),
        overridden: BTreeSet::new(),
        from_process: vec![],
    };
    for row in list_of(defaults, "variables") {
        let variable = variable(row);
        foreign::add_variable(&mut build.variables, variable);
    }
    let children = build.items(list_of(document, "items"), "");
    let scripts = build.scripts(defaults, &name);
    let headers = request::rows(defaults, "headers");
    let auth = auth::read(&defaults["auth"], &name, build.bundle);
    let doc = CollectionDoc {
        name: name.clone(),
        description: request::text(&document["docs"]),
        headers,
        auth,
        scripts,
        ..CollectionDoc::default()
    };
    let mut tree = foreign::collection(doc, children);
    foreign::clear_between_requests(&mut tree, &build.overridden);
    build.process_env(&mut tree, beside);
    if let s1post_store::Doc::Collection(doc) = std::sync::Arc::make_mut(&mut tree.doc) {
        doc.variables = build.variables;
    }
    environments(list_of(document, "environments"), bundle);
    run::link(&mut tree, bundle);
    foreign::hide_secrets(&mut tree, beside, bundle);
    request::check_dynamic(&mut tree, bundle);
    bundle.collections.push(tree);
}

pub(super) fn environments(list: &[Value], bundle: &mut Bundle) {
    for environment in list {
        let name = field_of(environment, "name");
        let variables: Vec<VariableDoc> = list_of(environment, "variables")
            .iter()
            .map(variable)
            .filter(|one| !one.name.is_empty())
            .collect();
        let empty: Vec<&str> = variables
            .iter()
            .filter(|one| one.secret && one.value.as_ref().is_none_or(|value| value == ""))
            .map(|one| one.name.as_str())
            .collect();
        if !empty.is_empty() {
            bundle.note(
                &name,
                format!(
                    "secret variable {} has no value because Bruno does not write it to the file. Enter it again \
                    in this environment",
                    empty.join(", ")
                ),
            );
        }
        bundle.environments.push(EnvironmentDoc {
            name,
            color: field_of(environment, "color"),
            variables,
            ..EnvironmentDoc::default()
        });
    }
}

fn variable(row: &Value) -> VariableDoc {
    let name = field_of(row, "name");
    let value = match &row["value"] {
        // With several named values, take the selected one.
        Value::Array(variants) => variants
            .iter()
            .find(|one| one["selected"] == Value::Bool(true))
            .or_else(|| variants.first())
            .map(|one| plain(&one["value"]))
            .unwrap_or_default(),
        value => plain(value),
    };
    let secret = row["secret"] == Value::Bool(true);
    let mut doc = foreign::variable(&name, value);
    doc.secret |= secret;
    doc.enabled = row["disabled"] != Value::Bool(true);
    doc.description = request::text(&row["description"]);
    doc
}

/// A typed value is written as `{type, data}`.
fn plain(value: &Value) -> Value {
    match value {
        Value::Object(map) => map.get("data").cloned().unwrap_or_default(),
        Value::Null => Value::String(String::new()),
        value => value.clone(),
    }
}

impl Build<'_> {
    /// Another request may use this name with the shared value.
    pub(super) fn is_shared(&self, name: &str) -> bool {
        self.elsewhere.contains(name) || self.variables.iter().any(|one| one.name == name)
    }

    fn items(&mut self, items: &[Value], place: &str) -> Vec<Tree> {
        let mut found = vec![];
        for item in items {
            let name = field_of(&item["info"], "name");
            let at = foreign::place(place, &name);
            if item.get("items").is_some() || field_of(&item["info"], "type") == "folder" {
                found.push(self.folder(item, &name, &at));
                continue;
            }
            if let Some(details) = item.get("websocket") {
                found.push(request::socket(item, details, &at, self));
                continue;
            }
            match request::read(item, &at, self) {
                Some(doc) => found.push(foreign::request(doc)),
                None => self.bundle.note(
                    &at,
                    "only HTTP and GraphQL requests are imported; this item was skipped",
                ),
            }
        }
        found
    }

    fn folder(&mut self, item: &Value, name: &str, at: &str) -> Tree {
        let defaults = &item["request"];
        let own = list_of(defaults, "variables")
            .iter()
            .map(variable)
            .collect();
        let mut scripts = self.scripts(defaults, at);
        foreign::folder_variables(
            own,
            &mut self.variables,
            &self.elsewhere,
            &mut self.overridden,
            &mut scripts.before_request,
            at,
            self.bundle,
        );
        let doc = FolderDoc {
            name: name.to_owned(),
            description: request::text(&item["docs"]),
            headers: request::rows(defaults, "headers"),
            auth: auth::read(&defaults["auth"], at, self.bundle),
            scripts,
            ..FolderDoc::default()
        };
        foreign::folder(doc, self.items(list_of(item, "items"), at))
    }

    pub(super) fn scripts(&mut self, defaults: &Value, at: &str) -> Scripts {
        let mut scripts = request::scripts(defaults);
        for code in [&scripts.before_request, &scripts.after_response] {
            process_names(code, &mut self.from_process);
        }
        translate_scripts(&mut scripts, Dialect::Bruno, at, self.bundle);
        request::add_actions(defaults, &mut scripts);
        scripts
    }

    /// Bruno takes `process.env.NAME` from the `.env` file next to the collection, so turn that value into a variable.
    fn process_env(&mut self, tree: &mut Tree, beside: &dyn Beside) {
        let mut used = vec![];
        foreign::each_doc(tree, &mut |_, doc| {
            foreign::each_text(doc, &mut |text| {
                if text.contains("process.env.") {
                    *text = foreign::rewrite(text, "{{", "}}", &mut |inside| {
                        let name = inside.trim().strip_prefix("process.env.")?;
                        used.push(name.to_owned());
                        Some(format!("{{{{{name}}}}}"))
                    });
                }
            });
        });
        used.append(&mut self.from_process);
        if used.is_empty() {
            return;
        }
        let file = beside.dotenv().unwrap_or_default();
        let values = s1post_model::parse_dotenv(&decode(&file)).unwrap_or_default();
        let mut missing = vec![];
        for name in used {
            let value = values.iter().rev().find(|(known, _)| *known == name);
            let value = value.map(|(_, value)| value.clone()).unwrap_or_default();
            let is_missing = value.is_empty();
            let doc = VariableDoc {
                secret: true,
                ..VariableDoc::new(&name, value)
            };
            if foreign::add_variable(&mut self.variables, doc) && is_missing {
                missing.push(name);
            }
        }
        if !missing.is_empty() {
            self.bundle.note(
                tree.doc.name(),
                format!(
                    "environment variable {} is not in the .env file next to the collection; fill \
                     in its value in the collection variables",
                    missing.join(", ")
                ),
            );
        }
    }
}

/// Names in `bru.getProcessEnv('NAME')` and `process.env.NAME` of a script.
fn process_names(code: &str, found: &mut Vec<String>) {
    for (start, _) in code.match_indices("getProcessEnv(") {
        let inside = code[start + "getProcessEnv(".len()..].trim_start();
        let Some(quote) = inside.chars().next().filter(|c| "'\"`".contains(*c)) else {
            continue;
        };
        if let Some((name, _)) = inside[1..].split_once(quote) {
            found.push(name.to_owned());
        }
    }
    for (start, word) in code.match_indices("process.env.") {
        let rest = &code[start + word.len()..];
        let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_');
        found.push(rest[..end.unwrap_or(rest.len())].to_owned());
    }
    found.retain(|name| !name.is_empty() && !name.contains("${"));
}
