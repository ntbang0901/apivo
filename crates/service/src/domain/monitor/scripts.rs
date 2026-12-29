//! Scripts of a monitor that use the vault, and their "always allow" permission when there is no
//! dialog, for example on a command-line-only machine.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use apivo_model::{Collection, Event, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{OfMonitor, config, run::MonitorId, view::found};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        run::{Planned, StartRun, preview},
        vault::{VaultScripts, builds_names, items_named_in},
    },
};

#[derive(Serialize, TS)]
pub(super) struct VaultScript {
    /// Collection ID, or a standalone request ID: permission is granted per this place.
    pub owner: String,
    pub owner_name: String,
    /// Name of the collection, folder or request holding the script.
    pub place: String,
    /// Vault items the script mentions. Empty when names are built at run time.
    pub names: Vec<String>,
    /// The whole script, for the user to read before deciding.
    pub source: String,
    pub allowed: bool,
}

/// A script that will run, with where it lives.
pub(super) struct Written {
    pub place: String,
    pub source: String,
}

/// Every script running with the chosen requests.
pub(super) fn written_in(collection: &Collection, chosen: &HashSet<String>) -> Vec<Written> {
    fn written(place: &str, events: &[Event], found: &mut Vec<Written>) {
        let running = events.iter().filter(|event| !event.disabled);
        let sources = running.map(|event| &event.source);
        found.extend(
            sources
                .filter(|source| !source.trim().is_empty())
                .map(|source| Written {
                    place: place.to_owned(),
                    source: source.clone(),
                }),
        );
    }
    fn walk(nodes: &[Node], chosen: &HashSet<String>, found: &mut Vec<Written>) -> bool {
        let mut any = false;
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    if walk(&folder.nodes, chosen, found) {
                        written(&folder.name, &folder.events, found);
                        any = true;
                    }
                }
                Node::Item(item) => {
                    if item.id.as_ref().is_some_and(|id| chosen.contains(id)) {
                        written(&item.name, &item.events, found);
                        any = true;
                    }
                }
            }
        }
        any
    }
    let mut found = vec![];
    walk(&collection.nodes, chosen, &mut found);
    written(&collection.name, &collection.events, &mut found);
    found
}

/// Scripts reading or writing the vault in the parts of a run, each once per place.
pub(super) fn using_vault(ctx: &Ctx, planned: &[Planned]) -> Result<Vec<VaultScript>, ApiError> {
    let space = &ctx.space()?.id;
    let db = ctx.db();
    let mut seen = HashSet::new();
    let mut found = vec![];
    for part in planned {
        for Written { place, source } in written_in(&part.collection, &part.chosen) {
            let mut names = BTreeSet::new();
            items_named_in(&Value::String(source.clone()), &mut names);
            if names.is_empty() && !builds_names(&source) {
                continue;
            }
            if !seen.insert((part.owner.clone(), source.clone())) {
                continue;
            }
            found.push(VaultScript {
                owner: part.owner.clone(),
                owner_name: part.owner_name.clone(),
                place,
                names: names.into_iter().collect(),
                allowed: db.allows_vault_script(space, &part.owner, &source)?,
                source,
            });
        }
    }
    Ok(found)
}

async fn of_monitor(ctx: &Ctx, id: &str) -> Result<Vec<VaultScript>, ApiError> {
    let doc = found(ctx, id).await?.doc;
    let of = OfMonitor::new(id, ctx.app.settings(), &doc.send, false);
    let ctx = Ctx {
        monitor: Some(of.into()),
        agent: None,
        ..ctx.clone()
    };
    let config = config::config_of(&ctx, &doc, None).await?;
    let planned = preview(&ctx, StartRun::of_monitor(doc.targets.clone(), config)).await?;
    ctx.blocking(move |ctx| using_vault(ctx, &planned)).await
}

pub(super) async fn list(ctx: Ctx, params: MonitorId) -> Result<Vec<VaultScript>, ApiError> {
    of_monitor(&ctx, &params.id).await
}

#[derive(Deserialize, TS)]
pub(super) struct AllowScripts {
    id: String,
    /// Exactly the script text the user just read.
    sources: Vec<String>,
}

pub(super) async fn allow(ctx: Ctx, params: AllowScripts) -> Result<(), ApiError> {
    if ctx.app.settings().vault.scripts == VaultScripts::Never {
        return Err(ApiError::refused(
            "scripts are blocked from the vault in Settings > Vault",
        ));
    }
    let scripts = of_monitor(&ctx, &params.id).await?;
    let changed = |source: &String| !scripts.iter().any(|one| one.source == *source);
    if params.sources.iter().any(changed) {
        return Err(ApiError::refused(
            "the script changed since you reviewed it. Review it again, then allow it",
        ));
    }
    let mut places: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for one in scripts {
        if params.sources.contains(&one.source) {
            let place = places.entry(one.owner).or_insert((one.owner_name, vec![]));
            place.1.push(one.source);
        }
    }
    ctx.blocking(move |ctx| {
        let space = &ctx.space()?.id;
        let db = ctx.db();
        for (owner, (name, sources)) in places {
            // `grant_vault` replaces the whole permission, so a place that has one only gets the
            // script added.
            if db.has_vault_grant(space, &owner)? {
                for source in sources {
                    db.learn_vault_script(space, &owner, &source)?;
                }
            } else {
                db.grant_vault(space, &owner, &name, &sources)?;
            }
        }
        Ok(())
    })
    .await?;
    ctx.app.vault_changed();
    Ok(())
}
