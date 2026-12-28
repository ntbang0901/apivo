//! Which collections may let scripts use the vault without asking.

use s1post_store::Scripts;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("vault.grants", list),
        Route::new("vault.revoke", revoke),
    ]
}

/// An allowed place: a collection, or a request outside any collection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Owner {
    pub id: String,
    pub name: String,
    /// The request is in no collection.
    pub single: bool,
}

/// The user just edited a script in the app. If the old one was allowed or there was none, the new
/// one is too, so editing does not ask again. Scripts changed outside do not come through here.
pub(crate) fn follow_edit(
    ctx: &Ctx,
    owner: &str,
    old: Option<&Scripts>,
    new: &Scripts,
) -> Result<(), ApiError> {
    let space = &ctx.space()?.id;
    let db = ctx.db();
    let edited = edited_scripts(old, new);
    if edited.is_empty() || !db.has_vault_grant(space, owner)? {
        return Ok(());
    }
    for (old, new) in edited {
        let trusted = match old {
            Some(old) => db.allows_vault_script(space, owner, old)?,
            None => true,
        };
        if trusted {
            db.learn_vault_script(space, owner, new)?;
        }
    }
    Ok(())
}

/// Scripts the user just changed, each with its previous text if non-empty.
pub(crate) fn edited_scripts<'a>(
    old: Option<&'a Scripts>,
    new: &'a Scripts,
) -> Vec<(Option<&'a String>, &'a String)> {
    let pairs = [
        (old.map(|old| &old.before_request), &new.before_request),
        (old.map(|old| &old.after_response), &new.after_response),
    ];
    pairs
        .into_iter()
        .filter(|(old, new)| !new.trim().is_empty() && old.is_none_or(|old| old != *new))
        .map(|(old, new)| (old.filter(|old| !old.trim().is_empty()), new))
        .collect()
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VaultGrantView {
    workspace: String,
    /// `null` when the app no longer knows that workspace.
    workspace_name: Option<String>,
    owner: String,
    name: String,
    at: i64,
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<VaultGrantView>, ApiError> {
    let known = ctx.db().workspaces()?;
    let grants = ctx.db().vault_grants()?.into_iter();
    Ok(grants
        .map(|grant| VaultGrantView {
            workspace_name: known
                .iter()
                .find(|row| row.id == grant.workspace)
                .map(|row| row.name.clone()),
            workspace: grant.workspace,
            owner: grant.owner,
            name: grant.name,
            at: grant.at,
        })
        .collect())
}

#[derive(Deserialize, TS)]
struct RevokeGrant {
    workspace: String,
    owner: String,
}

async fn revoke(ctx: Ctx, params: RevokeGrant) -> Result<(), ApiError> {
    ctx.db().revoke_vault(&params.workspace, &params.owner)?;
    ctx.app.vault_changed();
    Ok(())
}
