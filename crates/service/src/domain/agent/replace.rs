//! Replacing text in many items at once, through the app's own search.

use apivo_agent::{patch, policy::Deed};
use apivo_store::new_id;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    outward::Outward,
    permit::{AgentAction, AgentChange, AgentWhat, permit},
    reach::note_agent_scripts,
    run::{Reply, route},
    turn::Step,
};
use crate::ctx::Ctx;

fn said(error: crate::ApiError) -> String {
    error.message
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReplaceText {
    find: String,
    replace: String,
    #[serde(default)]
    regex: bool,
    inside: Option<String>,
    #[serde(rename = "where")]
    place: Option<String>,
    #[serde(default)]
    apply: bool,
}

fn places(place: Option<&str>) -> Vec<&'static str> {
    match place {
        Some("name") => vec!["name"],
        Some("url") => vec!["address", "params"],
        Some("body") => vec!["body"],
        Some("script") => vec!["scripts"],
        _ => vec![],
    }
}

pub(super) async fn replace_text(ctx: &Ctx, given: ReplaceText) -> Result<Reply, String> {
    if given.find.is_empty() {
        return Err("say what to find".into());
    }
    if patch::holds_cover(&json!([given.find, given.replace])) {
        return Err("••• only stands in for a hidden value".into());
    }
    let scope = json!({
        "query": { "text": given.find, "case": true, "marks": true, "word": false, "regex": given.regex },
        "filter": { "places": places(given.place.as_deref()), "within": given.inside },
        "drafts": [],
    });
    let params =
        json!({ "search": format!("agent-{}", new_id()), "scope": scope, "with": given.replace });
    let found = route(ctx, "search.find", params).await?;
    let params =
        json!({ "scope": scope, "with": given.replace, "stamp": found["stamp"], "skip": [] });
    let plan = route(ctx, "search.plan", params.clone()).await?;
    let items = found["items"].as_array().cloned().unwrap_or_default();
    let names: Vec<&Value> = items.iter().map(|item| &item["name"]).collect();
    if !given.apply {
        return Ok(Reply::Data(json!({
            "wouldReplace": plan["hits"], "inItems": plan["saved"], "items": names,
            "warnings": plan["warnings"], "note": "Call again with apply to do it.",
        })));
    }
    if plan["saved"] == 0 {
        return Ok(Reply::Data(json!({ "replaced": 0 })));
    }
    let sensitive = items.iter().any(|item| {
        let hits = item["hits"].as_array();
        hits.into_iter().flatten().any(|hit| {
            ["address", "auth", "variables"]
                .iter()
                .any(|place| hit["place"] == *place)
        })
    });
    let outward = Outward::new(ctx).await.map_err(said)?;
    let changes: Vec<AgentChange> = items
        .iter()
        .map(|item| {
            let lines = |key: &str| {
                let hits = item["hits"].as_array().into_iter().flatten();
                let texts: Vec<String> = hits
                    .map(|hit| {
                        let text = hit[key].as_str().unwrap_or_default();
                        outward.text(text)
                    })
                    .collect();
                texts.join("\n")
            };
            AgentChange {
                name: item["name"].as_str().unwrap_or_default().to_owned(),
                kind: serde_json::from_value(item["kind"].clone()).ok(),
                what: AgentWhat::Changed,
                before: lines("text"),
                after: lines("after"),
            }
        })
        .collect();
    match sensitive {
        true => {
            permit(ctx, Deed::Sensitive, "sensitive", || {
                AgentAction::Sensitive { changes }
            })
            .await?
        }
        false => {
            permit(ctx, Deed::Change, "change", || AgentAction::Change {
                changes,
            })
            .await?
        }
    }
    let ids: Vec<String> = items
        .iter()
        .filter_map(|item| item["id"].as_str().map(str::to_owned))
        .collect();
    let wanted = ids.clone();
    let before = ctx
        .files(move |files| {
            Ok(wanted
                .iter()
                .filter_map(|id| Some((id.clone(), files.get(id).ok()?.doc.clone())))
                .collect::<Vec<_>>())
        })
        .await
        .map_err(said)?;
    let mut steps = vec![];
    for (id, doc) in &before {
        let step = Step::begin(
            ctx,
            "edit",
            id,
            doc.name(),
            &json!({ "before": doc.as_ref(), "after": doc.as_ref() }),
        );
        steps.push(step.map_err(said)?);
    }
    let done = match route(ctx, "search.replace", params).await {
        Ok(done) => done,
        Err(error) => {
            steps.into_iter().for_each(|step| step.drop(ctx));
            return Err(error);
        }
    };
    let changed: Vec<&str> = done["undo"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["id"].as_str())
        .collect();
    for (step, (id, old)) in steps.into_iter().zip(before) {
        if !changed.contains(&id.as_str()) {
            step.drop(ctx);
            continue;
        }
        let wanted = id.clone();
        let new = ctx
            .files(move |files| Ok(files.get(&wanted)?.doc.clone()))
            .await
            .map_err(said)?;
        note_agent_scripts(ctx, &id, Some(&old), &new).map_err(said)?;
        step.done(
            ctx,
            &id,
            &json!({ "before": old.as_ref(), "after": new.as_ref() }),
        )
        .map_err(said)?;
    }
    Ok(Reply::Data(
        json!({ "replaced": done["hits"], "items": names }),
    ))
}
