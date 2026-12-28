//! Looks inside a store: test, browse, drop held values, and what the machine has.

use s1post_keystore::locate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Desk, desk, manage::KeystoreId, signin::failed};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("keystore.check", check),
        Route::new("keystore.browse", browse),
        Route::new("keystore.forget", forget),
        Route::new("keystore.tools", tools),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeystoreReach {
    signed_in: bool,
    detail: String,
}

async fn check(ctx: Ctx, params: KeystoreId) -> Result<KeystoreReach, ApiError> {
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.id)?;
    let desk = Desk::new(&ctx, key);
    let reach = ctx.app.keeper()?.check(&store, &desk).await;
    let stores = ctx.app.keystores();
    stores.note(
        &store.id,
        reach.as_ref().err().map(|trouble| &*trouble.message),
    );
    ctx.app.vault_changed();
    let reach = reach.map_err(|trouble| failed(&store.id, trouble))?;
    Ok(KeystoreReach {
        signed_in: reach.signed_in,
        detail: reach.detail,
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct BrowseKeystore {
    id: String,
    /// The place being viewed, empty for the root.
    at: String,
    after: Option<String>,
    query: Option<String>,
}

#[derive(Serialize, TS)]
struct KeystoreEntry {
    name: String,
    place: String,
    folder: bool,
    /// Name of the vault item taken from exactly this place.
    linked: Option<String>,
}

#[derive(Serialize, TS)]
struct KeystorePage {
    entries: Vec<KeystoreEntry>,
    next: Option<String>,
}

async fn browse(ctx: Ctx, params: BrowseKeystore) -> Result<KeystorePage, ApiError> {
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.id)?;
    let desk = Desk::new(&ctx, key);
    let query = params.query.unwrap_or_default();
    let page = ctx
        .app
        .keeper()?
        .browse(&store, &params.at, params.after.as_deref(), &query, &desk)
        .await
        .map_err(|trouble| failed(&store.id, trouble))?;
    let items = ctx.db().vault_items()?;
    // A secret with one field lets the item point at the whole secret without a field name.
    let is_only_field = page.entries.len() == 1 && page.next.is_none() && query.trim().is_empty();
    let linked = |place: &str| {
        items
            .iter()
            .find(|item| {
                item.link
                    .as_ref()
                    .is_some_and(|link| link.store == store.id && link.place == place)
            })
            .map(|item| item.name.clone())
    };
    Ok(KeystorePage {
        entries: page
            .entries
            .into_iter()
            .map(|entry| KeystoreEntry {
                linked: linked(&entry.place)
                    .or_else(|| is_only_field.then(|| linked(&params.at)).flatten()),
                name: entry.name,
                place: entry.place,
                folder: entry.folder,
            })
            .collect(),
        next: page.next,
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ForgetValues {
    /// Missing means every store.
    id: Option<String>,
}

/// Drops the held value so it is fetched again.
async fn forget(ctx: Ctx, params: ForgetValues) -> Result<(), ApiError> {
    let stores = ctx.app.keystores();
    stores.forget(params.id.as_deref());
    if let Some(id) = &params.id {
        stores.note(id, None);
    }
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeystoreTools {
    /// Programs found on the machine.
    found: Vec<String>,
    /// There is the `~/.vault-token` of the `vault` command.
    vault_token_file: bool,
    aws_profiles: Vec<KeystoreAwsProfile>,
    /// `false` when this build is not allowed to run programs.
    programs: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeystoreAwsProfile {
    name: String,
    needs_login: bool,
    problem: Option<String>,
}

const TOOLS: [&str; 6] = ["op", "security", "pass", "doppler", "infisical", "bws"];

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct LookForTools {
    /// Ask the shell again, since the user may have just installed something. Asking can take
    /// seconds.
    again: Option<bool>,
}

async fn tools(ctx: Ctx, params: LookForTools) -> Result<KeystoreTools, ApiError> {
    ctx.blocking(move |ctx| {
        let programs = !matches!(ctx.app.shell(), crate::Shell::Off);
        let path = match programs {
            true => ctx.app.program_path(params.again.unwrap_or(false)),
            false => vec![],
        };
        let found = TOOLS.iter().filter(|name| locate(name, &path).is_some());
        let token = ctx.app.home().map(|(home, _)| home.join(".vault-token"));
        let profiles = ctx
            .app
            .aws()
            .and_then(|dir| s1post_auth::list_aws_profiles(&dir).ok())
            .unwrap_or_default();
        Ok(KeystoreTools {
            found: found.map(|name| (*name).to_owned()).collect(),
            vault_token_file: token.is_some_and(|file| file.is_file()),
            aws_profiles: profiles
                .into_iter()
                .map(|one| KeystoreAwsProfile {
                    name: one.name,
                    needs_login: one.needs_login,
                    problem: one.problem,
                })
                .collect(),
            programs,
        })
    })
    .await
}
