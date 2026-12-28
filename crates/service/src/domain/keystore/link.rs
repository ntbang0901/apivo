//! Makes a vault item take its value from an external store.

use std::time::Duration;

use s1post_keystore::{Place, Store, Trouble, TroubleKind};
use s1post_local::{NewVaultItem, VaultChange, VaultLink, now, vault_name};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Desk, SIGN_IN_NEEDED, desk, signin::failed};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        monitor,
        vault::{VaultItemView, check_name, clean_domains},
    },
    route::Route,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("vault.link", link),
        Route::new("vault.linkMany", link_many),
        Route::new("vault.tryPlace", try_place),
    ]
}

/// Most items added in one batch.
const MOST: usize = 500;

/// The location read, written properly.
fn read(store: &Store, text: &str) -> Result<Place, ApiError> {
    Place::read(store.config.kind(), text).map_err(ApiError::invalid)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct LinkVaultItem {
    /// Missing adds a new item.
    id: Option<String>,
    name: String,
    store: String,
    place: String,
    domains: Option<Vec<String>>,
    note: Option<String>,
}

#[derive(Serialize, TS)]
struct LinkedVaultItem {
    id: String,
}

async fn link(ctx: Ctx, params: LinkVaultItem) -> Result<LinkedVaultItem, ApiError> {
    let name = vault_name(&params.name);
    check_name(&name)?;
    let domains = params.domains.as_deref().map(clean_domains).transpose()?;
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.store)?;
    let mut place = read(&store, &params.place)?;
    // Written so later sends need not ask again. If it cannot be asked yet, keep what the user
    // typed.
    let desk = Desk::new(&ctx, key.clone());
    if let Ok(full) = ctx.app.keeper()?.resolve(&store, &place, &desk).await {
        place = full;
    }
    let link = VaultLink {
        store: store.id.clone(),
        place: place.to_string(),
    };
    let id = match params.id {
        Some(id) => {
            let change = VaultChange {
                name: Some(name),
                note: params.note,
                domains,
                enabled: None,
            };
            // The host list must apply before the new value can be used.
            ctx.db().change_vault_item(&id, &change)?;
            // The old value is about to leave the vault, so a monitor's own copy must not stay.
            monitor::vault::drop_copies(&ctx.app, &id)?;
            ctx.db().set_vault_link(&id, &link)?;
            id
        }
        None => ctx.db().add_vault_item(
            &key,
            &NewVaultItem {
                name,
                value: None,
                note: params.note.unwrap_or_default(),
                domains: domains.unwrap_or_default(),
                enabled: true,
                link: Some(link),
            },
        )?,
    };
    ctx.app.vault_changed();
    Ok(LinkedVaultItem { id })
}

#[derive(Deserialize, TS)]
struct NewLink {
    name: String,
    place: String,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct LinkMany {
    store: String,
    items: Vec<NewLink>,
    /// Shared by every item.
    domains: Option<Vec<String>>,
}

async fn link_many(ctx: Ctx, params: LinkMany) -> Result<(), ApiError> {
    if params.items.len() > MOST {
        return Err(ApiError::invalid(format!(
            "at most {MOST} items can be added at a time"
        )));
    }
    let domains = clean_domains(&params.domains.unwrap_or_default())?;
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.store)?;
    let mut new = vec![];
    for item in params.items {
        let name = vault_name(&item.name);
        check_name(&name)?;
        new.push(NewVaultItem {
            name,
            value: None,
            note: String::new(),
            domains: domains.clone(),
            enabled: true,
            link: Some(VaultLink {
                store: store.id.clone(),
                place: read(&store, &item.place)?.to_string(),
            }),
        });
    }
    ctx.db().add_vault_links(&new)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Deserialize, TS)]
struct TryPlace {
    store: String,
    place: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct TriedPlace {
    /// Length of the value; the value is not returned. `null` while a field still has to be chosen.
    length: Option<u32>,
    /// Field names of the document here.
    fields: Vec<String>,
    /// The location in full form.
    place: String,
}

/// Value and field names come from one read, even when the user keeps nothing.
const JUST_READ: Duration = Duration::from_secs(5);

async fn try_place(ctx: Ctx, params: TryPlace) -> Result<TriedPlace, ApiError> {
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.store)?;
    let typed = read(&store, &params.place)?;
    let keeper = ctx.app.keeper()?;
    let desk = Desk::new(&ctx, key);
    let fail = |trouble| failed(&store.id, trouble);
    let place = keeper.resolve(&store, &typed, &desk).await.map_err(fail)?;
    // The user just pressed test, so fetch afresh.
    keeper.forget_place(&store.id, &place);
    let found = keeper.read(&store, &place, JUST_READ, &desk).await;
    let fields = match store.config.kind().takes_whole_line() {
        true => vec![],
        false => keeper
            .fields(&store, &place, JUST_READ, &desk)
            .await
            .unwrap_or_default(),
    };
    let length = match found {
        Ok(found) => Some(u32::try_from(found.value.chars().count()).unwrap_or(u32::MAX)),
        // A document with several fields is a question, not an error.
        Err(_) if place.field.is_none() && fields.len() > 1 => None,
        Err(trouble) => return Err(fail(trouble)),
    };
    ctx.app.keystores().note(&store.id, None);
    Ok(TriedPlace {
        length,
        fields,
        place: place.to_string(),
    })
}

/// Store name and last fetch of linked items in the vault list.
pub(crate) fn describe_links(ctx: &Ctx, items: &mut [VaultItemView]) -> Result<(), ApiError> {
    if items.iter().all(|item| item.store.is_none()) {
        return Ok(());
    }
    let stores = ctx.db().vault_stores()?;
    // With broken network settings (a certificate file gone) the list must still load.
    let keeper = ctx.app.keeper().ok();
    for item in items {
        let (Some(id), Some(place)) = (&item.store, &item.place) else {
            continue;
        };
        let Some(store) = stores.iter().find(|store| store.id == *id) else {
            continue;
        };
        item.store_name = Some(store.name.clone());
        // A store created by a newer app must not make the whole vault unreadable.
        item.fetched_at = desk::saved(store)
            .ok()
            .and_then(|saved| Place::read(saved.config.kind(), place).ok())
            .and_then(|place| keeper.as_ref()?.age(id, &place))
            .map(|age| now() - i64::try_from(age.as_millis()).unwrap_or(0));
    }
    Ok(())
}

/// The error of fetching a linked item when the user reveals or copies it.
pub(crate) fn link_error(store: &str, message: String) -> ApiError {
    let kind = match message.starts_with(SIGN_IN_NEEDED) {
        true => TroubleKind::SignIn,
        false => TroubleKind::Other,
    };
    failed(store, Trouble::new(kind, message))
}
