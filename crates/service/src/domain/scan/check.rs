//! Examines items about to be saved or currently open.

use std::{collections::BTreeMap, fs};

use apivo_scan::Confidence;
use apivo_shared::scan::{Judge, ScanMode, Spot, mock_codes};
use apivo_store::{EARLIER_SHARED_FILE, SHARED_FILE};
use apivo_store::{Field, Kind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ScanItem, code::is_mock_code, docs};
use crate::{ApiError, ctx::Ctx, domain::git::committing};

#[derive(Deserialize, TS)]
pub(super) struct CheckParams {
    items: Vec<ScanItem>,
}

/// A suspected secret, without its value.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanFinding {
    /// Item ID, or the path of a file examined as text.
    item: String,
    /// Empty when the file is examined as text, and then the app cannot fix it.
    pointer: String,
    /// Position in the field, in UTF-16 units.
    from: u32,
    to: u32,
    /// Type code, such as `github-pat` or `field`.
    rule: String,
    /// Provider or custom pattern name, empty for generic types.
    label: String,
    confidence: Confidence,
    masked: String,
    /// Header, param or variable name of the field.
    field: String,
}

#[derive(Serialize, TS)]
pub(super) struct ScanCheck {
    findings: Vec<ScanFinding>,
    /// Why the workspace's ignore list cannot be read.
    problem: Option<String>,
}

/// What is needed to examine the open workspace's items.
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

/// At blocking level, refuse a file's new text when it adds plain-text secrets over the old.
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

/// Like [`refuse_new_secrets`], for a preset's headers.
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
        "{what} contains a hardcoded secret, and this workspace blocks writing secrets to files. \
         Replace it with a variable name, or change the blocking level on the Exposed secrets \
         page"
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
    /// Entries about to be committed, as for `git.commit`.
    keys: Vec<String>,
}

#[derive(Serialize, TS)]
pub(super) struct ScanCommit {
    mode: ScanMode,
    findings: Vec<ScanFinding>,
    /// Names of items with flagged places. Item comments have no name, only a path.
    names: BTreeMap<String, String>,
}

/// Examines files about to be committed.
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
                // Each `.js` file is its own entry, so examine the one chosen.
                inside.retain(|spot| !is_mock_code(&spot.pointer));
                let aside = judge.in_comments(&file.path, &text(), doc)?;
                findings(id, inside)
                    .chain(findings(&file.path, aside))
                    .collect()
            }
            // The ignore list holds only hashes, and hashes look like keys.
            None if file.path == SHARED_FILE || file.path == EARLIER_SHARED_FILE => vec![],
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
