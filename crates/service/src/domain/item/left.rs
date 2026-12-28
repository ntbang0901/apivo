//! Collection variables used by items about to leave.

use std::collections::{BTreeSet, HashMap, HashSet};

use s1post_dynamic::expression::Expression;
use s1post_model::variable_names;
use s1post_store::{Doc, Entry, StoreError, VariableDoc, Workspace};
use serde_json::Value;

use super::transfer::LeftVariables;
use crate::{ApiError, ctx::Ctx};

/// A used variable of a collection the item is leaving.
pub(super) struct Left {
    pub id: String,
    pub name: String,
    pub variables: Vec<VariableDoc>,
}

impl From<Left> for LeftVariables {
    fn from(left: Left) -> Self {
        Self {
            name: left.name,
            variables: left.variables.into_iter().map(|one| one.name).collect(),
        }
    }
}

/// Collections containing `ids`.
pub(super) fn homes(files: &Workspace, ids: &[String]) -> Result<Vec<Entry>, StoreError> {
    let is_home = |id: &str| {
        ids.iter().any(|one| {
            let line = files.lineage(one);
            line.iter().skip(1).any(|above| above.id == id)
        })
    };
    let found = files.collections().iter().filter(|id| is_home(id));
    found.map(|id| files.get(id).cloned()).collect()
}

/// Used variables of the collections containing `ids`, unsaved text included.
pub(super) async fn used_by(ctx: &Ctx, ids: Vec<String>) -> Result<Vec<Left>, ApiError> {
    let drafts = ctx.db().drafts(&ctx.space()?.id)?;
    let (homes, text) = ctx
        .files(move |files| {
            let mut text = String::new();
            for id in &ids {
                files.tree(id)?.visit(&mut |one| {
                    text += &serde_json::to_string(one.doc.as_ref()).unwrap_or_default();
                    if let Some(draft) = drafts.get(&one.id) {
                        text += &draft.to_string();
                    }
                });
            }
            Ok((homes(files, &ids)?, text))
        })
        .await?;
    ctx.blocking(move |ctx| used(ctx, &homes, &text)).await
}

/// Variables of `homes` that `text` uses, also only through another variable's value.
pub(super) fn used(ctx: &Ctx, homes: &[Entry], text: &str) -> Result<Vec<Left>, ApiError> {
    let space = &ctx.space()?.id;
    let mut left = vec![];
    for home in homes {
        let Doc::Collection(doc) = home.doc.as_ref() else {
            continue;
        };
        let mut values: HashMap<&str, String> = HashMap::new();
        for one in doc.variables.iter().filter(|one| one.enabled) {
            // With the same name the later row wins.
            let value = one.value.as_ref().map(Value::to_string);
            values.insert(&one.name, value.unwrap_or_default());
        }
        for (name, value) in ctx.db().local_values(space, &home.id)? {
            if let Some(known) = values.get_mut(name.as_str()) {
                *known += &value.map(|one| one.to_string()).unwrap_or_default();
            }
        }
        let names: HashSet<&str> = values.keys().copied().collect();
        let mut found = mentioned(text, &names);
        let mut unread: Vec<&str> = found.iter().copied().collect();
        while let Some(name) = unread.pop() {
            for more in mentioned(&values[name], &names) {
                if found.insert(more) {
                    unread.push(more);
                }
            }
        }
        let mut variables: Vec<VariableDoc> = vec![];
        for one in doc.variables.iter().filter(|one| one.enabled) {
            if found.contains(one.name.as_str()) {
                variables.retain(|kept| kept.name != one.name);
                variables.push(one.clone());
            }
        }
        if !variables.is_empty() {
            left.push(Left {
                id: home.id.clone(),
                name: doc.name.clone(),
                variables,
            });
        }
    }
    Ok(left)
}

/// Removes from `left` what the collection containing `into` already has, and that collection
/// itself.
pub(super) async fn missing_in(
    ctx: &Ctx,
    into: &str,
    mut left: Vec<Left>,
) -> Result<(String, Vec<Left>), ApiError> {
    let into = into.to_owned();
    let (scope, mut known) = ctx
        .files(move |files| {
            let line = files.lineage(&into);
            let scope = line.last().map(|entry| entry.id.clone()).unwrap_or(into);
            let Doc::Collection(doc) = files.get(&scope)?.doc.as_ref() else {
                return Ok((scope, BTreeSet::new()));
            };
            let declared = doc.variables.iter().filter(|one| one.enabled);
            let known = declared.map(|one| one.name.clone()).collect();
            Ok((scope, known))
        })
        .await?;
    let space = ctx.space()?.id.clone();
    let values = ctx.db().local_values(&space, &scope)?.into_iter();
    known.extend(values.map(|(name, _)| name));
    let secrets = ctx.db().secrets(&ctx.secret_owner(&scope)?)?.into_iter();
    known.extend(secrets.map(|row| row.name));
    left.retain(|one| one.id != scope);
    for one in &mut left {
        // When two old collections share a name, only the first is taken.
        one.variables
            .retain(|variable| known.insert(variable.name.clone()));
    }
    left.retain(|one| !one.variables.is_empty());
    Ok((scope, left))
}

/// Names among `names` that `text` mentions, in `{{…}}` or between a script's quotes. Reads `text`
/// only once, since a thousand requests with a few hundred variables is normal. `text` is JSON, so
/// its double quotes are `\"`.
pub(super) fn mentioned<'n>(text: &str, names: &HashSet<&'n str>) -> HashSet<&'n str> {
    let known = |name: &str| {
        names
            .get(name)
            .copied()
            .filter(|name: &&str| !name.is_empty())
    };
    let quoted = ["'", "`", "\\\""].into_iter();
    let mut found: HashSet<&str> = quoted
        .flat_map(|quote| text.split(quote))
        .filter_map(known)
        .collect();
    let tokens: HashSet<&str> = variable_names(text).collect();
    for token in tokens {
        found.extend(known(token));
        let plain = if token.contains('\\') {
            serde_json::from_str(&format!("\"{token}\"")).unwrap_or_default()
        } else {
            token.to_owned()
        };
        // A name can still stand in an expression, such as `{{name | upper}}` or as a function
        // argument.
        if let Some(Ok(expression)) = Expression::parse(&plain) {
            found.extend(expression.variables().filter_map(known));
        }
    }
    found
}
