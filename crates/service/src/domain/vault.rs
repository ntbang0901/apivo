//! The vault shared by all workspaces on this machine.
//!
//! Values leave it only three ways: the user reveals or copies, the engine puts them in a request,
//! or an allowed script.

mod access;
mod grants;
mod items;
mod lock;
mod transfer;
mod usage;

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, App, AppEvent, ctx::Ctx, domain::monitor, route::Route};
pub(crate) use access::{QuietVault, RunVault, VaultReplies, scripts_in};
pub(crate) use grants::{Owner, edited_scripts, follow_edit};
pub(crate) use items::{VaultItemView, check_name, clean_domains};
use lock::Open;
pub(crate) use usage::{builds_names, collect as items_named_in};

/// The error when a request needs a locked vault starts with this.
pub(crate) const LOCKED: &str = "the vault is locked";

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = lock::routes();
    routes.extend(items::routes());
    routes.extend(grants::routes());
    routes.extend(usage::routes());
    routes.extend(transfer::routes());
    routes.push(Route::new("vault.showInConsole", show_in_console));
    routes
}

/// The part of the vault living with the app, not on disk.
#[derive(Default)]
pub(crate) struct Vaults {
    open: Mutex<Option<Open>>,
    /// The user turned console masking off temporarily. Reopening the app masks again.
    in_console: AtomicBool,
}

impl Vaults {
    pub fn is_shown_in_console(&self) -> bool {
        self.in_console.load(Ordering::Relaxed)
    }
}

impl App {
    pub(in crate::domain) fn vault_changed(&self) {
        // Every value change happens with the vault open, so monitor copies catch up here. A broken
        // copy must not stop the work: the monitor reports it is blocked.
        if let Some(key) = self.open_vault_key() {
            let _ = monitor::vault::refresh(self, &key);
        }
        self.emit(None, AppEvent::VaultChanged);
    }
}

#[derive(Deserialize, TS)]
struct ShowInConsole {
    on: bool,
}

async fn show_in_console(ctx: Ctx, params: ShowInConsole) -> Result<(), ApiError> {
    ctx.app
        .vault()
        .in_console
        .store(params.on, Ordering::Relaxed);
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct VaultSettings {
    /// Minutes of no use before auto-lock, 0 never. Only meaningful with a password.
    pub lock_after_min: u32,
    pub lock_on_sleep: bool,
    pub scripts: VaultScripts,
    /// Minutes to keep external store values in memory, at most 60. 0 fetches per request.
    pub store_cache_min: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum VaultScripts {
    /// Ask per collection.
    Ask,
    Never,
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            lock_after_min: 15,
            lock_on_sleep: true,
            scripts: VaultScripts::Ask,
            store_cache_min: 60,
        }
    }
}
