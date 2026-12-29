//! Replacing text in many items at once, in what the agent is allowed to see.

use apivo_agent::patch;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    outward::Outward,
    run::Reply,
    write::{Planned, write},
};
use crate::{ctx::Ctx, domain::search::rewritten};

/// Items one call may change, so the question can still be read.
const MOST: usize = 500;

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

fn places(place: Option<&str>) -> Result<&'static [&'static str], String> {
    Ok(match place {
        Some("name") => &["name"],
        Some("url") => &["address", "params"],
        Some("body") => &["body"],
        Some("script") => &["scripts"],
        None | Some("anywhere") => &[],
        Some(other) => return Err(format!("where cannot be {other}")),
    })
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
        "filter": { "places": places(given.place.as_deref())?, "within": given.inside },
        "drafts": [],
    });
    let outward = Outward::new(ctx).await.map_err(said)?;
    let found = rewritten(ctx, scope, given.replace, move |doc| outward.doc(doc))
        .await
        .map_err(said)?;
    let hits: usize = found.iter().map(|one| one.hits).sum();
    let names: Vec<&str> = found.iter().map(|one| one.before.name()).collect();
    if !given.apply {
        let problems = found.iter().filter(|one| !one.problems.is_empty());
        let warnings: Vec<Value> = problems
            .map(|one| json!({ "id": one.id, "name": one.before.name(), "problems": one.problems }))
            .collect();
        return Ok(Reply::Data(json!({
            "wouldReplace": hits, "inItems": found.len(), "items": names,
            "warnings": warnings, "note": "Call again with apply to do it.",
        })));
    }
    if found.is_empty() {
        return Ok(Reply::Data(json!({ "replaced": 0 })));
    }
    if found.len() > MOST {
        return Err(format!(
            "this changes {} items; do at most {MOST} at once, folder by folder",
            found.len()
        ));
    }
    let told = json!({ "replaced": hits, "items": names });
    let plans: Vec<Planned> = found
        .into_iter()
        .map(|one| Planned {
            id: one.id,
            before: one.before,
            after: one.after,
            revision: one.revision,
        })
        .collect();
    write(ctx, &plans).await?;
    Ok(Reply::Data(told))
}
