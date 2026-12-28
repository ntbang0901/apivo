//! Cất giá trị tìm được vào biến bí mật hoặc két, rồi thay mọi chỗ cùng giá trị.

use s1post_local::Key;
use s1post_scan::Scanner;
use s1post_store::{HeaderPreset, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    ScanItem,
    chosen::chosen,
    ignore::ScanSpotRef,
    moving::Move,
    sources::{Source, sources, users},
    undo::ScanChange,
};
use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx};

#[derive(Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum MoveTarget {
    Variable,
    Vault { name: String, domains: Vec<String> },
}

#[derive(Deserialize, TS)]
pub(super) struct MoveParams {
    /// Thư mục của workspace cần làm, thiếu là workspace đang mở.
    #[ts(optional)]
    root: Option<String>,
    /// Bản đang sửa của mọi phần tử khác với file.
    drafts: Vec<ScanItem>,
    places: Vec<ScanSpotRef>,
    target: MoveTarget,
}

#[derive(Serialize, TS)]
pub(super) struct MovedSecret {
    /// Tên biến hoặc tên mục trong két đang giữ giá trị.
    pub name: String,
    /// Số chỗ đã thay.
    pub places: usize,
}

#[derive(Serialize, TS)]
pub(super) struct ScanLeft {
    pub item: String,
    pub name: String,
    pub pointer: String,
}

#[derive(Serialize, TS)]
pub(super) struct ScanMoved {
    pub moved: Vec<MovedSecret>,
    pub items: Vec<ScanChange>,
    /// Những chỗ còn giữ giá trị, người dùng phải tự sửa.
    pub left: Vec<ScanLeft>,
    /// Đưa lại bằng `scan.undo`.
    pub undo: String,
}

pub(super) async fn keep(ctx: Ctx, params: MoveParams) -> Result<ScanMoved, ApiError> {
    let ctx = ctx.at(params.root.clone()).await?;
    let scanner = ctx.secret_scanner().await?;
    let key = match params.target {
        MoveTarget::Variable => None,
        MoveTarget::Vault { .. } => Some(ctx.app.vault_key().await?.ok_or_else(|| {
            ApiError::new(
                ErrorCode::VaultLocked,
                "the vault is locked. Unlock it and try again",
            )
        })?),
    };
    let salt = ctx.scan_salt()?;
    let inside = ctx.clone();
    let work = move |files: &mut Workspace| {
        files.reload()?;
        let sources = sources(files, params.drafts)?;
        files.reload_manifest()?;
        let presets = files.manifest().header_presets.clone();
        Ok(run(
            &inside,
            &scanner,
            (sources, &presets),
            &params.places,
            &params.target,
            key.as_ref(),
            &salt,
        )
        .and_then(|work| work.finish(files)))
    };
    let (mut done, mut undo) = ctx.files(work).await??;
    let left: Vec<_> = done
        .left
        .iter()
        .map(|one| (one.item.clone(), one.pointer.clone()))
        .collect();
    undo.places = ctx
        .db()
        .store_scan_values(&ctx.space()?.id, &undo.keys, &left)?;
    let scopes: Vec<String> = undo.scopes.iter().cloned().collect();
    let used_vault = undo.vault.is_some();
    done.undo = ctx.app.scan().keep_undo(undo);
    ctx.emit(AppEvent::ValuesChanged { scopes });
    if used_vault {
        ctx.app.emit(None, AppEvent::VaultChanged);
    }
    ctx.emit(AppEvent::ScanChanged);
    Ok(done)
}

fn run<'a>(
    ctx: &'a Ctx,
    scanner: &'a Scanner,
    (sources, presets): (Vec<Source>, &[HeaderPreset]),
    places: &[ScanSpotRef],
    target: &MoveTarget,
    key: Option<&Key>,
    salt: &str,
) -> Result<Move<'a>, ApiError> {
    let secrets = chosen(scanner, &sources, places, (salt, &ctx.space()?.id))?;
    if secrets.len() > 1 && matches!(target, MoveTarget::Vault { .. }) {
        return Err(ApiError::invalid(
            "each vault item holds one value. Move the values one at a time",
        ));
    }
    let values: Vec<&str> = secrets.iter().map(|one| one.value.as_str()).collect();
    let users = users(&sources, &values);
    let mut work = Move::new(ctx, scanner, sources)?;
    work.undo.keys = secrets.iter().flat_map(|one| one.keys.clone()).collect();
    for (secret, users) in secrets.iter().zip(&users) {
        work.leave_in_presets(&secret.value, presets);
        match target {
            MoveTarget::Variable => work.keep_in_variable(secret, users)?,
            MoveTarget::Vault { name, domains } => {
                let key = key.ok_or_else(|| ApiError::internal("the vault key is missing"))?;
                work.keep_in_vault(secret, users, key, name, domains)?;
            }
        }
    }
    Ok(work)
}
