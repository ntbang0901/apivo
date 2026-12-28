//! Unlock, lock, password and recovery code.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use s1post_local::{DbError, Key, new_recovery_code, now};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{VaultSettings, transfer::write_private};
use crate::{
    ApiError, App, ErrorCode,
    ctx::Ctx,
    route::{Nothing, Route},
    space::lock,
};

const TICK: Duration = Duration::from_secs(5);
/// Waking from a [`TICK`] later than this means the machine slept.
const LATE: Duration = Duration::from_secs(30);
const SHORTEST_PASSWORD: usize = 8;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("vault.state", state),
        Route::new("vault.unlock", unlock),
        Route::new("vault.lock", close),
        Route::new("vault.setPassword", set_password),
        Route::new("vault.clearPassword", clear_password),
        Route::new("vault.newCode", new_code),
        Route::new("vault.saveCode", save_code),
        Route::new("vault.reset", reset),
    ]
}

pub(super) struct Open {
    key: Key,
    used: Moment,
    /// Which unlock. A watcher of an earlier unlock sees a difference and stops.
    turn: Instant,
}

/// The wall clock runs during sleep, while `Instant` does not jump when the user changes the time.
#[derive(Clone, Copy)]
struct Moment {
    wall: i64,
    steady: Instant,
}

impl Moment {
    fn now() -> Self {
        Self {
            wall: now(),
            steady: Instant::now(),
        }
    }

    fn since(self, earlier: Self) -> Duration {
        let wall = u64::try_from(self.wall - earlier.wall).unwrap_or_default();
        self.steady
            .saturating_duration_since(earlier.steady)
            .max(Duration::from_millis(wall))
    }
}

fn should_lock(settings: &VaultSettings, idle: Duration, since_tick: Duration) -> bool {
    let limit = Duration::from_secs(u64::from(settings.lock_after_min) * 60);
    let slept = since_tick > TICK + LATE;
    settings.lock_on_sleep && slept || !limit.is_zero() && idle >= limit
}

impl App {
    /// `None` when the password is still needed.
    pub(crate) async fn vault_key(&self) -> Result<Option<Key>, ApiError> {
        if let Some(open) = &mut *lock(&self.vault().open) {
            open.used = Moment::now();
            return Ok(Some(open.key.clone()));
        }
        // The OS may show a permission prompt before giving the key.
        let app = self.clone();
        let key = tokio::task::spawn_blocking(move || app.db().vault_key()).await??;
        if let Some(key) = &key {
            self.keep_vault_open(key.clone());
        }
        Ok(key)
    }

    /// Like [`App::vault_key`] but not counted as the user using the vault, so scheduled work does
    /// not keep it open.
    pub(crate) async fn vault_key_unused(&self) -> Result<Option<Key>, ApiError> {
        if let Some(open) = &*lock(&self.vault().open) {
            return Ok(Some(open.key.clone()));
        }
        let app = self.clone();
        Ok(tokio::task::spawn_blocking(move || app.db().vault_key()).await??)
    }

    /// The key of an already open vault, without opening it or counting as use.
    pub(super) fn open_vault_key(&self) -> Option<Key> {
        lock(&self.vault().open)
            .as_ref()
            .map(|open| open.key.clone())
    }

    fn keep_vault_open(&self, key: Key) {
        let turn = Instant::now();
        *lock(&self.vault().open) = Some(Open {
            key,
            used: Moment::now(),
            turn,
        });
        let app = self.downgrade();
        tokio::spawn(async move {
            let mut last = Moment::now();
            loop {
                tokio::time::sleep(TICK).await;
                let Some(app) = app.upgrade() else { return };
                let now = Moment::now();
                let settings = app.settings().vault.clone();
                let idle = match &*lock(&app.vault().open) {
                    Some(open) if open.turn == turn => now.since(open.used),
                    _ => return,
                };
                if should_lock(&settings, idle, now.since(last)) {
                    app.lock_vault();
                    return;
                }
                last = now;
            }
        });
    }

    fn lock_vault(&self) {
        *lock(&self.vault().open) = None;
        self.keystores().lock_up();
        self.vault_changed();
    }
}

impl Ctx {
    /// The key to work with the vault now, without waiting for anyone to unlock.
    pub(in crate::domain) async fn vault_key(&self) -> Result<Key, ApiError> {
        self.app.vault_key().await?.ok_or_else(|| {
            ApiError::new(
                ErrorCode::VaultLocked,
                "the vault is locked. Unlock it and try again",
            )
        })
    }

    async fn vault_work<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&App) -> Result<T, ApiError> + Send + 'static,
    {
        let app = self.app.clone();
        tokio::task::spawn_blocking(move || work(&app)).await?
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VaultState {
    /// A password is needed to unlock.
    password: bool,
    /// There is a recovery code for a forgotten password.
    recovery: bool,
    locked: bool,
    in_console: bool,
}

async fn state(ctx: Ctx, _: Nothing) -> Result<VaultState, ApiError> {
    let saved = ctx.db().vault_key_state()?;
    let vault = ctx.app.vault();
    Ok(VaultState {
        password: saved.password,
        recovery: saved.recovery,
        locked: saved.password && lock(&vault.open).is_none(),
        in_console: vault.is_shown_in_console(),
    })
}

#[derive(Deserialize, TS)]
struct UnlockVault {
    /// The password, or the recovery code when `recovery`.
    words: String,
    recovery: bool,
}

async fn unlock(ctx: Ctx, params: UnlockVault) -> Result<(), ApiError> {
    let UnlockVault { words, recovery } = params;
    let key = ctx
        .vault_work(move |app| {
            Ok(match recovery {
                true => app.db().unlock_vault_with_code(&words)?,
                false => app.db().unlock_vault(&words)?,
            })
        })
        .await?;
    let Some(key) = key else {
        return Err(ApiError::refused(match recovery {
            true => "the recovery code is wrong. Check each group of four and try again",
            false => "wrong password. Try again, or use the recovery code",
        }));
    };
    ctx.app.keep_vault_open(key);
    ctx.app.asks().unlocked();
    ctx.app.vault_changed();
    Ok(())
}

async fn close(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    if !ctx.db().vault_key_state()?.password {
        return Err(ApiError::refused(
            "the vault has no password, so it would unlock itself again. Set a password first",
        ));
    }
    ctx.app.lock_vault();
    Ok(())
}

/// Whether the person at the machine owns the vault, even though it is open.
fn confirm(app: &App, words: Option<&str>) -> Result<Key, ApiError> {
    if !app.db().vault_key_state()?.password {
        return Ok(app.db().vault_key()?.ok_or(DbError::Unsealable)?);
    }
    let words = words.unwrap_or_default();
    match app.db().unlock_vault(words)? {
        Some(key) => Ok(key),
        None => app
            .db()
            .unlock_vault_with_code(words)?
            .ok_or_else(|| ApiError::refused("the current password is wrong")),
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SetPassword {
    password: String,
    /// The current password or recovery code, when the vault has a password.
    current: Option<String>,
}

#[derive(Serialize, TS)]
struct RecoveryCode {
    /// Shown only this once; the app keeps no copy.
    code: String,
}

/// The old recovery code stops working, since someone may have seen it.
async fn set_password(ctx: Ctx, params: SetPassword) -> Result<RecoveryCode, ApiError> {
    if params.password.chars().count() < SHORTEST_PASSWORD {
        return Err(ApiError::invalid(format!(
            "the password needs at least {SHORTEST_PASSWORD} characters"
        )));
    }
    let (key, code) = ctx
        .vault_work(move |app| {
            let key = confirm(app, params.current.as_deref())?;
            let code = new_recovery_code()?;
            app.db()
                .set_vault_password(&key, &params.password, Some(&code))?;
            Ok((key, code))
        })
        .await?;
    ctx.app.keep_vault_open(key);
    ctx.app.vault_changed();
    Ok(RecoveryCode { code })
}

#[derive(Deserialize, TS)]
struct CurrentPassword {
    current: String,
}

async fn clear_password(ctx: Ctx, params: CurrentPassword) -> Result<(), ApiError> {
    let key = ctx
        .vault_work(move |app| {
            let key = confirm(app, Some(&params.current))?;
            app.db().clear_vault_password(&key)?;
            Ok(key)
        })
        .await?;
    ctx.app.keep_vault_open(key);
    ctx.app.vault_changed();
    Ok(())
}

async fn new_code(ctx: Ctx, params: CurrentPassword) -> Result<RecoveryCode, ApiError> {
    let code = ctx
        .vault_work(move |app| {
            let key = confirm(app, Some(&params.current))?;
            let code = new_recovery_code()?;
            app.db().set_vault_recovery(&key, &code)?;
            Ok(code)
        })
        .await?;
    ctx.app.vault_changed();
    Ok(RecoveryCode { code })
}

#[derive(Deserialize, TS)]
struct SaveRecoveryCode {
    path: PathBuf,
    /// The whole file content, so its note is in the current language.
    text: String,
}

async fn save_code(ctx: Ctx, params: SaveRecoveryCode) -> Result<(), ApiError> {
    ctx.vault_work(move |_| write_private(&params.path, &params.text))
        .await
}

/// Deletes every value and password. Names, notes and host lists stay for refilling.
async fn reset(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    ctx.vault_work(|app| {
        let db = app.db();
        db.reset_vault()?;
        for (owner, item) in db.monitor_copies()? {
            db.remove_secret(&owner, &item)?;
        }
        Ok(())
    })
    .await?;
    *lock(&ctx.app.vault().open) = None;
    // A half-finished sign-in would store its session with the dropped key.
    ctx.app.keystores().flows.stop_all();
    ctx.app.keystores().lock_up();
    ctx.app.vault_changed();
    // The new vault has no password, so requests waiting on unlock go on and report empty items.
    ctx.app.asks().unlocked();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_locks_after_being_idle_or_after_a_sleep() {
        let minutes = |count: u64| Duration::from_secs(count * 60);
        let settings = |lock_after_min, lock_on_sleep| VaultSettings {
            lock_after_min,
            lock_on_sleep,
            ..VaultSettings::default()
        };
        for (settings, idle, since_tick, expected) in [
            (settings(15, true), minutes(14), TICK, false),
            (settings(15, true), minutes(15), TICK, true),
            (settings(0, true), minutes(900), TICK, false),
            (settings(0, true), minutes(1), minutes(3), true),
            (settings(0, false), minutes(1), minutes(3), false),
            (settings(5, false), minutes(6), minutes(3), true),
        ] {
            assert_eq!(should_lock(&settings, idle, since_tick), expected);
        }
    }

    #[test]
    fn time_spent_asleep_counts() {
        let start = Moment::now();
        let after_sleep = Moment {
            wall: start.wall + 3_600_000,
            steady: start.steady + TICK,
        };
        assert_eq!(after_sleep.since(start), Duration::from_secs(3600));
        let clock_set_back = Moment {
            wall: start.wall - 3_600_000,
            steady: start.steady + TICK,
        };
        assert_eq!(clock_set_back.since(start), TICK);
    }
}
