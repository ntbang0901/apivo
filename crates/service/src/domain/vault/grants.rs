//! Collection nào được script dùng két mà không phải hỏi.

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

/// Nơi được cho phép: một collection, hoặc một request không nằm trong collection nào.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Owner {
    pub id: String,
    pub name: String,
    /// Request không nằm trong collection nào.
    pub single: bool,
}

/// Người dùng vừa sửa script ngay trong app. Bản cũ đã được cho phép, hoặc chưa có gì, thì bản mới cũng
/// được, để không phải hỏi lại sau mỗi lần sửa. Script đổi từ bên ngoài không đi qua đây.
pub(crate) fn follow_edit(
    ctx: &Ctx,
    owner: &str,
    old: Option<&Scripts>,
    new: &Scripts,
) -> Result<(), ApiError> {
    let space = &ctx.space()?.id;
    let db = ctx.db();
    let pairs = [
        (old.map(|old| &old.before_request), &new.before_request),
        (old.map(|old| &old.after_response), &new.after_response),
    ];
    let edited = |(old, new): &(Option<&String>, &String)| {
        !new.trim().is_empty() && old.is_none_or(|old| old != *new)
    };
    let edited: Vec<_> = pairs.into_iter().filter(edited).collect();
    if edited.is_empty() || !db.has_vault_grant(space, owner)? {
        return Ok(());
    }
    for (old, new) in edited {
        let trusted = match old {
            Some(old) if !old.trim().is_empty() => db.allows_vault_script(space, owner, old)?,
            _ => true,
        };
        if trusted {
            db.learn_vault_script(space, owner, new)?;
        }
    }
    Ok(())
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VaultGrantView {
    workspace: String,
    /// `null` khi app không còn nhớ workspace đó.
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
