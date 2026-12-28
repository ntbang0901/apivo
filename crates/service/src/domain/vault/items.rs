//! View, add, edit and delete vault items.

use s1post_local::{NewVaultItem, VaultChange, VaultItem, check_vault_name, vault_name};
use s1post_runner::HostRule;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::keystore::{self, describe_links},
    route::{Nothing, Route},
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("vault.list", list),
        Route::new("vault.add", add),
        Route::new("vault.change", change),
        Route::new("vault.setValue", set_value),
        Route::new("vault.reveal", reveal),
        Route::new("vault.remove", remove),
        Route::new("vault.restore", restore),
        Route::new("vault.allow", allow),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VaultItemView {
    id: String,
    name: String,
    note: String,
    /// Empty means any host.
    domains: Vec<String>,
    enabled: bool,
    has_value: bool,
    used_at: Option<i64>,
    updated_at: i64,
    /// ID of the external store the item takes its value from. `null` when it holds its own.
    pub(crate) store: Option<String>,
    /// Where in that store.
    pub(crate) place: Option<String>,
    /// `null` when the store was deleted.
    pub(crate) store_name: Option<String>,
    /// When the value held in memory was fetched, Unix milliseconds.
    #[ts(type = "number | null")]
    pub(crate) fetched_at: Option<i64>,
}

impl From<VaultItem> for VaultItemView {
    fn from(item: VaultItem) -> Self {
        let (store, place) = match item.link {
            Some(link) => (Some(link.store), Some(link.place)),
            None => (None, None),
        };
        Self {
            store,
            place,
            store_name: None,
            fetched_at: None,
            id: item.id,
            name: item.name,
            note: item.note,
            domains: item.domains,
            enabled: item.enabled,
            has_value: item.has_value,
            used_at: item.used_at,
            updated_at: item.updated_at,
        }
    }
}

/// Viewable even when locked, since no values are here.
async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<VaultItemView>, ApiError> {
    let items = ctx.db().vault_items()?.into_iter();
    let mut views: Vec<VaultItemView> = items.map(VaultItemView::from).collect();
    describe_links(&ctx, &mut views)?;
    Ok(views)
}

pub(crate) fn check_name(name: &str) -> Result<(), ApiError> {
    check_vault_name(name).map_err(ApiError::invalid)
}

/// The normal form of each line.
pub(crate) fn clean_domains(domains: &[String]) -> Result<Vec<String>, ApiError> {
    let rules = HostRule::list(domains).map_err(ApiError::invalid)?;
    Ok(rules.iter().map(HostRule::to_string).collect())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct AddVaultItem {
    name: String,
    /// Missing leaves it empty, to fill later.
    value: Option<String>,
    note: Option<String>,
    domains: Option<Vec<String>>,
}

#[derive(Serialize, TS)]
struct AddedVaultItem {
    id: String,
}

async fn add(ctx: Ctx, params: AddVaultItem) -> Result<AddedVaultItem, ApiError> {
    let name = vault_name(&params.name);
    check_name(&name)?;
    let new = NewVaultItem {
        name,
        value: params.value.filter(|value| !value.is_empty()),
        note: params.note.unwrap_or_default(),
        domains: clean_domains(&params.domains.unwrap_or_default())?,
        enabled: true,
        link: None,
    };
    let key = ctx.vault_key().await?;
    let id = ctx.db().add_vault_item(&key, &new)?;
    ctx.app.vault_changed();
    Ok(AddedVaultItem { id })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChangeVaultItem {
    id: String,
    name: Option<String>,
    note: Option<String>,
    domains: Option<Vec<String>>,
    enabled: Option<bool>,
}

async fn change(ctx: Ctx, params: ChangeVaultItem) -> Result<(), ApiError> {
    let name = params.name.as_deref().map(vault_name);
    if let Some(name) = &name {
        check_name(name)?;
    }
    let change = VaultChange {
        name,
        note: params.note,
        domains: params.domains.as_deref().map(clean_domains).transpose()?,
        enabled: params.enabled,
    };
    // No key is needed to write, but widening the host list while locked would make locking
    // meaningless.
    ctx.vault_key().await?;
    ctx.db().change_vault_item(&params.id, &change)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Deserialize, TS)]
struct SetVaultValue {
    id: String,
    value: String,
}

async fn set_value(ctx: Ctx, params: SetVaultValue) -> Result<(), ApiError> {
    let key = ctx.vault_key().await?;
    let value = Some(params.value.as_str()).filter(|value| !value.is_empty());
    ctx.db().set_vault_value(&key, &params.id, value)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Deserialize, TS)]
struct VaultItemId {
    id: String,
}

/// The real value, when the user reveals or copies. Linked items take it from the store.
async fn reveal(ctx: Ctx, params: VaultItemId) -> Result<Option<String>, ApiError> {
    let key = ctx.vault_key().await?;
    let items = ctx.db().vault_items()?;
    let item = items.into_iter().find(|item| item.id == params.id);
    if let Some(item) = &item
        && let Some(link) = &item.link
    {
        let secret = keystore::fetch(&ctx, &key, item, link, None).await;
        return match secret {
            Ok(secret) => Ok(Some(secret.value)),
            Err(message) => Err(keystore::link_error(&link.store, message)),
        };
    }
    Ok(ctx.db().vault_value(&key, &params.id)?)
}

#[derive(Deserialize, TS)]
struct VaultItemIds {
    ids: Vec<String>,
}

async fn remove(ctx: Ctx, params: VaultItemIds) -> Result<(), ApiError> {
    ctx.vault_key().await?;
    ctx.db().remove_vault_items(&params.ids)?;
    ctx.app.vault_changed();
    Ok(())
}

async fn restore(ctx: Ctx, params: VaultItemIds) -> Result<(), ApiError> {
    ctx.db().restore_vault_items(&params.ids)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Deserialize, TS)]
struct AllowHost {
    /// Vault item name.
    name: String,
    host: String,
}

/// Adds a host to an item's allowed list.
async fn allow(ctx: Ctx, params: AllowHost) -> Result<(), ApiError> {
    ctx.vault_key().await?;
    let item = ctx
        .db()
        .vault_item(&vault_name(&params.name))?
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "the vault no longer has an item \"{}\"",
                params.name
            ))
        })?;
    // An empty list already means any host. Adding one would restrict to it.
    if item.domains.is_empty() {
        return Ok(());
    }
    let mut domains = item.domains;
    domains.push(params.host);
    let change = VaultChange {
        domains: Some(clean_domains(&domains)?),
        ..VaultChange::default()
    };
    ctx.db().change_vault_item(&item.id, &change)?;
    ctx.app.vault_changed();
    Ok(())
}
