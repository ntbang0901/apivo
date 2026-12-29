//! Which variables decide where requests go or how they sign in. Changing one is changing an
//! address.

use std::collections::{HashMap, HashSet};

use apivo_store::{Doc, GLOBALS, StoreError};
use serde_json::Value;

use crate::{ApiError, ctx::Ctx};

/// Everything each variable name may stand for: the shared values and this machine's own.
#[derive(Default)]
pub(super) struct Values(HashMap<String, Vec<String>>);

impl Values {
    pub async fn read(ctx: &Ctx) -> Result<Self, ApiError> {
        let (mut all, scopes) = ctx
            .files(|files| {
                let mut all: HashMap<String, Vec<String>> = HashMap::new();
                // Global values of this machine need no file.
                let mut scopes = vec![GLOBALS.to_owned()];
                for entry in files.entries() {
                    let variables = match entry.doc.as_ref() {
                        Doc::Environment(doc) => &doc.variables,
                        Doc::Collection(doc) => &doc.variables,
                        _ => continue,
                    };
                    if entry.id != GLOBALS {
                        scopes.push(entry.id.clone());
                    }
                    for one in variables {
                        let value = one.value.as_ref().map(Value::to_string);
                        all.entry(one.name.clone()).or_default().extend(value);
                    }
                }
                Ok((all, scopes))
            })
            .await?;
        let workspace = &ctx.space()?.id;
        for scope in scopes {
            for (name, value) in ctx.db().local_values(workspace, &scope)? {
                let value = value.map(|value| value.to_string());
                all.entry(name).or_default().extend(value);
            }
        }
        Ok(Self(all))
    }

    /// Variables written in `part`, and those their values are written with.
    pub fn names_behind(&self, part: &Value) -> HashSet<String> {
        let mut wanted = vec![];
        names_in(&part.to_string(), &mut wanted);
        let mut found = HashSet::new();
        while let Some(name) = wanted.pop() {
            if found.insert(name.clone()) {
                let values = self.0.get(&name).into_iter().flatten();
                values.for_each(|value| names_in(value, &mut wanted));
            }
        }
        found
    }
}

fn names_in(text: &str, into: &mut Vec<String>) {
    for part in text.split("{{").skip(1) {
        if let Some((name, _)) = part.split_once("}}") {
            into.push(name.trim().to_owned());
        }
    }
}

pub(super) async fn address_variables(ctx: &Ctx) -> Result<HashSet<String>, ApiError> {
    variables_in(ctx, &["/url", "/auth", "/settings/proxy"]).await
}

/// Variables written in one of these places of some item, directly or through another variable.
pub(super) async fn variables_in(
    ctx: &Ctx,
    places: &'static [&'static str],
) -> Result<HashSet<String>, ApiError> {
    let written = ctx
        .files(move |files| {
            let mut found = vec![];
            for entry in files.entries() {
                let doc = serde_json::to_value(entry.doc.as_ref())
                    .map_err(|error| StoreError::Refused(error.to_string()))?;
                found.extend(
                    places
                        .iter()
                        .filter_map(|place| doc.pointer(place).cloned()),
                );
            }
            Ok(Value::Array(found))
        })
        .await?;
    Ok(Values::read(ctx).await?.names_behind(&written))
}
