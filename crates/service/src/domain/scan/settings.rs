//! The handling level of each workspace.

use s1post_git::Git;
use s1post_shared::scan::{MODE_KEY, ScanMode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, AppEvent, ctx::Ctx, route::Nothing};

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanSettings {
    pub(super) mode: ScanMode,
    in_git: bool,
    /// Whether to check on every save.
    active: bool,
}

impl Ctx {
    pub(super) fn scan_settings(&self) -> Result<ScanSettings, ApiError> {
        let space = self.space()?;
        let mode = ScanMode::read(self.db(), &space.id)?;
        Ok(ScanSettings {
            mode,
            in_git: Git::repo_of(&space.root).is_some(),
            active: mode.is_active(&space.root),
        })
    }
}

pub(super) async fn read(ctx: Ctx, _: Nothing) -> Result<ScanSettings, ApiError> {
    ctx.scan_settings()
}

#[derive(Deserialize, TS)]
pub(super) struct SetScanMode {
    mode: ScanMode,
}

pub(super) async fn set_mode(ctx: Ctx, params: SetScanMode) -> Result<ScanSettings, ApiError> {
    let value = (params.mode != ScanMode::Auto)
        .then(|| serde_json::to_value(params.mode).unwrap_or(Value::Null));
    ctx.db()
        .set_state(&ctx.space()?.id, MODE_KEY, value.as_ref())?;
    ctx.emit(AppEvent::ScanChanged);
    ctx.scan_settings()
}
