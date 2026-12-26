//! Xét những phần tử sắp được lưu hay đang mở.

use std::{collections::BTreeMap, fs};

use s1post_scan::{Confidence, Context, IGNORE_FILE, Ignores, Scanner, hash};
use s1post_store::Doc;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    ScanItem, docs, ignore,
    page::ScanStatus,
    settings::ScanMode,
    spots::{self, Spot},
};
use crate::{ApiError, ctx::Ctx, domain::git::committing};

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

/// Một chỗ trong phần tử, và có còn phải nhắc về nó không.
pub(crate) struct Mark {
    pub pointer: String,
    pub field: String,
    pub from: u32,
    /// Đã được nói là không phải bí mật, đã chấp nhận hay đã thu hồi.
    pub muted: bool,
}

/// Những gì cần để quyết định một chỗ nghi ngờ có còn phải nhắc không.
pub(crate) struct Judge {
    scanner: Scanner,
    ignores: Ignores,
    problem: Option<String>,
    /// Những giá trị đã chấp nhận hay đã thu hồi, thôi nhắc khi đang làm việc.
    handled: Vec<String>,
    salt: String,
    workspace: String,
}

impl Judge {
    pub(crate) async fn new(ctx: &Ctx) -> Result<Self, ApiError> {
        let (ignores, problem) = match ignore::read(&ctx.space()?.root) {
            Ok(ignores) => (ignores, None),
            Err(error) => (Ignores::default(), Some(error.message)),
        };
        let handled = ctx.db().scan_values()?;
        let handled = handled
            .iter()
            .filter(|row| {
                matches!(
                    ScanStatus::of(row),
                    ScanStatus::Accepted | ScanStatus::Revoked
                )
            })
            .map(|row| row.key.clone())
            .collect();
        Ok(Self {
            scanner: ctx.secret_scanner().await?,
            ignores,
            problem,
            handled,
            salt: ctx.scan_salt()?,
            workspace: ctx.space()?.id.clone(),
        })
    }

    fn is_muted(&self, item: &str, spot: &Spot) -> bool {
        self.ignores.covers(spot.value(), &spot.place(item))
            || self
                .handled
                .contains(&spot.key(&self.salt, &self.workspace, item))
    }

    pub(crate) fn marks(&self, item: &str, doc: &Doc) -> Result<Vec<Mark>, ApiError> {
        let spots = spots::spots(&self.scanner, doc)?.into_iter();
        Ok(spots
            .map(|spot| Mark {
                muted: self.is_muted(item, &spot),
                from: spot.from(),
                pointer: spot.pointer,
                field: spot.field,
            })
            .collect())
    }

    fn in_doc(&self, item: &str, doc: &Doc) -> Result<Vec<ScanFinding>, ApiError> {
        let mut findings = vec![];
        for spot in spots::spots(&self.scanner, doc)? {
            if self.is_muted(item, &spot) {
                continue;
            }
            findings.push(ScanFinding {
                item: item.to_owned(),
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
        Ok(findings)
    }

    /// File không đọc được thành phần tử thì xét nguyên văn, và app không sửa hộ được.
    fn in_text(&self, path: &str, text: &str) -> Vec<ScanFinding> {
        let found = self.scanner.scan(text, Context::Text).into_iter();
        found
            .filter(|found| {
                let value = &text[found.range.clone()];
                let key = hash(&self.salt, value);
                !self.ignores.covers(value, path) && !self.handled.contains(&key)
            })
            .map(|found| ScanFinding {
                item: path.to_owned(),
                pointer: String::new(),
                from: 0,
                to: 0,
                rule: found.rule.to_owned(),
                label: found.label,
                confidence: found.confidence,
                masked: found.masked,
                field: String::new(),
            })
            .collect()
    }
}

pub(super) async fn check(ctx: Ctx, params: CheckParams) -> Result<ScanCheck, ApiError> {
    let judge = Judge::new(&ctx).await?;
    let mut findings = vec![];
    for (item, doc) in docs(&ctx, params.items).await? {
        findings.extend(judge.in_doc(&item, &doc)?);
    }
    Ok(ScanCheck {
        findings,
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
    /// Tên những phần tử có chỗ bị nhắc.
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
    let judge = Judge::new(&ctx).await?;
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
    for file in files {
        let doc = docs.iter().find(|(id, _)| Some(id) == file.item.as_ref());
        let found = match doc {
            Some((id, doc)) => judge.in_doc(id, doc)?,
            // Danh sách bỏ qua chỉ có mã băm, mà mã băm trông như khóa.
            None if file.path == IGNORE_FILE => vec![],
            None => fs::read_to_string(root.join(&file.path))
                .map(|text| judge.in_text(&file.path, &text))
                .unwrap_or_default(),
        };
        if let Some(first) = found.first() {
            done.names.insert(first.item.clone(), file.name);
        }
        done.findings.extend(found);
    }
    Ok(done)
}
