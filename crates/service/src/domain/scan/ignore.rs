//! File `.s1post-scan` của workspace: những giá trị đã được nói là không phải bí mật.

use std::{fs, io, path::Path};

use s1post_scan::{IGNORE_FILE, Ignores};
use s1post_store::write_atomically;
use serde::Deserialize;
use ts_rs::TS;

use super::{ScanItem, docs, spots};
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Chưa có file thì là danh sách trống với muối mới.
pub(super) fn read(root: &Path) -> Result<Ignores, ApiError> {
    match fs::read_to_string(root.join(IGNORE_FILE)) {
        Ok(text) => Ignores::parse(&text)
            .map_err(|why| ApiError::refused(format!("{why}. Sửa hoặc xóa file rồi làm lại"))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Ignores::new()),
        Err(error) => Err(ApiError::refused(format!(
            "không đọc được file {IGNORE_FILE}: {error}"
        ))),
    }
}

/// Chỉ ra một chỗ tìm được mà không cần nhắc lại giá trị.
#[derive(Clone, Deserialize, TS)]
pub(super) struct ScanSpotRef {
    pub item: String,
    pub pointer: String,
    pub from: u32,
}

/// Chỗ đó trong bản hiện tại của phần tử. Nội dung đã đổi thì báo lỗi, không đoán.
pub(super) fn at<'a>(
    spots: &'a [(String, spots::Spot)],
    place: &ScanSpotRef,
) -> Result<&'a spots::Spot, ApiError> {
    let found = spots.iter().find(|(item, spot)| {
        item == &place.item && spot.pointer == place.pointer && spot.from() == place.from
    });
    found.map(|(_, spot)| spot).ok_or_else(|| {
        ApiError::refused("chỗ này đã đổi nên không còn thấy bí mật ở đó. Hãy xem lại rồi làm tiếp")
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct IgnoreParams {
    items: Vec<ScanItem>,
    places: Vec<ScanSpotRef>,
    reason: Option<String>,
}

/// Ghi các giá trị ở những chỗ này vào danh sách bỏ qua của workspace.
pub(super) async fn ignore(ctx: Ctx, params: IgnoreParams) -> Result<(), ApiError> {
    let scanner = ctx.secret_scanner().await?;
    let mut found = vec![];
    for (item, doc) in docs(&ctx, params.items).await? {
        let spots = spots::spots(&scanner, &doc)?;
        found.extend(spots.into_iter().map(|spot| (item.clone(), spot)));
    }
    let root = ctx.space()?.root.clone();
    let mut ignores = read(&root)?;
    let reason = params.reason.unwrap_or_default();
    let salt = ctx.scan_salt()?;
    let workspace = ctx.space()?.id.clone();
    let mut keys = vec![];
    for place in &params.places {
        let spot = at(&found, place)?;
        ignores.add(spot.value(), &spot.place(&place.item), &reason);
        keys.push(spot.key(&salt, &workspace, &place.item));
    }
    write_atomically(&root.join(IGNORE_FILE), &ignores.to_text())?;
    ctx.db().set_scan_ignored(&workspace, &keys, true)?;
    ctx.emit(AppEvent::ScanChanged);
    Ok(())
}
