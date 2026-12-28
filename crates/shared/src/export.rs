//! Gathers the selected items into what gets written out, with exactly the values that are allowed
//! into a file.

mod pick;
mod plain;
mod variables;

use std::{collections::HashMap, sync::Arc};

use s1post_exchange::write::{Export, Omission};
use s1post_runner::Redactor;
use s1post_store::{Doc, GLOBALS, Workspace};
use serde::Serialize;
use ts_rs::TS;

pub use pick::Picked;
pub use plain::{PlainPart, PlainSecret, plain_secrets};
use variables::Variables;

use crate::{
    Error,
    values::{Layer, Values},
};

/// Secret variables of one collection, one environment or the globals.
#[derive(Debug, Serialize, TS)]
pub struct SecretsOf {
    pub item: String,
    pub name: String,
    pub variables: Vec<String>,
}

pub struct Gathered {
    pub export: Export,
    /// Name of what is being exported, used to name the file.
    pub title: String,
    pub secrets: Vec<SecretsOf>,
    pub local_values: u32,
    /// Selected things that cannot go into a file.
    pub left_out: Vec<Omission>,
    /// IDs of the exported items, with the path leading to them.
    pub paths: HashMap<String, String>,
    /// A partially exported collection: the ID in the file, then the real ID in the tree.
    renamed: HashMap<String, String>,
    known: Redactor,
}

impl Gathered {
    pub fn path_of(&self, id: &str) -> String {
        self.paths.get(id).cloned().unwrap_or_default()
    }

    /// The tree ID of an item in the file.
    pub fn original<'a>(&'a self, id: &'a str) -> &'a str {
        self.renamed.get(id).map_or(id, String::as_str)
    }
}

/// Which of this machine's values are written to the file.
#[derive(Clone, Copy, Default)]
pub struct Allowed {
    /// Values of secret variables.
    pub secrets: bool,
    /// Private values in place of the shared ones.
    pub local_values: bool,
}

/// Knows every secret value this machine holds, to recognize them when they are typed directly
/// somewhere else.
pub fn learn_secrets(files: &Workspace, store: Values, known: &mut Redactor) -> Result<(), Error> {
    for layer in Layer::all(files) {
        for variable in &store.merge(&layer)?.scope.values {
            known.learn_variable(variable);
        }
    }
    Ok(())
}

pub fn gather(
    picked: Picked,
    store: Option<Values>,
    allowed: Allowed,
    known: Redactor,
) -> Result<Gathered, Error> {
    let Picked {
        mut export,
        title,
        paths,
        left_out,
    } = picked;
    let mut values = Variables::new(store, allowed.secrets, allowed.local_values, known);
    let mut renamed = HashMap::new();
    for (tree, layer) in export.collections.iter_mut().zip(&title.layers) {
        if tree.id != *layer {
            renamed.insert(tree.id.clone(), layer.clone());
        }
        if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
            values.apply(layer, &mut doc.variables)?;
        }
    }
    for environment in &mut export.environments {
        values.apply(&environment.id, &mut environment.doc.variables)?;
    }
    if let Some(globals) = &mut export.globals {
        values.apply(GLOBALS, &mut globals.variables)?;
    }
    for place in &mut values.secrets {
        place.name = paths.get(&place.item).cloned().unwrap_or_default();
    }
    Ok(Gathered {
        export,
        title: title.name,
        secrets: values.secrets,
        local_values: values.local_values,
        left_out,
        paths,
        renamed,
        known: values.known,
    })
}
