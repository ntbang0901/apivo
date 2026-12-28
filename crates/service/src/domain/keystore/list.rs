//! Connections, with the state known without network.

use s1post_keystore::{Config, Settings, Status, Step};
use serde::Serialize;
use ts_rs::TS;

use super::{Desk, desk};
use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("keystore.list", list)]
}

#[derive(Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum KeystoreState {
    Ready {
        /// Session expiry, Unix milliseconds.
        #[ts(type = "number | null")]
        until: Option<i64>,
    },
    SignedOut,
    NoCredentials,
    SigningIn,
    Failed {
        reason: String,
        #[ts(type = "number")]
        at: i64,
    },
    /// The vault is locked, so unknown.
    Locked,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeystoreView {
    id: String,
    name: String,
    config: Config,
    remember: bool,
    /// Names of the sign-in keys filled in. Their values never leave Rust.
    filled: Vec<String>,
    state: KeystoreState,
    /// How to sign in, when there is something to sign in to.
    step: Option<Step>,
    /// Holds a session, so can sign out.
    signed_in: bool,
    /// Vault items taken from this store.
    items: u32,
}

#[derive(Default, Serialize, TS)]
struct KeystoreList {
    stores: Vec<KeystoreView>,
    /// Names of stores created by a newer app that this one cannot read.
    unreadable: Vec<String>,
}

async fn list(ctx: Ctx, _: Nothing) -> Result<KeystoreList, ApiError> {
    let rows = ctx.db().vault_stores()?;
    if rows.is_empty() {
        return Ok(KeystoreList::default());
    }
    let key = ctx.app.vault_key().await?;
    let items = ctx.db().vault_items()?;
    let keeper = ctx.app.keeper()?;
    ctx.blocking(move |ctx| {
        let mut all = KeystoreList::default();
        for row in rows {
            let Ok(Settings { remember, config }) = desk::saved(&row) else {
                all.unreadable.push(row.name);
                continue;
            };
            let used = items
                .iter()
                .filter(|item| item.link.as_ref().is_some_and(|link| link.store == row.id))
                .count();
            let mut view = KeystoreView {
                id: row.id.clone(),
                name: row.name.clone(),
                config,
                remember,
                filled: vec![],
                state: KeystoreState::Locked,
                step: None,
                signed_in: false,
                items: u32::try_from(used).unwrap_or(u32::MAX),
            };
            if let Some(key) = &key {
                let store = desk::store(&ctx.app, key, &row)?;
                let desk = Desk::new(ctx, key.clone());
                view.filled = store.credentials.0.keys().cloned().collect();
                view.step = keeper.step(&store);
                view.signed_in = keeper.has_session(&store, &desk);
                let stores = ctx.app.keystores();
                view.state = if stores.flows.is_running(&row.id) {
                    KeystoreState::SigningIn
                } else if let Some((reason, at)) = stores.failure(&row.id) {
                    KeystoreState::Failed { reason, at }
                } else {
                    match keeper.status(&store, &desk) {
                        Status::Ready { until } => KeystoreState::Ready { until },
                        Status::SignedOut => KeystoreState::SignedOut,
                        Status::NoCredentials => KeystoreState::NoCredentials,
                    }
                };
            }
            all.stores.push(view);
        }
        Ok(all)
    })
    .await
}
