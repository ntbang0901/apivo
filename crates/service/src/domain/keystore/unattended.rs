//! A scheduled run has nobody to sign in or approve, so know in advance which store would block it.

use s1post_keystore::Status;
use s1post_local::{Key, VaultItem, VaultLink};

use super::{Desk, desk};
use crate::{ApiError, ctx::Ctx};

/// Why an unattended run cannot fetch this item. `None` when nothing seems to block, though the
/// store may still refuse at run time. No network.
pub(crate) fn blocks_unattended(
    ctx: &Ctx,
    key: Option<&Key>,
    item: &VaultItem,
    link: &VaultLink,
) -> Result<Option<String>, ApiError> {
    let name = &item.name;
    let Some(row) = ctx.db().vault_store(&link.store)? else {
        return Ok(Some(format!(
            "\"{name}\" comes from an external store that was deleted. Point it to another store in the vault"
        )));
    };
    let Some(key) = key else {
        return Ok(Some(format!(
            "the vault is locked, so \"{name}\" can't be fetched from \"{}\". A monitor can't keep a copy of a value from an external store. Remove the vault password, or keep the app open with the vault unlocked",
            row.name
        )));
    };
    let store = desk::store(&ctx.app, key, &row)?;
    if store.config.asks_on_screen() {
        return Ok(Some(needs_screen(&store.name, name)));
    }
    let desk = Desk::new(ctx, key.clone());
    Ok(match ctx.app.keeper()?.status(&store, &desk) {
        Status::Ready { .. } => None,
        Status::SignedOut if store.remember => Some(signed_out(&store.name, name)),
        // That session only lives in the memory of the process that signed in.
        Status::SignedOut => Some(format!(
            "{}, with \"Remember the sign-in on this machine\" turned on",
            signed_out(&store.name, name)
        )),
        Status::NoCredentials => Some(format!(
            "external store \"{}\" has no credentials, so \"{name}\" can't be fetched. Fill them in under External stores in the vault",
            store.name
        )),
    })
}

pub(crate) fn signed_out(store: &str, item: &str) -> String {
    format!(
        "external store \"{store}\" is signed out, so \"{item}\" can't be fetched. Open the app and sign in to the store"
    )
}

pub(crate) fn needs_screen(store: &str, item: &str) -> String {
    format!(
        "\"{item}\" comes from \"{store}\", where 1Password asks for approval on screen. Switch the store to a service account so monitors can use it"
    )
}
