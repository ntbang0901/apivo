//! Xét những phần tử sắp được lưu hay đang mở.

use s1post_scan::Confidence;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ScanItem, docs, ignore, page::ScanStatus, spots};
use crate::{ApiError, ctx::Ctx};

#[derive(Deserialize, TS)]
pub(super) struct CheckParams {
    items: Vec<ScanItem>,
}

/// Một chỗ nghi là bí mật, không kèm giá trị.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanFinding {
    item: String,
    pointer: String,
    /// Vị trí trong ô, tính theo đơn vị UTF-16.
    from: u32,
    to: u32,
    /// Mã loại, như `github-pat` hay `field`.
    rule: String,
    /// Tên nhà cung cấp hoặc tên mẫu riêng, trống ở các loại chung.
    label: String,
    confidence: Confidence,
    masked: String,
    /// Tên header, tham số hay biến của ô.
    field: String,
}

#[derive(Serialize, TS)]
pub(super) struct ScanCheck {
    findings: Vec<ScanFinding>,
    /// Vì sao danh sách bỏ qua của workspace không đọc được.
    problem: Option<String>,
}

pub(super) async fn check(ctx: Ctx, params: CheckParams) -> Result<ScanCheck, ApiError> {
    let scanner = ctx.secret_scanner().await?;
    let docs = docs(&ctx, params.items).await?;
    let (ignores, problem) = match ignore::read(&ctx.space()?.root) {
        Ok(ignores) => (ignores, None),
        Err(error) => (Default::default(), Some(error.message)),
    };
    // Đã chấp nhận hay đã thu hồi thì thôi nhắc khi đang soạn.
    let handled: Vec<String> = ctx
        .db()
        .scan_values()?
        .iter()
        .filter(|row| {
            matches!(
                ScanStatus::of(row),
                ScanStatus::Accepted | ScanStatus::Revoked
            )
        })
        .map(|row| row.key.clone())
        .collect();
    let salt = ctx.scan_salt()?;
    let workspace = ctx.space()?.id.clone();
    let mut findings = vec![];
    for (item, doc) in docs {
        for spot in spots::spots(&scanner, &doc)? {
            if ignores.covers(spot.value(), &spot.place(&item))
                || handled.contains(&spot.key(&salt, &workspace, &item))
            {
                continue;
            }
            findings.push(ScanFinding {
                item: item.clone(),
                from: spot.from(),
                to: spot.to(),
                rule: spot.finding.rule.to_owned(),
                label: spot.finding.label,
                confidence: spot.finding.confidence,
                masked: spot.finding.masked,
                pointer: spot.pointer,
                field: spot.field,
            });
        }
    }
    Ok(ScanCheck { findings, problem })
}
