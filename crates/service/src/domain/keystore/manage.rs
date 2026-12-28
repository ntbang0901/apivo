//! Adds, changes and removes a connection.

use std::collections::BTreeMap;

use s1post_keystore::{Config, Credentials, Settings, check_line};
use s1post_local::{NewVaultStore, StoreSecret, VaultStore};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Desk, desk};
use crate::{ApiError, ErrorCode, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("keystore.add", add),
        Route::new("keystore.change", change),
        Route::new("keystore.remove", remove),
        Route::new("keystore.restore", restore),
    ]
}

/// Longer makes errors and tables hard to read.
const LONGEST_NAME: usize = 100;

fn check_name(name: &str) -> Result<(), ApiError> {
    if name.is_empty() {
        return Err(ApiError::invalid("the store needs a name"));
    }
    // Errors put the name in double quotes, and the UI finds it that way.
    if name.contains('"') || name.chars().any(char::is_control) {
        return Err(ApiError::invalid(
            "a store name cannot contain \" or line breaks",
        ));
    }
    if name.chars().count() > LONGEST_NAME {
        return Err(ApiError::invalid(format!(
            "a store name can be at most {LONGEST_NAME} characters"
        )));
    }
    Ok(())
}

fn check_config(ctx: &Ctx, config: &Config) -> Result<(), ApiError> {
    if config.runs_programs() && matches!(ctx.app.shell(), crate::Shell::Off) {
        return Err(ApiError::refused(
            "this build is not allowed to run programs on this machine, so this store type is not \
             available",
        ));
    }
    let missing = match config {
        Config::HashiCorp(vault) => vault.address.trim().is_empty().then_some("address"),
        Config::Command(command) => command.line.trim().is_empty().then_some("command"),
        Config::Aws(_) | Config::OnePassword(_) => None,
    };
    if let Some(what) = missing {
        return Err(ApiError::invalid(format!("the store's {what} is missing")));
    }
    if let Config::Command(command) = config {
        check_line(&command.line).map_err(|trouble| ApiError::invalid(trouble.message))?;
    }
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct AddKeystore {
    name: String,
    config: Config,
    credentials: Option<BTreeMap<String, String>>,
    remember: Option<bool>,
}

#[derive(Serialize, TS)]
struct AddedKeystore {
    id: String,
}

fn sealed(credentials: &Credentials) -> Result<Option<String>, ApiError> {
    Ok(match credentials.0.is_empty() {
        true => None,
        false => Some(serde_json::to_string(credentials)?),
    })
}

async fn add(ctx: Ctx, params: AddKeystore) -> Result<AddedKeystore, ApiError> {
    let name = params.name.trim().to_owned();
    check_name(&name)?;
    check_config(&ctx, &params.config)?;
    let mut credentials = Credentials(params.credentials.unwrap_or_default());
    credentials.0.retain(|_, value| !value.is_empty());
    let key = ctx.vault_key().await?;
    let kind = params.config.kind().name().to_owned();
    let saved = Settings {
        remember: params.remember.unwrap_or(true),
        config: params.config,
    };
    let new = NewVaultStore {
        name,
        kind,
        config: serde_json::to_string(&saved)?,
    };
    let id = ctx.db().add_vault_store(&new)?;
    if let Some(text) = sealed(&credentials)? {
        ctx.db()
            .set_store_secret(&key, &id, StoreSecret::Credentials, Some(&text))?;
    }
    ctx.app.vault_changed();
    Ok(AddedKeystore { id })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChangeKeystore {
    id: String,
    name: Option<String>,
    config: Option<Config>,
    /// Only keys being replaced. Empty text removes that key.
    credentials: Option<BTreeMap<String, String>>,
    remember: Option<bool>,
}

#[derive(Serialize, TS)]
struct ChangedKeystore {
    /// The old sign-in key was dropped because the connection points elsewhere.
    cleared: bool,
}

async fn change(ctx: Ctx, params: ChangeKeystore) -> Result<ChangedKeystore, ApiError> {
    let key = ctx.vault_key().await?;
    let row = found(&ctx, &params.id)?;
    let old = desk::store(&ctx.app, &key, &row)?;
    let name = params.name.map(|name| name.trim().to_owned());
    if let Some(name) = &name {
        check_name(name)?;
    }
    let config = params.config.unwrap_or_else(|| old.config.clone());
    if config.kind() != old.config.kind() {
        return Err(ApiError::invalid(
            "the store type cannot be changed. Connect a new store",
        ));
    }
    check_config(&ctx, &config)?;
    // Never send the old key to another server.
    let moved = config.destination() != old.config.destination();
    let mut credentials = match moved {
        true => Credentials::default(),
        false => old.credentials.clone(),
    };
    let typed = params.credentials.unwrap_or_default();
    let is_new_secret = !typed.is_empty();
    for (name, value) in typed {
        match value.is_empty() {
            true => credentials.0.remove(&name),
            false => credentials.0.insert(name, value),
        };
    }
    let cleared = moved && !old.credentials.0.is_empty();
    let saved = Settings {
        remember: params.remember.unwrap_or(old.remember),
        config,
    };
    let is_new_login =
        is_new_secret || saved.config != old.config || saved.remember != old.remember;
    ctx.db().change_vault_store(
        &row.id,
        name.as_deref(),
        Some(&serde_json::to_string(&saved)?),
    )?;
    ctx.db().set_store_secret(
        &key,
        &row.id,
        StoreSecret::Credentials,
        sealed(&credentials)?.as_deref(),
    )?;
    let stores = ctx.app.keystores();
    stores.note(&row.id, None);
    if is_new_login {
        stores.flows.stop(&row.id);
        ctx.app
            .keeper()?
            .sign_out(&old, &Desk::new(&ctx, key.clone()));
    } else {
        stores.forget(Some(&row.id));
    }
    ctx.app.vault_changed();
    Ok(ChangedKeystore { cleared })
}

fn found(ctx: &Ctx, id: &str) -> Result<VaultStore, ApiError> {
    ctx.db()
        .vault_store(id)?
        .ok_or_else(|| ApiError::new(ErrorCode::NotFound, "this store was deleted"))
}

#[derive(Deserialize, TS)]
pub(super) struct KeystoreId {
    pub id: String,
}

async fn remove(ctx: Ctx, params: KeystoreId) -> Result<(), ApiError> {
    ctx.vault_key().await?;
    ctx.db().remove_vault_store(&params.id)?;
    let stores = ctx.app.keystores();
    stores.flows.stop(&params.id);
    stores.forget(Some(&params.id));
    stores.note(&params.id, None);
    ctx.app.vault_changed();
    Ok(())
}

async fn restore(ctx: Ctx, params: KeystoreId) -> Result<(), ApiError> {
    ctx.db().restore_vault_store(&params.id)?;
    ctx.app.vault_changed();
    Ok(())
}
