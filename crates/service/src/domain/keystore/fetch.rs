//! Gets the value of a linked item at send time: asks to sign in when needed, remembers errors for
//! the run.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use s1post_keystore::{Place, Store, Trouble, TroubleKind};
use s1post_local::{Key, VaultItem, VaultLink};
use s1post_runner::VaultSecret;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as AsyncMutex;
use ts_rs::TS;

use super::{Desk, FETCH_FAILED, SIGN_IN_NEEDED, desk, needs_screen};
use crate::{
    ApiError, App,
    ctx::Ctx,
    domain::asks::{Answer, AskAbout, Replies, ask},
    space::lock,
};

/// Longest wait for the user to sign in.
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// A value kept longer than this and rejected by the target server may have changed in the store.
const STALE: Duration = Duration::from_secs(60);
/// Documents fetched in parallel before sending.
const AT_ONCE: usize = 8;

/// A value dropped from the cache because the server rejected the request carrying it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StaleSecret {
    /// Vault item name.
    pub name: String,
    /// How long it was kept, in milliseconds.
    #[ts(type = "number")]
    pub age: u64,
}

struct Used {
    item: String,
    store: String,
    place: Place,
    age: Duration,
}

/// Errors seen per document, so later requests do not wait again.
type Seen = Arc<AsyncMutex<Option<Trouble>>>;

/// The external store side of one send or run.
#[derive(Default)]
pub(crate) struct Outside {
    /// Code of the send or run, so console lines group correctly.
    pub send: OnceLock<String>,
    documents: Mutex<HashMap<(String, Place), Seen>>,
    /// Per connection: whether the user refused to sign in. Locked while asking so it asks once.
    asking: Mutex<HashMap<String, Arc<AsyncMutex<bool>>>>,
    used: Mutex<Vec<Used>>,
}

impl Outside {
    fn seen(&self, store: &str, place: &Place) -> Seen {
        lock(&self.documents)
            .entry((store.to_owned(), place.document_only()))
            .or_default()
            .clone()
    }

    fn asked(&self, store: &str) -> Arc<AsyncMutex<bool>> {
        lock(&self.asking)
            .entry(store.to_owned())
            .or_default()
            .clone()
    }

    /// The target server refused: drop old values this request used, to fetch again next time.
    pub fn drop_stale(&self, app: &App) -> Vec<StaleSecret> {
        let limit = app.keystores().stale_after.get().copied().unwrap_or(STALE);
        // Taken out: within one run a later rejection must not drop a value just fetched.
        let used = std::mem::take(&mut *lock(&self.used));
        let old = used.iter().filter(|used| used.age >= limit);
        let mut found: Vec<StaleSecret> = vec![];
        for used in old {
            if let Ok(keeper) = app.keeper() {
                keeper.forget_place(&used.store, &used.place);
            }
            if !found.iter().any(|one| one.name == used.item) {
                found.push(StaleSecret {
                    name: used.item.clone(),
                    age: u64::try_from(used.age.as_millis()).unwrap_or(u64::MAX),
                });
            }
        }
        found
    }
}

/// The sentence for the user when an item's value cannot be fetched.
fn refused(store: &str, item: &str, trouble: &Trouble) -> String {
    match trouble.kind {
        TroubleKind::SignIn | TroubleKind::Code => {
            // "not signed in" is already said.
            let why = match *trouble == Trouble::sign_in() {
                true => String::new(),
                false => format!(": {}", trouble.message),
            };
            format!(
                "{SIGN_IN_NEEDED}{store}\", needed for item \"{item}\"{why}. Sign in and send again"
            )
        }
        _ => format!(
            "{FETCH_FAILED}{store}\" for item \"{item}\": {}",
            trouble.message
        ),
    }
}

/// The connection and location of a linked item.
fn linked(app: &App, key: &Key, item: &str, link: &VaultLink) -> Result<(Store, Place), String> {
    let said = |error: ApiError| error.message;
    let row = app
        .db()
        .vault_store(&link.store)
        .map_err(|error| said(error.into()))?
        .ok_or_else(|| {
            format!("item \"{item}\" comes from a store that was deleted. Open the vault and point the item at another store")
        })?;
    let store = desk::store(app, key, &row).map_err(said)?;
    let place = Place::read(store.config.kind(), &link.place)
        .map_err(|why| refused(&store.name, item, &Trouble::other(why)))?;
    Ok((store, place))
}

/// The value of a linked item. `replies` remembers the send's answers; without it nobody is asked.
pub(crate) async fn fetch(
    ctx: &Ctx,
    key: &Key,
    item: &VaultItem,
    link: &VaultLink,
    replies: Option<&Replies>,
) -> Result<VaultSecret, String> {
    let app = &ctx.app;
    let (mut store, place) = linked(app, key, &item.name, link)?;
    if let Some(of) = ctx.monitor.as_ref().filter(|of| of.alone)
        && store.config.asks_on_screen()
    {
        let why = needs_screen(&store.name, &item.name);
        of.refuse(why.clone());
        return Err(why);
    }
    let keeper = app.keeper().map_err(|error| error.message)?;
    let outside = replies.map(|replies| replies.vault.outside.clone());
    let send = outside.as_ref().and_then(|outside| outside.send.get());
    let desk = Desk::new(ctx, key.clone())
        .grouped(send.map(String::as_str))
        .for_item(&item.name);
    let seen = outside
        .as_ref()
        .map(|outside| outside.seen(&store.id, &place));
    let mut seen = match &seen {
        Some(seen) => Some(seen.lock().await),
        None => None,
    };
    if let Some(trouble) = seen.as_ref().and_then(|seen| seen.as_ref()) {
        return Err(refused(&store.name, &item.name, trouble));
    }
    loop {
        let max_age = app.keystore_max_age();
        let read = keeper.read(&store, &place, max_age, &desk).await;
        let trouble = match read {
            Ok(found) => {
                app.keystores().note(&store.id, None);
                if let Some(outside) = &outside {
                    lock(&outside.used).push(Used {
                        item: item.name.clone(),
                        store: store.id.clone(),
                        place: place.clone(),
                        age: found.age,
                    });
                }
                return VaultSecret::new(&item.name, found.value, &item.domains);
            }
            Err(trouble) => trouble,
        };
        let needs_person = matches!(trouble.kind, TroubleKind::SignIn | TroubleKind::Code);
        if needs_person
            && let (Some(replies), Some(outside)) = (replies, &outside)
            && let Some(step) = keeper.step(&store)
        {
            let gate = outside.asked(&store.id);
            let mut was_refused = gate.lock().await;
            // Another place may have just signed in while we waited. Reread the connection, since
            // the pasted token is in the sign-in key.
            store = linked(app, key, &item.name, link)?.0;
            if keeper.read(&store, &place, max_age, &desk).await.is_ok() {
                continue;
            }
            if !*was_refused {
                let about = AskAbout::SignIn {
                    store: store.id.clone(),
                    store_name: store.name.clone(),
                    item: item.name.clone(),
                    step,
                };
                let asked = ask(ctx, replies, about);
                match tokio::time::timeout(PATIENCE, asked).await {
                    Ok(Answer::Once | Answer::Always) => {
                        store = linked(app, key, &item.name, link)?.0;
                        continue;
                    }
                    _ => *was_refused = true,
                }
            }
            // A refusal is remembered per connection; this document is retried next time.
            return Err(refused(&store.name, &item.name, &trouble));
        }
        // Once the document is fetched, an error belongs to this field; other items of the secret
        // still work.
        if keeper.age(&store.id, &place).is_none() {
            app.keystores().note(&store.id, Some(&trouble.message));
            if !needs_person && let Some(seen) = &mut seen {
                **seen = Some(trouble.clone());
            }
        }
        return Err(refused(&store.name, &item.name, &trouble));
    }
}

/// The value held for a linked item, without network.
pub(crate) fn peek(ctx: &Ctx, key: &Key, item: &VaultItem, link: &VaultLink) -> Option<String> {
    let (store, place) = linked(&ctx.app, key, &item.name, link).ok()?;
    let keeper = ctx.app.keeper().ok()?;
    keeper.peek(&store.id, &place, ctx.app.keystore_max_age())
}

/// Fetches in parallel the documents a request is about to need. Asks nothing; errors are left for
/// each item's own fetch.
pub(crate) async fn warm(ctx: &Ctx, key: &Key, items: Vec<VaultItem>, replies: &Replies) {
    if ctx.app.keystore_max_age().is_zero() {
        return;
    }
    let mut waiting = items.into_iter();
    let mut running = tokio::task::JoinSet::new();
    let mut seen = vec![];
    loop {
        while running.len() < AT_ONCE {
            let Some(item) = waiting.next() else {
                break;
            };
            let Some(link) = item.link.clone() else {
                continue;
            };
            let Ok((store, place)) = linked(&ctx.app, key, &item.name, &link) else {
                continue;
            };
            let is_alone = ctx.monitor.as_ref().is_some_and(|of| of.alone);
            if is_alone && store.config.asks_on_screen() {
                continue;
            }
            let document = (store.id.clone(), place.document_only());
            if seen.contains(&document) {
                continue;
            }
            seen.push(document);
            let (ctx, key) = (ctx.clone(), key.clone());
            let outside = replies.vault.outside.clone();
            running.spawn(async move {
                prefetch(&ctx, key, &store, &place, &item.name, &outside).await
            });
        }
        if running.join_next().await.is_none() {
            return;
        }
    }
}

async fn prefetch(
    ctx: &Ctx,
    key: Key,
    store: &Store,
    place: &Place,
    item: &str,
    outside: &Outside,
) {
    let Ok(keeper) = ctx.app.keeper() else {
        return;
    };
    let seen = outside.seen(&store.id, place);
    let mut seen = seen.lock().await;
    if seen.is_some() {
        return;
    }
    let desk = Desk::new(ctx, key)
        .grouped(outside.send.get().map(String::as_str))
        .for_item(item);
    let max_age = ctx.app.keystore_max_age();
    if let Err(trouble) = keeper.read(store, place, max_age, &desk).await
        && !matches!(trouble.kind, TroubleKind::SignIn | TroubleKind::Code)
        // A missing field is this item's error; the document itself was fetched.
        && keeper.age(&store.id, place).is_none()
    {
        ctx.app.keystores().note(&store.id, Some(&trouble.message));
        *seen = Some(trouble);
    }
}
