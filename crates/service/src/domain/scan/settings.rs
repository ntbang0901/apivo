//! Mức xử lý của từng workspace.

use s1post_git::Git;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, AppEvent, ctx::Ctx, route::Nothing};

const MODE: &str = "scanMode";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum ScanMode {
    /// Chỉ nhắc, và chỉ khi workspace nằm trong Git.
    #[default]
    Auto,
    /// Chỉ nhắc, ở mọi lần lưu.
    Warn,
    /// Chưa xử lý thì không ghi vào file.
    Block,
    Off,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanSettings {
    pub(super) mode: ScanMode,
    in_git: bool,
    /// Có xét mỗi khi lưu không.
    active: bool,
}

impl Ctx {
    pub(super) fn scan_settings(&self) -> Result<ScanSettings, ApiError> {
        let space = self.space()?;
        let saved = self.db().state(&space.id, MODE)?;
        let mode: ScanMode = saved
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        let in_git = Git::repo_of(&space.root).is_some();
        let active = match mode {
            ScanMode::Auto => in_git,
            ScanMode::Warn | ScanMode::Block => true,
            ScanMode::Off => false,
        };
        Ok(ScanSettings {
            mode,
            in_git,
            active,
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
    ctx.db().set_state(&ctx.space()?.id, MODE, value.as_ref())?;
    ctx.emit(AppEvent::ScanChanged);
    ctx.scan_settings()
}
