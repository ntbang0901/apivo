//! Reads with the format and options the user gave, then chooses what to import.

use std::{collections::HashSet, sync::Arc};

use anyhow::Result;
use apivo_exchange::{Format, OptionKind, OptionSpec, current_id};
use apivo_shared::import::{
    formats,
    plan::{Plan, Row},
    same_collection, same_environment,
    writer::{DotenvChoice, EnvValue, FileChoice, Take, TakeGlobals},
};
use apivo_store::Workspace;
use serde_json::{Map, Value};

use crate::{fail::Fail, manage::find};

/// Name of the collection for requests outside any collection, as in the app.
pub const GROUP: &str = "Imported";

/// Reads the affected files again according to `--format` and `--option`.
pub fn read_as(mut plan: Plan, format: Option<&str>, options: &[String]) -> Result<Plan> {
    if format.is_none() && options.is_empty() {
        return Ok(plan);
    }
    let format = format.map(known).transpose()?;
    let mut used = vec![false; options.len()];
    let ids: Vec<String> = plan.rows.iter().map(|row| row.id.clone()).collect();
    for id in ids {
        let Some(row) = plan.rows.iter().find(|row| row.id == id) else {
            continue;
        };
        let Some(one) = format.or(row.format) else {
            continue;
        };
        let chosen = chosen(one.options(), options, &mut used)?;
        if format.is_none() && chosen.is_empty() {
            continue;
        }
        // An unreadable source has nothing to read again; its error is already in the row.
        if let Ok(row) = plan.reread_as(&id, one, chosen) {
            plan = plan.with_row(row)?;
        }
    }
    if let Some(at) = used.iter().position(|used| !used) {
        return Err(Fail::usage(format!(
            "none of the formats being imported has an option \"{}\"",
            options[at]
        ))
        .into());
    }
    Ok(plan)
}

fn known(id: &str) -> Result<&'static dyn Format> {
    formats()
        .find(|format| format.id() == current_id(id))
        .ok_or_else(|| {
            let mut ids: Vec<_> = formats().map(Format::id).collect();
            ids.sort_unstable();
            Fail::usage(format!("no format \"{id}\". Formats: {}", ids.join(", "))).into()
        })
}

/// The options a format accepts, from its `specs`. `used` marks those that found a taker.
pub fn chosen(
    specs: &[OptionSpec],
    options: &[String],
    used: &mut [bool],
) -> Result<Map<String, Value>> {
    let mut chosen = Map::new();
    for (at, typed) in options.iter().enumerate() {
        let (name, value) = typed
            .split_once('=')
            .ok_or_else(|| Fail::usage(format!("--option must be NAME=VALUE: \"{typed}\"")))?;
        let Some(spec) = specs.iter().find(|spec| spec.id == name) else {
            continue;
        };
        let read = match spec.kind {
            OptionKind::Toggle { .. } => value.parse::<bool>().ok().map(Value::from),
            OptionKind::Number { max, .. } => value
                .parse::<u32>()
                .ok()
                .filter(|number| *number <= max)
                .map(Value::from),
            OptionKind::Choice { values, .. } => values.contains(&value).then(|| value.into()),
            OptionKind::Text { .. } => Some(value.into()),
        };
        let wants = || match spec.kind {
            OptionKind::Toggle { .. } => "true or false".to_owned(),
            OptionKind::Number { max, .. } => format!("a number from 0 to {max}"),
            OptionKind::Choice { values, .. } => values.join(", "),
            OptionKind::Text { .. } => "text".to_owned(),
        };
        let value =
            read.ok_or_else(|| Fail::usage(format!("--option {name} takes {}", wants())))?;
        chosen.insert(name.to_owned(), value);
        used[at] = true;
    }
    Ok(chosen)
}

/// `--replace` replaces a whole collection of the same name, because many formats have no ID to find the old
/// one by. The imported tree takes the ID of the one it replaces. `name` is what was typed for `--name`.
pub fn aim_at_same_name(plan: &mut Plan, files: &Workspace, name: Option<&str>) -> Result<()> {
    let mut aimed = HashSet::new();
    for row in &mut plan.rows {
        let Some(Ok(bundle)) = Arc::get_mut(row).map(|row| &mut row.outcome) else {
            continue;
        };
        for tree in &mut bundle.collections {
            if same_collection(tree, files).is_some() {
                continue;
            }
            let wanted = find::normal(name.unwrap_or(tree.doc.name()));
            let known = files.collections().iter();
            let same: Vec<_> = known
                .filter(|id| {
                    let entry = files.get(id);
                    entry.is_ok_and(|entry| find::normal(entry.doc.name()) == wanted)
                })
                .collect();
            match same[..] {
                [] => {}
                // With two same-named collections in the source, the second stays a new collection.
                [id] => {
                    if aimed.insert(id.clone()) {
                        tree.id.clone_from(id);
                    }
                }
                _ => {
                    return Err(Fail::refused(format!(
                        "the workspace has {} collections named \"{wanted}\", so it is unclear \
                         which one to replace",
                        same.len()
                    ))
                    .into());
                }
            }
        }
    }
    Ok(())
}

/// Imports everything that could be read, like the app's preset choice.
pub fn all(plan: &Plan, files: &Workspace, place: Option<&str>, replace: bool) -> Vec<FileChoice> {
    let names = plan.environment_names();
    let one = |row: &Arc<Row>| {
        let bundle = row.outcome.as_ref().ok()?;
        if row.covered_by.is_some() {
            return None;
        }
        let take = |clash: bool| match replace && clash {
            true => Take::Replace,
            false => Take::Add,
        };
        let mut choice = FileChoice {
            file: row.id.clone(),
            collections: bundle
                .collections
                .iter()
                .map(|tree| take(same_collection(tree, files).is_some()))
                .collect(),
            environments: bundle
                .environments
                .iter()
                .zip(&names[&*row.id])
                .map(|(doc, name)| take(same_environment(doc, name, files).is_some()))
                .collect(),
            requests: !bundle.requests.is_empty() || !bundle.others.is_empty(),
            globals: match (bundle.globals.is_empty(), replace) {
                (true, _) => TakeGlobals::Skip,
                (false, true) => TakeGlobals::Overwrite,
                (false, false) => TakeGlobals::Missing,
            },
            place: place.map(str::to_owned),
            group: Some(GROUP.to_owned()),
            dotenv: None,
        };
        // Values from a .env file stay on this machine; the environment only records the variable names.
        if row.is_dotenv()
            && let Some(doc) = bundle.environments.first()
        {
            choice.environments.clear();
            choice.dotenv = Some(DotenvChoice {
                name: doc.name.clone(),
                into: same_environment(doc, &doc.name, files),
                variables: doc
                    .variables
                    .iter()
                    .map(|one| EnvValue {
                        name: one.name.clone(),
                        value: one
                            .value
                            .as_ref()
                            .map(apivo_core::value_to_text)
                            .unwrap_or_default(),
                        secret: one.secret,
                    })
                    .collect(),
                watch: false,
            });
        }
        Some(choice)
    };
    plan.rows.iter().filter_map(one).collect()
}
