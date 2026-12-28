//! A collection imported into another one has to share its variable table. A variable with the same
//! name and another value gets a new name, or its requests would go to the old collection's server.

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

/// A variable name and its value in the outermost collection. `None` when the value is not certain.
type Known = HashMap<String, Option<String>>;

impl<D: Desk> Writer<'_, D> {
    /// What was read from each file, with the variables that may not be shared with the destination
    /// renamed. Runs before environments are written, as those coming with a file change too.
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
                // Without this place the write step reports the error.
                bundles.push(bundle);
                continue;
            };
            if !roots.contains_key(&root) {
                let known = self.known_values(&root)?;
                roots.insert(root.clone(), known);
            }
            let known = roots.get_mut(&root).expect("just added above");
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
                            variable: Some(new.clone()),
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

    /// The value a request in collection `root` currently gets from each of its variables.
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
            // Of two variables with one name, the enabled one supplies the value.
            if one.enabled || !known.contains_key(&one.name) {
                known.insert(one.name, value);
            }
        }
        Ok(known)
    }
}

/// The value written in the declaration. An empty secret was left out on export, so it is unknown.
fn incoming(variable: &VariableDoc) -> Option<String> {
    let value = variable.value.as_ref().filter(|value| !value.is_null());
    let text = value.map(s1post_core::value_to_text).unwrap_or_default();
    (!variable.secret || !text.is_empty()).then_some(text)
}

fn rename_in_collection(tree: &mut Tree, renames: &[(String, String)]) {
    // Scripts set an environment variable of the same name and read it back with `{{name}}`.
    let scopes = Scopes {
        collection: true,
        environment: true,
        ..Scopes::default()
    };
    rename_collection_variables(tree, &mut [], renames, scopes);
}

/// Environments imported in the same pass exist to override collection variables, so they must
/// override the new names too. Old names stay, as other things may still use that environment.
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

/// The variables of `tree` that need another name: (old, new).
fn new_names(tree: &Tree, known: &Known, taken: &HashSet<String>) -> Vec<(String, String)> {
    let Doc::Collection(doc) = tree.doc.as_ref() else {
        return vec![];
    };
    // Each name once, with the value of the enabled variable.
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
            // A value referring to a renamed variable means something else now too.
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
