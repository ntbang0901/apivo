//! Tìm trong lịch sử Git của các workspace những khóa từng được commit. Cất đi rồi thì chúng vẫn nằm
//! trong lịch sử, nên phải thu hồi.

use std::{
    collections::HashSet,
    sync::atomic::{AtomicBool, Ordering},
};

use s1post_git::Git;
use s1post_local::{ScanPlaceRow, ScanSeen};
use s1post_scan::{Ignores, SHORT, Scanner, hash};
use s1post_store::{kind_of, parse_file};
use serde::Serialize;
use ts_rs::TS;

use super::{
    code::is_script_of_mocks,
    ignore,
    run::{RunParams, confidence_text, roots_of},
    spots::{spots, spots_in_comments, spots_in_text},
};
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Đọc từng đợt, để còn báo tiến độ và dừng được.
const AT_ONCE: usize = 100;

#[derive(Default, Serialize, TS)]
pub(super) struct ScanHistory {
    /// Số workspace nằm trong Git đã xem.
    workspaces: u32,
    /// Số giá trị khác nhau thấy trong lịch sử.
    found: u32,
    /// Những workspace không xem được, kèm lý do.
    failed: Vec<String>,
    stopped: bool,
}

pub(super) async fn history(ctx: Ctx, params: RunParams) -> Result<ScanHistory, ApiError> {
    let flag = ctx.app.scan().start(&params.job);
    let done = search(&ctx, &params, &flag).await;
    ctx.app.scan().finish(&params.job);
    ctx.app.emit(None, AppEvent::ScanChanged);
    done
}

async fn search(
    ctx: &Ctx,
    params: &RunParams,
    stopped: &AtomicBool,
) -> Result<ScanHistory, ApiError> {
    let mut done = ScanHistory::default();
    let mut found = HashSet::new();
    for root in roots_of(ctx, params.roots.as_ref())? {
        if Git::repo_of(root.as_ref()).is_none() {
            continue;
        }
        match walk_back(ctx, params, root.clone(), stopped, &mut found).await {
            Ok(()) => done.workspaces += 1,
            Err(error) => done.failed.push(format!("{root}: {}", error.message)),
        }
        if stopped.load(Ordering::Relaxed) {
            done.stopped = true;
            break;
        }
    }
    done.found = u32::try_from(found.len()).unwrap_or(u32::MAX);
    Ok(done)
}

async fn walk_back(
    ctx: &Ctx,
    params: &RunParams,
    root: String,
    stopped: &AtomicBool,
    found: &mut HashSet<String>,
) -> Result<(), ApiError> {
    let there = ctx.at(Some(root)).await?;
    let id = there.space()?.id.clone();
    let scanner = there.secret_scanner().await?;
    let folder = there.space()?.root.clone();
    let ignores = ignore::read(&folder).unwrap_or_default();
    let git = Git::new(&folder).with_config(ctx.app.git_config());
    let listing = git.clone();
    let versions = tokio::task::spawn_blocking(move || listing.every_version()).await??;
    // Chỉ xem file do app ghi, không xem mã nguồn hay dữ liệu khác nằm chung repo.
    let known: HashSet<String> = versions.iter().map(|(_, path)| path.clone()).collect();
    let is_ours = |path: &str| {
        path == "s1post.yaml"
            || kind_of(path).is_some()
            || is_script_of_mocks(path, |mock| known.contains(mock))
    };
    let versions: Vec<_> = versions
        .into_iter()
        .filter(|(_, path)| is_ours(path))
        .collect();
    let salt = ctx.scan_salt()?;
    let total = u32::try_from(versions.len()).unwrap_or(u32::MAX);
    for (index, batch) in versions.chunks(AT_ONCE).enumerate() {
        if stopped.load(Ordering::Relaxed) {
            return Ok(());
        }
        ctx.app.emit(
            None,
            AppEvent::ScanProgress {
                job: params.job.clone(),
                done: u32::try_from(index * AT_ONCE).unwrap_or(u32::MAX),
                total,
                workspace: id.clone(),
            },
        );
        let (reading, ids): (Git, Vec<String>) = (
            git.clone(),
            batch.iter().map(|(id, _)| id.clone()).collect(),
        );
        let contents = tokio::task::spawn_blocking(move || reading.blobs(&ids)).await??;
        for ((_, path), content) in batch.iter().zip(contents) {
            let Some(content) = content else { continue };
            for seen in suspects(&scanner, &ignores, &salt, path, &content)? {
                ctx.db().mark_scan_committed(&seen)?;
                found.insert(seen.value);
            }
        }
    }
    Ok(())
}

/// Những giá trị trong một bản cũ. Đọc được thành phần tử thì xét như phần tử, để mã băm trùng với
/// mã của lần quét thư mục; không thì xét nguyên văn.
fn suspects(
    scanner: &Scanner,
    ignores: &Ignores,
    salt: &str,
    path: &str,
    content: &[u8],
) -> Result<Vec<ScanSeen>, ApiError> {
    let text = String::from_utf8_lossy(content);
    let found = match kind_of(path).and_then(|kind| parse_file(kind, content).ok()) {
        Some(parsed) => {
            let mut found = spots(scanner, &parsed.doc)?;
            found.extend(spots_in_comments(scanner, &text, &parsed.doc)?);
            found
        }
        None => spots_in_text(scanner, path, &text),
    };
    // Giá trị ngắn không có mã băm, nên không nối được với giá trị nào đang biết.
    let suspects = found.into_iter().filter(|spot| {
        spot.value().chars().count() >= SHORT && !ignores.covers(spot.value(), path)
    });
    Ok(suspects
        .map(|spot| ScanSeen {
            value: hash(salt, spot.value()),
            rule: spot.finding.rule.to_owned(),
            label: spot.finding.label,
            confidence: confidence_text(spot.finding.confidence).to_owned(),
            masked: spot.finding.masked,
            place: ScanPlaceRow::default(),
        })
        .collect())
}
