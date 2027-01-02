//! Keeping a collection in step with its specification, over the same comparison the window shows.

use apivo_agent::{policy::Deed, tools::PAGE};
use apivo_local::ChangeKind;
use apivo_spec::drift::Choices;
use apivo_store::{Doc, Tree};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    outward::Outward,
    permit::{AgentAction, AgentWhat, permit},
    reach::known_origins,
    run::Reply,
    scripts::{Changed, note_agent_scripts},
    send::record_consent,
    turn::{Step, touch},
    write::{Planned, change_of, permit_change, sensitive_moves},
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::spec::{self, SpecChange, SpecChangeKind, SpecCompareParams},
};

/// Room for one page of changes, under what one answer holds.
const ROOM: usize = PAGE - 2000;
/// A value or a list in one line is cut at these.
const VALUE: usize = 160;
const PARTS: usize = 12;

fn said(error: ApiError) -> String {
    error.message
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CompareSpec {
    collection: String,
    source: Option<String>,
    comparison: Option<String>,
    item: Option<u32>,
    cursor: Option<String>,
}

pub(super) async fn compare_spec(ctx: &Ctx, given: CompareSpec) -> Result<Reply, String> {
    let id = match &given.comparison {
        Some(id) => id.clone(),
        None => read(ctx, &given.collection, given.source.as_deref()).await?,
    };
    let listed = spec::listed(ctx, &id).map_err(said)?;
    if listed.collection != given.collection {
        return Err("that comparison is of another collection".into());
    }
    let outward = Outward::new(ctx).await.map_err(said)?;
    let mut told = json!({
        "comparison": id,
        "source": outward.text(&listed.source),
        "unchanged": listed.unchanged,
        "serversChanged": listed.servers_changed,
        "changes": counts(&listed.changes),
    });
    if let Some(number) = given.item {
        let preview = spec::preview_of(ctx, &id, number).map_err(said)?;
        let text = format!("before:\n{}\nafter:\n{}", preview.before, preview.after);
        return Ok(Reply::Fenced(told, text));
    }
    let from: usize = match &given.cursor {
        Some(text) => text.parse().map_err(|_| "that cursor is not from here")?,
        None => 0,
    };
    let mut lines = String::new();
    let mut next = from;
    for change in listed.changes.iter().skip(from) {
        let line = line(change).to_string();
        if !lines.is_empty() && lines.len() + line.len() > ROOM {
            break;
        }
        lines.push_str(&line);
        lines.push('\n');
        next += 1;
    }
    if next < listed.changes.len() {
        told["cursor"] = json!(next.to_string());
    }
    Ok(Reply::Fenced(told, lines))
}

/// Reads the specification and compares, asking before anything is downloaded.
async fn read(ctx: &Ctx, collection: &str, source: Option<&str>) -> Result<String, String> {
    let (text, address) = spec::source_for_agent(ctx, collection, source)
        .await
        .map_err(said)?;
    if let Some(url) = address {
        download_allowed(ctx, collection, &url).await?;
    }
    let params = SpecCompareParams {
        collection: collection.to_owned(),
        source: Some(text),
        matches: None,
        allow: None,
    };
    // Agreed to for this agent only: the app still asks its user about a host they never chose.
    let found = spec::compare_with(ctx, params, true, false)
        .await
        .map_err(said)?;
    Ok(found.id)
}

/// A download is a GET like any other send.
async fn download_allowed(ctx: &Ctx, collection: &str, url: &url::Url) -> Result<(), String> {
    let ceiling = &ctx.agent.as_ref().ok_or("no agent")?.ceiling;
    let host = url.host_str().unwrap_or_default();
    if !ceiling.lets_host(host) || !ceiling.lets_method("GET") {
        return Err(format!(
            "Not allowed: the workspace file does not let agents download from {host}."
        ));
    }
    let origin = url.origin().ascii_serialization();
    let known = known_origins(ctx).map_err(said)?.contains(&origin);
    let name = name_of(ctx, collection).await?;
    let outward = Outward::new(ctx).await.map_err(said)?;
    let shown = outward.server(url.as_str());
    let deed = Deed::Send { safe: true, known };
    permit(ctx, deed, &format!("send GET {origin}"), || {
        AgentAction::Send {
            request: format!("Specification of {name}"),
            method: "GET".into(),
            url: shown,
            environment: None,
            secrets: vec![],
            new_pairs: vec![],
        }
    })
    .await?;
    record_consent(ctx, &origin, &[])?;
    match &ctx.agent.as_ref().ok_or("no agent")?.allowance {
        Some(allowance) => allowance.take(1),
        None => Ok(()),
    }
}

async fn name_of(ctx: &Ctx, id: &str) -> Result<String, String> {
    let id = id.to_owned();
    ctx.files(move |files| Ok(files.get(&id)?.doc.name().to_owned()))
        .await
        .map_err(said)
}

fn counts(changes: &[SpecChange]) -> Value {
    let of = |kind| changes.iter().filter(|one| one.kind == kind).count();
    json!({
        "update": of(SpecChangeKind::Update),
        "decision": of(SpecChangeKind::Decision),
        "new": of(SpecChangeKind::New),
        "gone": of(SpecChangeKind::Gone),
        "match": of(SpecChangeKind::Match),
    })
}

fn cut(text: &str) -> String {
    match text.char_indices().nth(VALUE) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_owned(),
    }
}

/// One change on a line, short. `item` shows the whole request.
fn line(change: &SpecChange) -> Value {
    let mut told = json!({
        "n": change.n,
        "kind": change.kind,
        "method": change.method,
        "name": cut(&change.name),
        "operation": cut(&change.at),
    });
    if !change.id.is_empty() {
        told["id"] = json!(change.id);
    }
    if change.sample {
        told["sampleOnly"] = json!(true);
    }
    if !change.folders.is_empty() {
        told["folder"] = json!(cut(&change.folders.join("/")));
    }
    let parts: Vec<Value> = change
        .parts
        .iter()
        .take(PARTS)
        .map(|part| {
            json!({
                "area": part.area,
                "name": cut(&part.name),
                "what": part.what,
                "now": part.mine.as_deref().map(cut),
                "spec": part.theirs.as_deref().map(cut),
            })
        })
        .collect();
    if change.parts.len() > PARTS {
        told["moreParts"] = json!(change.parts.len() - PARTS);
    }
    if !parts.is_empty() {
        told["parts"] = json!(parts);
    }
    told
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ApplySpec {
    comparison: String,
    changes: Option<Vec<u32>>,
    #[serde(default)]
    keep: Vec<u32>,
}

/// What to take and what to keep. Left out, everything that needs no decision is taken.
fn chosen(listed: &[SpecChange], given: &ApplySpec) -> Result<(Vec<u32>, Vec<u32>), String> {
    let kind = |number: u32| {
        let found = listed.iter().find(|one| one.n == number);
        found
            .map(|one| one.kind)
            .ok_or_else(|| format!("there is no change {number}"))
    };
    for number in &given.keep {
        if kind(*number)? != SpecChangeKind::Decision {
            return Err(format!("only a decision can be kept, not change {number}"));
        }
    }
    let take = match &given.changes {
        Some(numbers) => {
            for number in numbers {
                let applies = matches!(
                    kind(*number)?,
                    SpecChangeKind::Update | SpecChangeKind::Decision | SpecChangeKind::New
                );
                if !applies {
                    return Err(format!("change {number} cannot be applied"));
                }
                if given.keep.contains(number) {
                    return Err(format!("change {number} cannot be both taken and kept"));
                }
            }
            numbers.clone()
        }
        None => listed
            .iter()
            .filter(|one| matches!(one.kind, SpecChangeKind::Update | SpecChangeKind::New))
            .map(|one| one.n)
            .collect(),
    };
    Ok((take, given.keep.clone()))
}

/// What waits for the user after this: the agent tells them, and settles none of it itself.
fn left_open(listed: &[SpecChange], take: &[u32], keep: &[u32]) -> Vec<Value> {
    listed
        .iter()
        .filter(|one| matches!(one.kind, SpecChangeKind::Decision | SpecChangeKind::Match))
        .filter(|one| !take.contains(&one.n) && !keep.contains(&one.n))
        .map(|one| json!({ "n": one.n, "kind": one.kind }))
        .collect()
}

pub(super) async fn apply_spec(ctx: &Ctx, given: ApplySpec) -> Result<Reply, String> {
    let listed = spec::listed(ctx, &given.comparison).map_err(said)?;
    let (take, keep) = chosen(&listed.changes, &given)?;
    if take.is_empty() && keep.is_empty() {
        return Err("there is nothing to apply".into());
    }
    let left = left_open(&listed.changes, &take, &keep);
    let prepared = spec::prepare(ctx, &given.comparison, |_| Choices {
        take: take.into_iter().collect(),
        keep: keep.into_iter().collect(),
        ..Choices::default()
    })
    .map_err(said)?;
    let mut order = prepared.order;
    order.kind = ChangeKind::Agent;
    let plans: Vec<Planned> = order
        .comparison
        .updates
        .iter()
        .filter_map(|(id, after)| {
            Some(Planned {
                id: id.clone(),
                before: prepared.before.get(id)?.clone(),
                after: Doc::Request(Box::new(after.clone())),
                revision: order.revisions.get(id)?.clone(),
            })
        })
        .collect();
    let adds: Vec<Tree> = order
        .comparison
        .adds
        .iter()
        .map(|one| one.tree.clone())
        .collect();
    ask(ctx, &order.collection, &plans, &adds).await?;
    for one in &plans {
        let changed = Changed {
            id: &one.id,
            old: Some(&one.before),
            new: &one.after,
        };
        note_agent_scripts(ctx, &changed).map_err(said)?;
    }
    for one in &adds {
        let changed = Changed {
            id: &one.id,
            old: None,
            new: &one.doc,
        };
        note_agent_scripts(ctx, &changed).map_err(said)?;
    }
    let collection = order.collection.clone();
    let before = doc_of(ctx, &collection).await?;
    let written = spec::write_prepared(ctx, order).await.map_err(said)?;
    journal(ctx, &written.done, &collection, before).await?;
    Ok(Reply::Data(json!({
        "updated": written.updated,
        "added": written.added,
        "changedSinceCompared": written.stale,
        "stillOpen": left,
        "next": "undo takes this back. compare_spec again shows what is left.",
    })))
}

async fn ask(ctx: &Ctx, collection: &str, plans: &[Planned], adds: &[Tree]) -> Result<(), String> {
    let moves = sensitive_moves(ctx, plans).await?;
    let outward = Outward::new(ctx).await.map_err(said)?;
    let mut changes = vec![];
    for one in plans {
        let (before, after) = (Some(&one.before), Some(&one.after));
        let change = change_of(&outward, AgentWhat::Changed, before, after)?;
        // Some only move the record of what was compared, which no question needs.
        if change.before != change.after {
            changes.push(change);
        }
    }
    for one in adds {
        let change = change_of(&outward, AgentWhat::Created, None, Some(&one.doc))?;
        changes.push(change);
    }
    if changes.is_empty() {
        let doc = doc_of(ctx, collection).await?;
        changes.push(change_of(
            &outward,
            AgentWhat::Changed,
            Some(&doc),
            Some(&doc),
        )?);
    }
    permit_change(ctx, moves, changes).await
}

async fn doc_of(ctx: &Ctx, id: &str) -> Result<Doc, String> {
    let id = id.to_owned();
    ctx.files(move |files| Ok(files.get(&id)?.doc.as_ref().clone()))
        .await
        .map_err(said)
}

fn journalled(ctx: &Ctx, kind: &str, item: &str, name: &str, detail: &Value) -> Result<(), String> {
    let step = Step::begin(ctx, kind, item, name, detail).map_err(said)?;
    step.done(ctx, item, detail).map_err(said)
}

/// The lines `undo` reads: one for what was added, one for each item changed.
async fn journal(
    ctx: &Ctx,
    done: &spec::Done,
    collection: &str,
    before: Doc,
) -> Result<(), String> {
    let added: Vec<String> = done.added.iter().map(|one| one.0.clone()).collect();
    let made = done.folders.clone();
    let new: Vec<String> = made.iter().chain(&added).cloned().collect();
    let (roots, docs) = ctx
        .files(move |files| {
            // What sits in a new folder goes with it.
            let roots: Vec<String> = new
                .iter()
                .filter(|id| {
                    let parent = files.get(id).ok().and_then(|entry| entry.parent.clone());
                    !parent.is_some_and(|parent| made.contains(&parent))
                })
                .cloned()
                .collect();
            let mut docs = vec![];
            for id in &roots {
                files
                    .tree(id)?
                    .visit(&mut |one| docs.push(json!({ "id": one.id, "doc": one.doc.as_ref() })));
            }
            Ok((roots, docs))
        })
        .await
        .map_err(said)?;
    if let Some(first) = roots.first() {
        let name = name_of(ctx, first).await?;
        let detail = json!({ "ids": roots, "docs": docs });
        journalled(ctx, "create", first, &name, &detail)?;
    }
    for (id, before, after) in &done.changed {
        let detail = json!({ "before": before.as_ref(), "after": after.as_ref() });
        journalled(ctx, "edit", id, after.name(), &detail)?;
    }
    let after = doc_of(ctx, collection).await?;
    if after != before {
        let detail = json!({ "before": before, "after": after });
        journalled(ctx, "edit", collection, after.name(), &detail)?;
    }
    touch(ctx, &added).map_err(said)
}
