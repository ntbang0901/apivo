//! Xét những phần tử sắp được lưu hay đang mở.

use std::{collections::BTreeMap, fs};

use s1post_scan::{Confidence, IGNORE_FILE};
use s1post_shared::scan::{Judge, ScanMode, Spot, mock_codes};
use s1post_store::{Field, Kind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ScanItem, code::is_mock_code, docs};
use crate::{ApiError, ctx::Ctx, domain::git::committing};

#[derive(Deserialize, TS)]
pub(super) struct CheckParams {
    items: Vec<ScanItem>,
}

/// Một chỗ nghi là bí mật, không kèm giá trị.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanFinding {
    /// ID của phần tử, hoặc đường dẫn của file được xét nguyên văn.
    item: String,
    /// Trống khi file được xét nguyên văn, lúc đó app không sửa hộ được.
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

/// Những gì cần để xét các phần tử của workspace đang mở.
pub(crate) async fn judge(ctx: &Ctx) -> Result<Judge, ApiError> {
    let known = ctx.known_secrets().await?;
    let space = ctx.space()?;
    Ok(Judge::new(
        Some(ctx.db()),
        &space.id,
        Some(&space.root),
        known,
    )?)
}

fn findings(item: &str, spots: Vec<Spot>) -> impl Iterator<Item = ScanFinding> {
    spots.into_iter().map(|spot| ScanFinding {
        item: item.to_owned(),
        from: spot.from,
        to: spot.to,
        rule: spot.finding.rule.to_owned(),
        label: spot.finding.label,
        confidence: spot.finding.confidence,
        masked: spot.finding.masked,
        pointer: spot.pointer,
        field: spot.field,
    })
}

/// Ở mức chặn, từ chối chữ mới của một file khi nó có thêm bí mật viết thẳng so với chữ cũ.
pub(crate) async fn refuse_new_secrets(
    ctx: &Ctx,
    kind: Kind,
    path: &str,
    old: &str,
    new: &str,
) -> Result<(), ApiError> {
    if ctx.scan_settings()?.mode != ScanMode::Block {
        return Ok(());
    }
    let judge = judge(ctx).await?;
    if judge.count(kind, path, new)? > judge.count(kind, path, old)? {
        return Err(blocked("this text"));
    }
    Ok(())
}

/// Như [`refuse_new_secrets`], cho các header của một mẫu.
pub(crate) async fn refuse_new_secrets_in_preset(
    ctx: &Ctx,
    old: &[Field],
    new: &[Field],
) -> Result<(), ApiError> {
    if ctx.scan_settings()?.mode != ScanMode::Block {
        return Ok(());
    }
    let judge = judge(ctx).await?;
    if judge.in_headers(new).len() > judge.in_headers(old).len() {
        return Err(blocked("this pattern"));
    }
    Ok(())
}

fn blocked(what: &str) -> ApiError {
    ApiError::refused(format!(
        "{what} holds a secret in plain text, and this workspace blocks writing them to files. Replace it with a variable \
                      name, or change the blocking level on the Exposed secrets page"
    ))
}

pub(super) async fn check(ctx: Ctx, params: CheckParams) -> Result<ScanCheck, ApiError> {
    let judge = judge(&ctx).await?;
    let mut found = vec![];
    for (item, doc) in docs(&ctx, params.items).await? {
        found.extend(findings(&item, judge.in_doc(&item, &doc)?));
    }
    Ok(ScanCheck {
        findings: found,
        problem: judge.problem,
    })
}

#[derive(Deserialize, TS)]
pub(super) struct ScanCommitParams {
    /// Những mục sắp commit, như ở `git.commit`.
    keys: Vec<String>,
}

#[derive(Serialize, TS)]
pub(super) struct ScanCommit {
    mode: ScanMode,
    findings: Vec<ScanFinding>,
    /// Tên những phần tử có chỗ bị nhắc. Chú thích của phần tử thì không có tên, chỉ có đường dẫn.
    names: BTreeMap<String, String>,
}

/// Xét những file sắp vào commit.
pub(super) async fn commit(ctx: Ctx, params: ScanCommitParams) -> Result<ScanCommit, ApiError> {
    let mode = ctx.scan_settings()?.mode;
    let mut done = ScanCommit {
        mode,
        findings: vec![],
        names: BTreeMap::new(),
    };
    if mode == ScanMode::Off {
        return Ok(done);
    }
    let judge = judge(&ctx).await?;
    let files = committing(&ctx, params.keys).await?;
    let items = files.iter().filter_map(|file| {
        Some(ScanItem {
            id: file.item.clone()?,
            doc: None,
            parent: None,
        })
    });
    let docs = docs(&ctx, items.collect()).await?;
    let root = ctx.space()?.root.clone();
    let codes = ctx.files(|files| mock_codes(files)).await?;
    for file in files {
        let doc = docs.iter().find(|(id, _)| Some(id) == file.item.as_ref());
        let text = || fs::read_to_string(root.join(&file.path)).unwrap_or_default();
        if let Some(code) = codes.get(&file.path) {
            let mut inside = judge.in_doc(&code.mock, &code.doc)?;
            inside.retain(|spot| spot.pointer == code.pointer);
            if !inside.is_empty() {
                let name = code.doc.name().to_owned();
                done.names.insert(code.mock.clone(), name);
            }
            done.findings.extend(findings(&code.mock, inside));
            continue;
        }
        let found: Vec<ScanFinding> = match doc {
            Some((id, doc)) => {
                let mut inside = judge.in_doc(id, doc)?;
                // Mỗi file `.js` là một mục riêng trong danh sách, chọn mục nào thì xét file đó.
                inside.retain(|spot| !is_mock_code(&spot.pointer));
                let aside = judge.in_comments(&file.path, &text(), doc)?;
                findings(id, inside)
                    .chain(findings(&file.path, aside))
                    .collect()
            }
            // Danh sách bỏ qua chỉ có mã băm, mà mã băm trông như khóa.
            None if file.path == IGNORE_FILE => vec![],
            None => findings(&file.path, judge.in_text(&file.path, &text())).collect(),
        };
        let is_named = |one: &&ScanFinding| doc.is_none() || !one.pointer.is_empty();
        if let Some(first) = found.iter().find(is_named) {
            done.names.insert(first.item.clone(), file.name);
        }
        done.findings.extend(found);
    }
    Ok(done)
}
