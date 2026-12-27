//! Xét những phần tử sắp được lưu hay đang mở.

use std::{collections::BTreeMap, fs};

use s1post_scan::{Confidence, IGNORE_FILE, Ignores, Scanner};
use s1post_store::{Doc, Field, Kind, MANIFEST, parse_file};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    ScanItem,
    code::{is_mock_code, mock_codes},
    docs, ignore,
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
                from: spot.from,
                pointer: spot.pointer,
                field: spot.field,
            })
            .collect())
    }

    fn in_doc(&self, item: &str, doc: &Doc) -> Result<Vec<ScanFinding>, ApiError> {
        Ok(self.findings(item, spots::spots(&self.scanner, doc)?))
    }

    /// File không đọc được thành phần tử thì xét nguyên văn, và app không sửa hộ được.
    fn in_text(&self, path: &str, text: &str) -> Vec<ScanFinding> {
        self.findings(path, spots::spots_in_text(&self.scanner, path, text))
    }

    /// Chú thích viết tay trong file của phần tử, gọi theo đường dẫn vì chúng không thuộc ô nào.
    fn in_comments(&self, path: &str, text: &str, doc: &Doc) -> Result<Vec<ScanFinding>, ApiError> {
        let spots = spots::spots_in_comments(&self.scanner, text, doc)?;
        Ok(self.findings(path, spots))
    }

    /// Số chỗ còn phải nhắc trong chữ của một file `kind` nằm ở `path`.
    fn count(&self, kind: Kind, path: &str, text: &str) -> Result<usize, ApiError> {
        let Ok(parsed) = parse_file(kind, text.as_bytes()) else {
            return Ok(self.in_text(path, text).len());
        };
        let id = parsed.id.unwrap_or_default();
        let inside = self.in_doc(&id, &parsed.doc)?.len();
        Ok(inside + self.in_comments(path, text, &parsed.doc)?.len())
    }

    fn findings(&self, item: &str, spots: Vec<Spot>) -> Vec<ScanFinding> {
        let loud = spots.into_iter().filter(|spot| !self.is_muted(item, spot));
        loud.map(|spot| ScanFinding {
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
        .collect()
    }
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
    let judge = Judge::new(ctx).await?;
    if judge.count(kind, path, new)? > judge.count(kind, path, old)? {
        return Err(blocked("chữ này"));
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
    let judge = Judge::new(ctx).await?;
    let count = |headers| {
        let spots = spots::spots_in_headers(&judge.scanner, headers);
        judge.findings(MANIFEST, spots).len()
    };
    if count(new) > count(old) {
        return Err(blocked("mẫu này"));
    }
    Ok(())
}

fn blocked(what: &str) -> ApiError {
    ApiError::refused(format!(
        "{what} có bí mật viết thẳng, mà workspace đang chặn ghi chúng vào file. Thay bằng tên \
         biến, hoặc đổi mức chặn ở trang Bí mật bị lộ"
    ))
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
    let codes = ctx.files(mock_codes).await?;
    for file in files {
        let doc = docs.iter().find(|(id, _)| Some(id) == file.item.as_ref());
        let text = || fs::read_to_string(root.join(&file.path)).unwrap_or_default();
        if let Some(code) = codes.get(&file.path) {
            let mut found = judge.in_doc(&code.mock, &code.doc)?;
            found.retain(|one| one.pointer == code.pointer);
            if !found.is_empty() {
                let name = code.doc.name().to_owned();
                done.names.insert(code.mock.clone(), name);
            }
            done.findings.extend(found);
            continue;
        }
        let found = match doc {
            Some((id, doc)) => {
                let mut found = judge.in_doc(id, doc)?;
                // Mỗi file `.js` là một mục riêng trong danh sách, chọn mục nào thì xét file đó.
                found.retain(|one| !is_mock_code(&one.pointer));
                found.extend(judge.in_comments(&file.path, &text(), doc)?);
                found
            }
            // Danh sách bỏ qua chỉ có mã băm, mà mã băm trông như khóa.
            None if file.path == IGNORE_FILE => vec![],
            None => judge.in_text(&file.path, &text()),
        };
        let is_named = |one: &&ScanFinding| doc.is_none() || !one.pointer.is_empty();
        if let Some(first) = found.iter().find(is_named) {
            done.names.insert(first.item.clone(), file.name);
        }
        done.findings.extend(found);
    }
    Ok(done)
}
