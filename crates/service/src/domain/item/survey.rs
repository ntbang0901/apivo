//! What to know before moving items to another workspace.

use std::collections::BTreeMap;

use s1post_store::Doc;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    left::{self, mentioned},
    transfer::{LeftVariables, left_secrets},
};
use crate::{ApiError, ctx::Ctx, domain::workspace::TreeNode, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("item.places", places),
        Route::new("item.needs", needs),
    ]
}

#[derive(Deserialize, TS)]
struct WorkspaceAt {
    /// The workspace directory.
    path: String,
}

/// Places in a workspace that can hold items: collections and folders.
#[derive(Serialize, TS)]
struct Places {
    collections: Vec<String>,
    nodes: BTreeMap<String, TreeNode>,
}

async fn places(ctx: Ctx, params: WorkspaceAt) -> Result<Places, ApiError> {
    let there = ctx.at(Some(params.path)).await?;
    there
        .files(|files| {
            let is_group = |id: &String| files.get(id).is_ok_and(|entry| entry.kind.is_group());
            let mut nodes = BTreeMap::new();
            let mut waiting = files.collections().to_vec();
            while let Some(id) = waiting.pop() {
                let mut node = TreeNode::of(files.get(&id)?);
                node.children.retain(is_group);
                waiting.extend(node.children.iter().cloned());
                nodes.insert(id, node);
            }
            Ok(Places {
                collections: files.collections().to_vec(),
                nodes,
            })
        })
        .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct NeedsOf {
    ids: Vec<String>,
    from: Option<String>,
    to: Option<String>,
    /// The receiving folder or collection, for moves within one workspace.
    into: Option<String>,
}

/// An environment with variables the moving items use.
#[derive(Serialize, TS)]
struct NeededEnvironment {
    id: String,
    name: String,
    color: String,
    /// Names of the used variables.
    uses: Vec<String>,
    /// Names of secret variables with a value on this machine. Their values do not travel.
    secrets: Vec<String>,
    /// The destination already has this environment.
    exists: bool,
}

#[derive(Serialize, TS)]
struct Needs {
    environments: Vec<NeededEnvironment>,
    secrets: Vec<LeftVariables>,
    /// Used variables living in collections that do not move.
    variables: Vec<LeftVariables>,
    /// Names of items with unsaved text. That text is not in the file and does not travel.
    unsaved: Vec<String>,
}

/// What to know before moving: related environments and secrets that stay.
async fn needs(ctx: Ctx, params: NeedsOf) -> Result<Needs, ApiError> {
    let source = ctx.at(params.from).await?;
    let target = ctx.at(params.to).await?;
    let ids = params.ids.clone();
    let drafts = source.db().drafts(&source.space()?.id)?;
    let (mut environments, scopes, homes, text, unsaved) = source
        .files(move |files| {
            let mut text = String::new();
            let mut declared = vec![];
            let mut scopes = vec![];
            let mut unsaved = vec![];
            for id in &ids {
                files.tree(id)?.visit(&mut |one| {
                    if let Some(draft) = drafts.get(&one.id) {
                        unsaved.push(one.doc.name().to_owned());
                        text += &draft.to_string();
                    }
                    text += &serde_json::to_string(one.doc.as_ref()).unwrap_or_default();
                    match one.doc.as_ref() {
                        Doc::Collection(doc) => {
                            declared.extend(doc.environments.iter().cloned());
                            scopes.push(one.id.clone());
                        }
                        Doc::Environment(doc) => {
                            declared.extend(doc.extends.iter().cloned());
                            scopes.push(one.id.clone());
                        }
                        _ => {}
                    }
                });
            }
            let mut found = vec![];
            for id in files.environments() {
                let entry = files.get(id)?;
                let Doc::Environment(doc) = entry.doc.as_ref() else {
                    continue;
                };
                let names = doc.variables.iter().map(|variable| variable.name.as_str());
                let known = mentioned(&text, &names.clone().collect());
                let uses: Vec<String> = names
                    .filter(|name| known.contains(name))
                    .map(str::to_owned)
                    .collect();
                if !ids.contains(id) && (!uses.is_empty() || declared.contains(id)) {
                    found.push(NeededEnvironment {
                        id: id.clone(),
                        name: doc.name.clone(),
                        color: doc.color.clone(),
                        uses,
                        secrets: vec![],
                        exists: false,
                    });
                }
            }
            Ok((found, scopes, left::homes(files, &ids)?, text, unsaved))
        })
        .await?;
    let variables = source
        .blocking(move |ctx| left::used(ctx, &homes, &text))
        .await?;
    for one in &mut environments {
        let saved = source.db().secrets(&source.secret_owner(&one.id)?)?;
        one.secrets = saved.into_iter().map(|row| row.name).collect();
    }
    let environments = target
        .files(move |files| {
            for one in &mut environments {
                one.exists = files.get(&one.id).is_ok();
            }
            Ok(environments)
        })
        .await?;
    let variables = match &params.into {
        Some(into) => left::missing_in(&source, into, variables).await?.1,
        None => variables,
    };
    Ok(Needs {
        environments,
        secrets: left_secrets(&source, scopes).await?,
        variables: variables.into_iter().map(LeftVariables::from).collect(),
        unsaved,
    })
}
