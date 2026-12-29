//! The variables a script changed. Variables not listed here keep their original value.

use std::collections::{HashMap, HashSet};

use apivo_core::{Scope, Scopes, Variable};

use crate::veil::{Veil, carries_cover};
use serde::{Deserialize, Serialize};

/// The type of a local variable holding undefined, which JSON cannot express.
const UNDEFINED: &str = "undefined";

/// A variable name and the enabled variables left under that name. An empty list means it was removed.
type Changes = Vec<(String, Vec<Variable>)>;

/// `pm.iterationData` is not here: a script only sees its own edits to it, and the data row stays unchanged.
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
    /// The differences, except local variables, which do not leave the request.
    pub(crate) fn between(before: &Scopes, after: &Scopes) -> Self {
        Self {
            local: vec![],
            environment: difference(&before.environment, &after.environment),
            collection: difference(&before.collection, &after.collection),
            globals: difference(&before.globals, &after.globals),
        }
    }

    /// Drops writes of a covered value, so a script copying what it saw never replaces a secret, and
    /// writes to the variables the veil keeps as they are.
    pub(crate) fn without_covered(mut self, veil: &dyn Veil) -> Self {
        for changes in [
            &mut self.local,
            &mut self.environment,
            &mut self.collection,
            &mut self.globals,
        ] {
            changes.retain(|(name, left)| !veil.keeps(name) && !left.iter().any(carries_cover));
        }
        self
    }

    /// The same changes as a covered script may see them.
    pub(crate) fn hidden(&self, veil: &dyn Veil) -> Self {
        let hide = |changes: &Changes| {
            let cover = |(name, left): &(String, Vec<Variable>)| {
                let mut scope = Scope {
                    values: left.clone(),
                    ..Scope::default()
                };
                veil.hide(&mut scope);
                (name.clone(), scope.values)
            };
            changes.iter().map(cover).collect()
        };
        Self {
            local: hide(&self.local),
            environment: hide(&self.environment),
            collection: hide(&self.collection),
            globals: hide(&self.globals),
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

/// The remaining variables keep their place and unknown keys in the file. Disabled variables are out of the script's reach.
fn apply(scope: &mut Scope, changes: Changes) {
    if changes.is_empty() {
        return;
    }
    // Exported files write the type "any" for every variable; new variables do the same for consistency. A script cannot
    // change a stored type, except for local variables that are undefined.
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
