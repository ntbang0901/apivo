//! Những gì cần biết trước khi chuyển phần tử sang workspace khác.

use std::collections::BTreeMap;

use s1post_store::{Doc, Kind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::transfer::{LeftVariables, left_secrets};
use crate::{ApiError, ctx::Ctx, domain::workspace::TreeNode, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("item.places", places),
        Route::new("item.needs", needs),
    ]
}

#[derive(Deserialize, TS)]
struct WorkspaceAt {
    /// Thư mục của workspace.
    path: String,
}

/// Những chỗ đặt được phần tử trong một workspace: collection và folder.
#[derive(Serialize, TS)]
struct Places {
    collections: Vec<String>,
    nodes: BTreeMap<String, TreeNode>,
}

async fn places(ctx: Ctx, params: WorkspaceAt) -> Result<Places, ApiError> {
    let there = ctx.at(Some(params.path)).await?;
    there
        .files(|files| {
            let is_group = |id: &String| {
                files
                    .get(id)
                    .is_ok_and(|entry| matches!(entry.kind, Kind::Collection | Kind::Folder))
            };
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
}

/// Một environment có biến mà các phần tử sắp chuyển đang dùng.
#[derive(Serialize, TS)]
struct NeededEnvironment {
    id: String,
    name: String,
    color: String,
    /// Tên các biến được dùng tới.
    uses: Vec<String>,
    /// Tên các biến bí mật có giá trị trên máy này. Giá trị của chúng sẽ không đi theo.
    secrets: Vec<String>,
    /// Nơi nhận đã có environment này.
    exists: bool,
}

#[derive(Serialize, TS)]
struct Needs {
    environments: Vec<NeededEnvironment>,
    secrets: Vec<LeftVariables>,
    /// Các biến được dùng tới nhưng nằm ở collection không chuyển theo.
    variables: Vec<LeftVariables>,
    /// Tên những phần tử còn chữ chưa lưu. Chữ đó không nằm trong file nên không đi theo.
    unsaved: Vec<String>,
}

/// Những gì nên biết trước khi chuyển: environment liên quan và bí mật không đi theo.
async fn needs(ctx: Ctx, params: NeedsOf) -> Result<Needs, ApiError> {
    let source = ctx.at(params.from).await?;
    let target = ctx.at(params.to).await?;
    let ids = params.ids.clone();
    let drafts = source.db().drafts(&source.space()?.id)?;
    let (mut environments, scopes, variables, unsaved) = source
        .files(move |files| {
            let mut text = String::new();
            let mut declared = vec![];
            let mut scopes = vec![];
            let mut unsaved = vec![];
            for id in &ids {
                files.tree(id)?.visit(&mut |one| {
                    if drafts.contains_key(&one.id) {
                        unsaved.push(one.doc.name().to_owned());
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
            let mut variables = vec![];
            for id in files.collections() {
                let entry = files.get(id)?;
                let is_home = |one: &String| {
                    let line = files.lineage(one);
                    line.iter().skip(1).any(|above| above.id == *id)
                };
                if let Doc::Collection(doc) = entry.doc.as_ref()
                    && ids.iter().any(is_home)
                {
                    let names = doc.variables.iter().map(|variable| &variable.name);
                    let used: Vec<String> = names
                        .filter(|name| mentions(&text, name))
                        .cloned()
                        .collect();
                    if !used.is_empty() {
                        variables.push(LeftVariables {
                            name: doc.name.clone(),
                            variables: used,
                        });
                    }
                }
            }
            let mut found = vec![];
            for id in files.environments() {
                let entry = files.get(id)?;
                let Doc::Environment(doc) = entry.doc.as_ref() else {
                    continue;
                };
                let names = doc.variables.iter().map(|variable| &variable.name);
                let uses: Vec<String> = names
                    .filter(|name| mentions(&text, name))
                    .cloned()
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
            Ok((found, scopes, variables, unsaved))
        })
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
    Ok(Needs {
        environments,
        secrets: left_secrets(&source, scopes).await?,
        variables,
        unsaved,
    })
}

/// `text` là JSON, nên dấu nháy kép trong script đã thành `\"`.
fn mentions(text: &str, name: &str) -> bool {
    !name.is_empty()
        && [
            format!("{{{{{name}}}}}"),
            format!("'{name}'"),
            format!("\\\"{name}\\\""),
        ]
        .iter()
        .any(|form| text.contains(form.as_str()))
}
