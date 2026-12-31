//! Tools that only read.

use apivo_agent::tools::PAGE;
use apivo_store::{Doc, Entry, Kind, SPEC_KEY, StoreError, Workspace};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{
    outward::Outward,
    run::{Reply, route},
};
use crate::ctx::Ctx;

const FOUND: usize = 100;
const MOST_READ: usize = 20;

fn said(error: crate::ApiError) -> String {
    error.message
}

async fn outward(ctx: &Ctx) -> Result<Outward, String> {
    Outward::new(ctx).await.map_err(said)
}

/// The environment selected in the app, else the one the workspace file names.
pub(super) async fn active_environment(ctx: &Ctx) -> Result<Option<String>, String> {
    let workspace = ctx.space().map_err(said)?.id.clone();
    let chosen = ctx.db().state(&workspace, "environment");
    let chosen = chosen.map_err(|error| error.to_string())?;
    ctx.files(move |files| {
        let exists = |id: &str| files.environments().iter().any(|one| one == id);
        Ok(match chosen {
            // Choosing no environment is a choice too.
            Some(chosen) => chosen.as_str().filter(|id| exists(id)).map(str::to_owned),
            None => files.manifest().extra.get("environment").and_then(|value| {
                let id = value.as_str().filter(|id| exists(id));
                id.map(str::to_owned)
            }),
        })
    })
    .await
    .map_err(said)
}

fn named(files: &Workspace, ids: &[String]) -> Vec<Value> {
    ids.iter()
        .filter_map(|id| files.get(id).ok())
        .map(|entry| json!({ "id": entry.id, "name": entry.doc.name() }))
        .collect()
}

pub(super) async fn workspace(ctx: &Ctx) -> Result<Reply, String> {
    let problems = route(ctx, "problem.list", json!({})).await?;
    let problems = problems.as_array().cloned().unwrap_or_default();
    let environment = active_environment(ctx).await?;
    let mut told = ctx
        .files(|files| {
            Ok(json!({
                "name": files.manifest().name,
                "folder": files.root().display().to_string(),
                "collections": named(files, files.collections()),
                "environments": named(files, files.environments()),
            }))
        })
        .await
        .map_err(said)?;
    let seat = ctx.agent.as_ref().ok_or("no agent")?;
    let workspace = ctx.space().map_err(said)?.id.clone();
    let connected = ctx
        .db()
        .agent_connection(&workspace, &seat.by.name)
        .map_err(|error| error.to_string())?
        .is_some();
    told["activeEnvironment"] = json!(environment);
    told["problems"] =
        json!({ "count": problems.len(), "first": problems.iter().take(10).collect::<Vec<_>>() });
    told["access"] = match (connected, seat.access.name()) {
        (false, _) => json!("not connected yet; the first other call asks the user"),
        (true, "read") => json!("read only"),
        (true, "ask") => json!("ask before changes"),
        (true, _) => json!("apply edits; sends that change data still ask"),
    };
    Ok(Reply::Data(told))
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct Find {
    query: Option<String>,
    inside: Option<String>,
    #[serde(rename = "where")]
    place: Option<String>,
    kinds: Vec<Kind>,
    cursor: Option<String>,
}

struct Found {
    id: String,
    kind: Kind,
    path: Vec<String>,
    doc: std::sync::Arc<Doc>,
}

/// Every item under `inside`, or in the workspace, in tree order.
fn walk(files: &Workspace, inside: Option<&str>) -> Result<Vec<Found>, StoreError> {
    let tops: Vec<String> = match inside {
        Some(id) => files.get(id)?.children.clone(),
        None => [files.collections(), files.environments()].concat(),
    };
    let mut found = vec![];
    let mut waiting: Vec<(String, Vec<String>)> =
        tops.into_iter().rev().map(|id| (id, vec![])).collect();
    while let Some((id, path)) = waiting.pop() {
        let Ok(entry) = files.get(&id) else { continue };
        let mut below = path.clone();
        below.push(entry.doc.name().to_owned());
        waiting.extend(
            entry
                .children
                .iter()
                .rev()
                .map(|child| (child.clone(), below.clone())),
        );
        found.push(Found {
            id: entry.id.clone(),
            kind: entry.kind,
            path,
            doc: entry.doc.clone(),
        });
    }
    Ok(found)
}

/// Text of one part of a covered document, lowercased, for matching.
fn part_text(shown: &Value, place: &str) -> String {
    let keys: &[&str] = match place {
        "name" => &["name"],
        "url" => &["url", "params", "pathParams"],
        "body" => &["body", "savedBodies"],
        "script" => &["scripts"],
        _ => return shown.to_string().to_lowercase(),
    };
    let parts = keys.iter().filter_map(|key| shown.get(key));
    let text: Vec<String> = parts
        .map(|part| match part {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .collect();
    text.join("\n").to_lowercase()
}

/// Matching runs on the covered content, so a search cannot be used to guess a secret.
fn matches(shown: &Value, query: &str, place: &str) -> bool {
    let query = query.trim().to_lowercase();
    let method = shown.get("method").and_then(Value::as_str);
    if let Some((first, rest)) = query.split_once(char::is_whitespace)
        && method.is_some_and(|method| method.eq_ignore_ascii_case(first))
    {
        return part_text(shown, "url").contains(rest.trim());
    }
    match place {
        "" => ["name", "url"]
            .iter()
            .any(|place| part_text(shown, place).contains(&query)),
        place => part_text(shown, place).contains(&query),
    }
}

pub(super) async fn find(ctx: &Ctx, find: Find) -> Result<Reply, String> {
    let outward = outward(ctx).await?;
    let inside = find.inside.clone();
    let has_query = find
        .query
        .as_deref()
        .is_some_and(|text| !text.trim().is_empty());
    let found = ctx
        .files(move |files| {
            let all = walk(files, inside.as_deref())?;
            Ok(all
                .into_iter()
                // Without a query only what is directly there.
                .filter(|one| has_query || one.path.is_empty())
                .collect::<Vec<_>>())
        })
        .await
        .map_err(said)?;
    let mut rows = vec![];
    for one in found {
        if !find.kinds.is_empty() && !find.kinds.contains(&one.kind) {
            continue;
        }
        let shown = outward.doc(&one.doc).map_err(said)?;
        if let Some(query) = find.query.as_deref().filter(|_| has_query)
            && !matches(&shown, query, find.place.as_deref().unwrap_or_default())
        {
            continue;
        }
        let mut row = json!({ "id": one.id, "kind": one.kind, "name": shown["name"] });
        if !one.path.is_empty() {
            row["path"] = json!(one.path.join(" / "));
        }
        for key in ["method", "url"] {
            if let Some(value) = shown.get(key) {
                row[key] = value.clone();
            }
        }
        rows.push(row);
    }
    let from: usize = match &find.cursor {
        Some(text) => text.parse().map_err(|_| "that cursor is not from here")?,
        None => 0,
    };
    let total = rows.len();
    let mut size = 0;
    let page: Vec<Value> = rows
        .into_iter()
        .skip(from)
        .take(FOUND)
        // Long names and paths make fewer rows fit in one answer.
        .take_while(|row| {
            let is_first = size == 0;
            size += row.to_string().chars().count() + 1;
            is_first || size < PAGE - 200
        })
        .collect();
    let next = from + page.len();
    let mut told = json!({ "total": total, "items": page });
    if next < total {
        told["cursor"] = json!(next.to_string());
    }
    Ok(Reply::Data(told))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Read {
    ids: Vec<String>,
    /// Applied where the answer is cut, see `run::page`.
    #[serde(rename = "offset")]
    _offset: Option<usize>,
}

/// What an item takes from the folders and collection above it.
fn inherited(files: &Workspace, entry: &Entry) -> Vec<(String, std::sync::Arc<Doc>)> {
    let line = files.lineage(&entry.id);
    line.iter()
        .skip(1)
        .map(|entry| (entry.id.clone(), entry.doc.clone()))
        .collect()
}

pub(super) async fn read(ctx: &Ctx, read: Read) -> Result<Reply, String> {
    if read.ids.len() > MOST_READ {
        return Err(format!("read at most {MOST_READ} items at once"));
    }
    let outward = outward(ctx).await?;
    let found = ctx
        .files(move |files| {
            read.ids
                .iter()
                .map(|id| {
                    let entry = files.get(id)?;
                    if let Some(problem) = &entry.problem {
                        return Err(StoreError::Broken(problem.message.clone()));
                    }
                    let path = entry.path.display().to_string();
                    Ok((entry.clone(), path, inherited(files, entry)))
                })
                .collect::<Result<Vec<_>, StoreError>>()
        })
        .await
        .map_err(said)?;
    let mut items = vec![];
    for (entry, file, above) in found {
        let mut levels = vec![];
        for (id, doc) in above {
            let mut shown = outward.doc(&doc).map_err(said)?;
            if let Some(fields) = shown.as_object_mut() {
                fields.retain(|key, _| {
                    [
                        "name",
                        "auth",
                        "headers",
                        "scripts",
                        "checks",
                        "variables",
                        "settings",
                    ]
                    .contains(&key.as_str())
                });
                fields.insert("id".into(), json!(id));
            }
            levels.push(shown);
        }
        let mut item = json!({
            "id": entry.id,
            "file": file,
            "revision": entry.revision,
            "content": outward.doc(&entry.doc).map_err(said)?,
        });
        if let Some(content) = item["content"].as_object_mut() {
            content.remove(SPEC_KEY);
        }
        if !levels.is_empty() {
            item["inheritsFrom"] = json!(levels);
        }
        items.push(item);
    }
    Ok(Reply::Data(json!({ "items": items })))
}

pub(super) async fn variables(ctx: &Ctx, mut given: Map<String, Value>) -> Result<Reply, String> {
    if !given.contains_key("environment")
        && let Some(id) = active_environment(ctx).await?
    {
        given.insert("environment".into(), json!(id));
    }
    let found = route(ctx, "variables.visible", Value::Object(given)).await?;
    let rows: Vec<Value> = found
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["origin"] != "dataset")
        .map(|row| {
            let mut shown = json!({
                "name": row["name"],
                "from": row["origin"],
                "secret": row["secret"],
                "hasValue": row["empty"] != true,
            });
            if row["secret"] != true && !row["value"].is_null() {
                shown["value"] = row["value"].clone();
            }
            if row["shadowed"] == true {
                shown["shadowed"] = json!(true);
            }
            shown
        })
        .collect();
    Ok(Reply::Data(json!({ "variables": rows })))
}
