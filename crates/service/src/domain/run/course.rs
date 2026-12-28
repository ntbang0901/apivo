//! Chooses which requests run, in which order, from what the user clicked.

use std::collections::HashSet;

use s1post_store::{Doc, Picked, RequestDoc, RunConfig, StoreError, Tree, Workspace, picks};

use crate::{domain::request::Layers, values::Layer};

/// The part of a run within one collection. Parts run one after another.
pub(super) struct Leg {
    pub tree: Tree,
    pub layers: Layers,
    pub picks: Vec<Picked>,
}

pub(super) struct Course {
    pub legs: Vec<Leg>,
    /// Names of the chosen things.
    pub names: Vec<String>,
    pub environment_name: String,
}

impl Course {
    pub fn read(
        files: &Workspace,
        targets: &[String],
        config: &RunConfig,
        environment: Option<&str>,
    ) -> Result<Self, StoreError> {
        let mut names = vec![];
        let mut roots: Vec<String> = vec![];
        for id in targets {
            let line = files.lineage(id);
            // Deleted elsewhere already: skip it, the rest still runs.
            let (Some(own), Some(root)) = (line.first(), line.last()) else {
                continue;
            };
            if !matches!(root.doc.as_ref(), Doc::Collection(_) | Doc::Request(_)) {
                continue;
            }
            names.push(own.doc.name().to_owned());
            if !roots.contains(&root.id) {
                roots.push(root.id.clone());
            }
        }
        let environment_name = match environment {
            Some(id) => files.get(id)?.doc.name().to_owned(),
            None => String::new(),
        };
        let wanted: HashSet<&str> = targets.iter().map(String::as_str).collect();
        let mut legs = vec![];
        for root in &roots {
            let tree = files.tree(root)?;
            let picks = picks(&tree, &wanted, config);
            if picks.is_empty() {
                continue;
            }
            legs.push(Leg {
                layers: Layers {
                    environments: environment
                        .map(|id| Layer::environments(files, id))
                        .unwrap_or_default(),
                    collection: Layer::read(files, root),
                    globals: Layer::globals(files),
                },
                tree,
                picks,
            });
        }
        Ok(Self {
            legs,
            names,
            environment_name,
        })
    }
}

impl Leg {
    pub fn docs(&self) -> Vec<&RequestDoc> {
        fn gather<'a>(tree: &'a Tree, found: &mut Vec<&'a RequestDoc>) {
            if let Doc::Request(doc) = tree.doc.as_ref() {
                found.push(doc);
            }
            tree.children.iter().for_each(|child| gather(child, found));
        }
        let mut found = vec![];
        gather(&self.tree, &mut found);
        found
    }
}
