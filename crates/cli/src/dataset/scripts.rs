//! Datasets for `pm.datasets` and `{{name}}`.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::Result;
use s1post_dataset::{Given, ScriptData, Shown, chosen, ids, names};
use s1post_runner::Datasets;

use super::{Found, Shelf, visible};

pub struct ForScripts<'a> {
    pub files: &'a [PathBuf],
    pub near: Option<&'a Path>,
    /// Datasets of the workspace holding `near` take precedence over those of the current folder.
    pub near_first: bool,
    pub allow_outside_files: bool,
    pub named: HashMap<String, String>,
    pub shelf: &'a Shelf,
}

pub struct Scripted {
    pub datasets: Arc<dyn Datasets>,
    /// Dataset, source and view names to their IDs.
    pub names: Arc<HashMap<String, String>>,
}

/// Read everything up front, so a bad `--dataset` file stops before anything is sent.
pub fn for_scripts(asked: ForScripts<'_>) -> Result<Scripted> {
    // A broken workspace must not block a send that uses no dataset, so the reason is only given when a script asks.
    let (shown, unreadable) = match visible(asked.files, asked.near, asked.near_first) {
        Ok(shown) => (shown, None),
        Err(error) if asked.files.is_empty() => (vec![], Some(format!("{error:#}"))),
        Err(error) => return Err(error),
    };
    let working = shown.iter().filter(|found| found.problem.is_none());
    let table = ids(names(working.map(|found| (found.id.as_str(), &found.doc))));
    let only_given = !asked.files.is_empty();
    let find = move |wanted: &str| {
        if let Some(reason) = &unreadable {
            return Err(format!("could not read the workspace datasets: {reason}"));
        }
        let picked = chosen(&shown, wanted, |found| (&found.id, &found.doc.name));
        let found: &Found = picked.map_err(|same| match same.len() {
            0 if only_given => {
                format!("no dataset named {wanted} in the files given with --dataset")
            }
            0 => format!("no dataset is named {wanted}"),
            _ => format!("several datasets are named {wanted}, use the ID"),
        })?;
        if let Some(problem) = &found.problem {
            return Err(format!("dataset file {wanted} is broken: {problem}"));
        }
        Ok(Shown {
            id: found.id.clone(),
            doc: found.doc.clone(),
            root: found.root.clone(),
        })
    };
    let (cache, allow) = (asked.shelf.clone(), asked.allow_outside_files);
    Ok(Scripted {
        datasets: Arc::new(ScriptData::new(Given {
            find: Box::new(find),
            cache: Box::new(move || cache.cache()),
            store: asked.shelf.results(),
            outside: Box::new(move |_: &Path| allow),
            named: asked.named,
        })),
        names: Arc::new(table),
    })
}
