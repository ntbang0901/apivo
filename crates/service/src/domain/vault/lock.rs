//! Mở, khóa, mật khẩu và mã khôi phục.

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
/// Hẹn dậy sau [`TICK`] mà trễ quá chừng này thì máy vừa ngủ.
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
    /// Lần mở nào. Người canh của lần mở trước thấy khác thì tự nghỉ.
    turn: Instant,
}

/// Đồng hồ máy còn chạy khi máy ngủ, còn `Instant` thì không nhảy khi người dùng chỉnh giờ.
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
    /// `None` khi còn phải gõ mật khẩu.
    pub(crate) async fn vault_key(&self) -> Result<Option<Key>, ApiError> {
        if let Some(open) = &mut *lock(&self.vault().open) {
            open.used = Moment::now();
            return Ok(Some(open.key.clone()));
        }
        // Hệ điều hành có thể hiện hộp thoại xin phép rồi mới đưa khóa.
        let app = self.clone();
        let key = tokio::task::spawn_blocking(move || app.db().vault_key()).await??;
        if let Some(key) = &key {
            self.keep_vault_open(key.clone());
        }
        Ok(key)
    }

    /// Như [`App::vault_key`] nhưng không tính là người dùng vừa dùng két, để việc chạy theo giờ
    /// không giữ két mở mãi.
    pub(crate) async fn vault_key_unused(&self) -> Result<Option<Key>, ApiError> {
        if let Some(open) = &*lock(&self.vault().open) {
            return Ok(Some(open.key.clone()));
        }
        let app = self.clone();
        Ok(tokio::task::spawn_blocking(move || app.db().vault_key()).await??)
    }

    /// Khóa của két đang mở sẵn, không mở và không tính là vừa dùng.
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
    /// Khóa để làm việc với két ngay bây giờ, không chờ ai mở.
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
    /// Phải gõ mật khẩu mới mở được.
    password: bool,
    /// Có mã khôi phục để dùng khi quên mật khẩu.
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
    /// Mật khẩu, hoặc mã khôi phục khi `recovery`.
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

/// Người đang ngồi trước máy có đúng là chủ két không, dù két đang mở sẵn.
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
    /// Mật khẩu đang dùng hoặc mã khôi phục, khi két đã có mật khẩu.
    current: Option<String>,
}

#[derive(Serialize, TS)]
struct RecoveryCode {
    /// Chỉ hiện ra đúng lần này, app không giữ lại.
    code: String,
}

/// Mã khôi phục cũ hết dùng được, vì có thể nó đã nằm ở chỗ người khác thấy.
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
    /// Cả nội dung file, để lời dặn trong đó theo đúng ngôn ngữ đang dùng.
    text: String,
}

async fn save_code(ctx: Ctx, params: SaveRecoveryCode) -> Result<(), ApiError> {
    ctx.vault_work(move |_| write_private(&params.path, &params.text))
        .await
}

/// Xóa hẳn mọi giá trị và mật khẩu. Tên, ghi chú và danh sách máy ở lại để điền lại.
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
    // Lần đăng nhập dở sẽ cất phiên bằng khóa đã bỏ.
    ctx.app.keystores().flows.stop_all();
    ctx.app.keystores().lock_up();
    ctx.app.vault_changed();
    // Két mới không có mật khẩu nên request đang chờ mở khóa đi tiếp được, và sẽ báo mục còn trống.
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
