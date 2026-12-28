//! External secret stores from the command line: same vault, connections and sign-ins as the app.

use std::{env, path::PathBuf, sync::Arc, time::Duration};

use s1post_http::{Client, ClientConfig, ProxyConfig};
use s1post_keystore::{
    Credentials, Environment, Keeper, Place, Session, Sessions, Settings, Step, Store, Trouble,
    TroubleKind,
};
use s1post_local::{Db, Key, StoreSecret, VaultItem, VaultLink, VaultStore};

use crate::ask::{Answer, hidden};

/// One run reuses the values it has fetched.
pub const KEPT_FOR: Duration = Duration::from_secs(60 * 60);

/// For `secret link` and `secret check`, which have no network flags: the proxy comes from the environment as in `run`.
pub fn usual_network() -> ClientConfig {
    ClientConfig {
        proxy: ProxyConfig {
            from_environment: true,
            ..ProxyConfig::default()
        },
        ..ClientConfig::default()
    }
}

pub fn keeper(client: ClientConfig) -> Result<Keeper, String> {
    let client = Client::new(client).map_err(|error| error.to_string())?;
    let home = env::home_dir();
    let path = env::var_os("PATH").unwrap_or_default();
    let path: Vec<PathBuf> = env::split_paths(&path).collect();
    Ok(Keeper::new(Environment {
        client,
        aws: home.as_ref().map(|home| home.join(".aws")),
        home,
        search_path: Arc::new(move |_| path.clone()),
        processes: true,
    }))
}

/// The sign-in is kept in the vault, so the next run and the app can both use it.
pub struct Desk {
    pub db: Arc<Db>,
    pub key: Key,
}

impl Sessions for Desk {
    fn load(&self, store: &str) -> Option<Session> {
        let text = self.db.store_secret(&self.key, store, StoreSecret::Session);
        serde_json::from_str(&text.ok()??).ok()
    }

    fn save(&self, store: &str, session: Option<&Session>) {
        let text = session.and_then(|session| serde_json::to_string(session).ok());
        // If saving fails, sign in again next time.
        let _ = self
            .db
            .set_store_secret(&self.key, store, StoreSecret::Session, text.as_deref());
    }
}

pub fn settings(row: &VaultStore) -> Result<Settings, String> {
    serde_json::from_str(&row.config).map_err(|_| {
        format!(
            "store \"{}\" has a configuration this version of s1post cannot read",
            row.name
        )
    })
}

pub fn store(db: &Db, key: &Key, row: &VaultStore) -> Result<Store, String> {
    let Settings { remember, config } = settings(row)?;
    let sealed = db
        .store_secret(key, &row.id, StoreSecret::Credentials)
        .map_err(|error| error.to_string())?;
    let credentials = match sealed {
        Some(text) => serde_json::from_str(&text).map_err(|error| error.to_string())?,
        None => Credentials::default(),
    };
    Ok(Store {
        id: row.id.clone(),
        name: row.name.clone(),
        config,
        credentials,
        remember,
    })
}

/// The value of a linked item. The command line opens no browser, but asks for an MFA code in the terminal.
pub async fn fetch(
    keeper: &Keeper,
    desk: &Desk,
    item: &VaultItem,
    link: &VaultLink,
) -> Result<String, String> {
    let rows = desk.db.vault_stores().map_err(|error| error.to_string())?;
    let row = rows
        .iter()
        .find(|row| row.id == link.store)
        .ok_or_else(|| {
            format!(
                "item \"{}\" comes from a store that was removed. Open the app and move the item to another store",
                item.name
            )
        })?;
    let store = store(&desk.db, &desk.key, row)?;
    let failed = |trouble: Trouble| match trouble.kind {
        TroubleKind::SignIn | TroubleKind::Code => format!(
            "not signed in to store \"{}\", so item \"{}\" could not be fetched. Sign in once in the app, then run \
                 again",
            store.name, item.name
        ),
        _ => format!(
            "could not get the value from store \"{}\" for item \"{}\": {}",
            store.name, item.name, trouble.message
        ),
    };
    let place =
        Place::read(store.config.kind(), &link.place).map_err(|why| failed(Trouble::other(why)))?;
    match keeper.read(&store, &place, KEPT_FOR, desk).await {
        Ok(found) => Ok(found.value),
        Err(trouble)
            if trouble.kind == TroubleKind::Code && keeper.step(&store) == Some(Step::Code) =>
        {
            let prompt = format!("MFA code for store \"{}\": ", store.name);
            let Answer::Typed(code) = hidden(&prompt).await else {
                return Err(failed(trouble));
            };
            keeper.enter(&store, &code, desk).await.map_err(failed)?;
            let found = keeper.read(&store, &place, KEPT_FOR, desk).await;
            found.map(|found| found.value).map_err(failed)
        }
        Err(trouble) => Err(failed(trouble)),
    }
}
