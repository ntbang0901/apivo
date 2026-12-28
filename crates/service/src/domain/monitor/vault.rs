//! Lets a monitor run with the vault locked: copies exactly the items the user chose into a place
//! encrypted with the app key. Allowed hosts and whether an item is enabled are always read from
//! the original.

use s1post_local::{DbError, Key, SecretInfo, VaultItem, vault_name};
use serde::Deserialize;
use ts_rs::TS;

use super::{copy_owner, run::MonitorId};
use crate::{ApiError, App, ErrorCode, ctx::Ctx};

/// `None` when copying was not allowed, or the value changed since.
pub(crate) fn copied(
    ctx: &Ctx,
    workspace: &str,
    monitor: &str,
    item: &VaultItem,
) -> Result<Option<String>, ApiError> {
    let db = ctx.db();
    let owner = copy_owner(workspace, monitor);
    let rows = db.secrets(&owner)?;
    let Some(row) = rows.into_iter().find(|row| row.name == item.id) else {
        return Ok(None);
    };
    if db.vault_mark(&item.id)?.as_deref() != Some(row.info.note.as_str()) {
        return Ok(None);
    }
    Ok(db.secret(ctx.app.key()?, &owner, &item.id)?)
}

fn put_copy(app: &App, vault: &Key, owner: &str, item: &str) -> Result<(), ApiError> {
    let db = app.db();
    let (Some(mark), Some(value)) = (db.vault_mark(item)?, db.vault_value(vault, item)?) else {
        return Ok(());
    };
    let info = SecretInfo {
        note: mark,
        ..SecretInfo::default()
    };
    Ok(db.put_secret(app.key()?, owner, item, &value, &info)?)
}

/// When the vault opens or a value changes, the copies catch up.
pub(crate) fn refresh(app: &App, vault: &Key) -> Result<(), DbError> {
    let db = app.db();
    for (owner, item) in db.monitor_copies()? {
        // A broken copy must not stop opening the vault; the monitor reports it is blocked.
        if db.vault_mark(&item)?.is_some() {
            let _ = put_copy(app, vault, &owner, &item);
        }
    }
    Ok(())
}

/// Drops every copy of an item.
pub(crate) fn drop_copies(app: &App, item: &str) -> Result<(), DbError> {
    let db = app.db();
    for (owner, copied) in db.monitor_copies()? {
        if copied == item {
            db.remove_secret(&owner, item)?;
        }
    }
    Ok(())
}

/// Names of items copied for this monitor.
pub(super) fn names(ctx: &Ctx, monitor: &str) -> Result<Vec<String>, ApiError> {
    let db = ctx.db();
    let copies = db.secrets(&copy_owner(&ctx.space()?.id, monitor))?;
    let items = db.vault_items()?;
    Ok(items
        .into_iter()
        .filter(|item| copies.iter().any(|copy| copy.name == item.id))
        .map(|item| item.name)
        .collect())
}

#[derive(Deserialize, TS)]
pub(super) struct AllowVault {
    id: String,
    /// Exactly the items copied, replacing the earlier permission.
    names: Vec<String>,
}

pub(super) async fn allow(ctx: Ctx, params: AllowVault) -> Result<(), ApiError> {
    let AllowVault { id, names } = params;
    let key = ctx.app.vault_key().await?.ok_or_else(|| {
        ApiError::new(
            ErrorCode::VaultLocked,
            "the vault is locked. Unlock it and try again",
        )
    })?;
    let monitor = id.clone();
    ctx.files(move |files| files.monitor(&monitor).map(drop))
        .await?;
    ctx.blocking(move |ctx| {
        let db = ctx.db();
        let mut items = vec![];
        for name in &names {
            let item = db.vault_item(&vault_name(name))?;
            let item = item.filter(|item| item.has_value).ok_or_else(|| {
                ApiError::refused(format!("the vault has no value for item \"{name}\""))
            })?;
            if item.link.is_some() {
                return Err(ApiError::refused(format!(
                    "\"{name}\" comes from an external store, so a monitor can't keep a copy of it. The value is fetched on each run, which needs the vault unlocked or without a password"
                )));
            }
            items.push(item.id);
        }
        let owner = copy_owner(&ctx.space()?.id, &id);
        db.remove_secrets(&owner)?;
        for item in items {
            put_copy(&ctx.app, &key, &owner, &item)?;
        }
        Ok(())
    })
    .await
}

pub(super) async fn forget(ctx: Ctx, params: MonitorId) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| {
        let owner = copy_owner(&ctx.space()?.id, &params.id);
        Ok(ctx.db().remove_secrets(&owner)?)
    })
    .await
}
