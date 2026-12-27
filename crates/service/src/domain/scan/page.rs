//! Quét cả workspace trên máy này, rồi xem và đánh dấu kết quả, gom theo giá trị.

use std::{fs, path::Path, sync::atomic::Ordering};

use s1post_local::{ScanPlaceRow, ScanSeen, ScanValueRow, WorkspaceRow};
use s1post_scan::{Confidence, Context, IGNORE_FILE, Ignores, Scanner, manage_page, walk};
use s1post_store::{Doc, GLOBALS, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ignore, spots::spots};
use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx, route::Nothing};

/// Người dùng đã làm gì với một giá trị.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum ScanStatus {
    New,
    /// Đã cất vào biến bí mật hoặc két.
    Stored,
    /// Đã thu hồi khóa ở nơi cấp.
    Revoked,
    /// Không phải bí mật.
    Ignored,
    /// Biết và chấp nhận để vậy.
    Accepted,
}

impl ScanStatus {
    fn saved(self) -> &'static str {
        match self {
            Self::New | Self::Ignored => "new",
            Self::Stored => "stored",
            Self::Revoked => "revoked",
            Self::Accepted => "accepted",
        }
    }

    pub(super) fn of(row: &ScanValueRow) -> Self {
        if row.places > 0 && row.ignored == row.places {
            return Self::Ignored;
        }
        match row.status.as_str() {
            "stored" => Self::Stored,
            "revoked" => Self::Revoked,
            "accepted" => Self::Accepted,
            _ => Self::New,
        }
    }
}

pub(super) fn confidence_text(confidence: Confidence) -> &'static str {
    match confidence {
        Confidence::Low => "low",
        Confidence::Medium => "medium",
        Confidence::High => "high",
        Confidence::Certain => "certain",
    }
}

fn confidence_of(text: &str) -> Confidence {
    match text {
        "certain" => Confidence::Certain,
        "high" => Confidence::High,
        "medium" => Confidence::Medium,
        _ => Confidence::Low,
    }
}

/// Những workspace trong danh sách của app mà thư mục còn đó.
fn machine(ctx: &Ctx) -> Result<Vec<WorkspaceRow>, ApiError> {
    let mut rows = ctx.db().workspaces()?;
    rows.retain(|row| {
        row.listed && row.archived_at.is_none() && Path::new(&row.path).join("s1post.yaml").exists()
    });
    Ok(rows)
}

/// Một phần tử cần quét. File hỏng thì quét nguyên văn, vì khóa trong đó vẫn lộ.
pub(super) enum Item {
    Doc(String, Box<Doc>),
    Text(String, String),
}

fn items(files: &mut Workspace) -> Result<Vec<Item>, StoreError> {
    files.reload()?;
    let mut waiting: Vec<String> = files.collections().to_vec();
    waiting.extend(files.environments().iter().cloned());
    if files.get(GLOBALS).is_ok() && !waiting.iter().any(|id| id == GLOBALS) {
        waiting.push(GLOBALS.to_owned());
    }
    waiting.reverse();
    let mut found = vec![];
    while let Some(id) = waiting.pop() {
        let entry = files.get(&id)?;
        waiting.extend(entry.children.iter().rev().cloned());
        if entry.problem.is_none() {
            found.push(Item::Doc(id, Box::new(entry.doc.as_ref().clone())));
        } else if let Ok(text) = fs::read_to_string(&entry.path) {
            found.push(Item::Text(id, text));
        }
    }
    Ok(found)
}

/// Tên workspace và mọi chuỗi trong các phần tử của nó, để thử mẫu.
pub(super) async fn strings(ctx: &Ctx, root: String) -> Result<(String, Vec<String>), ApiError> {
    let there = ctx.at(Some(root.clone())).await?;
    let id = there.space()?.id.clone();
    let name = ctx.db().workspace(&id)?.map_or(root, |row| row.name);
    let mut texts = vec![];
    for item in there.files(items).await? {
        match item {
            Item::Doc(_, doc) => {
                let value = serde_json::to_value(&doc).unwrap_or_default();
                walk(&value, &mut |piece| texts.push(piece.text.to_owned()));
            }
            Item::Text(_, text) => texts.push(text),
        }
    }
    Ok((name, texts))
}

/// Tên phần tử có thể chính là khóa vừa dán nhầm.
fn hidden_name(scanner: &Scanner, name: &str) -> String {
    let mut shown = name.to_owned();
    for found in scanner.scan(name, Context::Text).into_iter().rev() {
        shown.replace_range(found.range, &found.masked);
    }
    shown
}

fn units(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}

/// Mọi chỗ nghi ngờ trong các phần tử của một workspace.
fn scan_items(
    scanner: &Scanner,
    ignores: &Ignores,
    salt: &str,
    workspace: &str,
    items: &[Item],
) -> Result<Vec<ScanSeen>, ApiError> {
    let mut seen = vec![];
    for item in items {
        match item {
            Item::Doc(id, doc) => {
                let name = hidden_name(scanner, doc.name());
                for spot in spots(scanner, doc)? {
                    seen.push(ScanSeen {
                        value: spot.key(salt, workspace, id),
                        rule: spot.finding.rule.to_owned(),
                        label: spot.finding.label.clone(),
                        confidence: confidence_text(spot.finding.confidence).to_owned(),
                        masked: spot.finding.masked.clone(),
                        place: ScanPlaceRow {
                            workspace: workspace.to_owned(),
                            item: id.clone(),
                            start: spot.from(),
                            stop: spot.to(),
                            name: name.clone(),
                            ignored: ignores.covers(spot.value(), &spot.place(id)),
                            field: spot.field.clone(),
                            pointer: spot.pointer,
                        },
                    });
                }
            }
            Item::Text(id, text) => {
                for found in scanner.scan(text, Context::Text) {
                    let value = &text[found.range.clone()];
                    let start = units(&text[..found.range.start]);
                    let key = if value.chars().count() >= s1post_scan::SHORT {
                        s1post_scan::hash(salt, value)
                    } else {
                        format!("{workspace}/{id}:{start}")
                    };
                    seen.push(ScanSeen {
                        value: key,
                        rule: found.rule.to_owned(),
                        label: found.label,
                        confidence: confidence_text(found.confidence).to_owned(),
                        masked: found.masked,
                        place: ScanPlaceRow {
                            workspace: workspace.to_owned(),
                            item: id.clone(),
                            start,
                            stop: start + units(value),
                            ignored: ignores.covers(value, id),
                            ..ScanPlaceRow::default()
                        },
                    });
                }
            }
        }
    }
    Ok(seen)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct RunParams {
    /// Để dừng bằng `scan.stop` và nhận ra tin báo tiến độ.
    pub(super) job: String,
    /// Thư mục những workspace cần quét. Thiếu là mọi workspace trên máy.
    pub(super) roots: Option<Vec<String>>,
}

/// Những thư mục được chỉ, hoặc mọi workspace trên máy.
pub(super) fn roots_of(ctx: &Ctx, chosen: Option<&Vec<String>>) -> Result<Vec<String>, ApiError> {
    Ok(match chosen {
        Some(roots) => roots.clone(),
        None => machine(ctx)?.into_iter().map(|row| row.path).collect(),
    })
}

#[derive(Default, Serialize, TS)]
pub(super) struct ScanSummary {
    /// Số workspace đã quét.
    workspaces: u32,
    /// Số phần tử đã quét.
    items: u32,
    /// Số chỗ nghi ngờ, không tính những chỗ đã được bỏ qua.
    places: u32,
    /// Những workspace quét không được trọn vẹn, kèm lý do.
    failed: Vec<String>,
    stopped: bool,
}

fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

pub(super) async fn run(ctx: Ctx, params: RunParams) -> Result<ScanSummary, ApiError> {
    let flag = ctx.app.scan().start(&params.job);
    let done = run_until(&ctx, &params, &flag).await;
    ctx.app.scan().finish(&params.job);
    ctx.app.emit(None, AppEvent::ScanChanged);
    done
}

async fn run_until(
    ctx: &Ctx,
    params: &RunParams,
    stopped: &std::sync::atomic::AtomicBool,
) -> Result<ScanSummary, ApiError> {
    let roots = roots_of(ctx, params.roots.as_ref())?;
    if params.roots.is_none() {
        let here: Vec<String> = machine(ctx)?.into_iter().map(|row| row.id).collect();
        ctx.db().keep_scan_workspaces(&here)?;
    }
    let mut summary = ScanSummary::default();
    let mut opened = vec![];
    let mut known = vec![];
    // Giá trị là bí mật ở workspace này mà nằm trần ở workspace kia thì vẫn là lộ.
    for root in roots {
        let there = match ctx.at(Some(root.clone())).await {
            Ok(there) => there,
            Err(error) => {
                summary.failed.push(format!("{root}: {}", error.message));
                continue;
            }
        };
        known.extend(there.known_secrets().await?);
        opened.push((root, there));
    }
    let total = count(opened.len());
    let salt = ctx.scan_salt()?;
    for (done, (root, there)) in opened.into_iter().enumerate() {
        if stopped.load(Ordering::Relaxed) {
            summary.stopped = true;
            break;
        }
        let id = there.space()?.id.clone();
        let name = ctx.db().workspace(&id)?.map_or(root, |row| row.name);
        ctx.app.emit(
            None,
            AppEvent::ScanProgress {
                job: params.job.clone(),
                done: count(done),
                total,
                workspace: name.clone(),
            },
        );
        let found = there.files(items).await?;
        let scanner = there.secret_scanner_with(known.clone())?;
        let ignores = ignore::read(&there.space()?.root).unwrap_or_else(|error| {
            summary.failed.push(format!("{name}: {}", error.message));
            Ignores::default()
        });
        let (salt, workspace) = (salt.clone(), id.clone());
        let work = move || {
            scan_items(&scanner, &ignores, &salt, &workspace, &found)
                .map(|seen| (found.len(), seen))
        };
        let (items, seen) = tokio::task::spawn_blocking(work).await??;
        ctx.db().record_scan(&id, count(items), &seen)?;
        summary.workspaces += 1;
        summary.items += count(items);
        summary.places += count(seen.iter().filter(|one| !one.place.ignored).count());
    }
    Ok(summary)
}

#[derive(Deserialize, TS)]
pub(super) struct StopParams {
    job: String,
}

pub(super) async fn stop(ctx: Ctx, params: StopParams) -> Result<bool, ApiError> {
    Ok(ctx.app.scan().stop(&params.job))
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanValue {
    key: String,
    status: ScanStatus,
    reason: String,
    rule: String,
    label: String,
    confidence: Confidence,
    masked: String,
    /// Từng được commit, nên còn phải thu hồi khóa.
    committed: bool,
    /// Trang quản lý khóa của nhà cung cấp.
    manage: Option<String>,
    #[ts(type = "number")]
    first_seen: i64,
    #[ts(type = "number")]
    last_seen: i64,
    places: u32,
    /// ID những workspace đang có giá trị này.
    workspaces: Vec<String>,
    /// Một trong những chỗ đó. Giá trị che hết thì chỉ nhờ chỗ mới phân biệt được.
    example: Option<ScanExample>,
}

#[derive(Serialize, TS)]
pub(super) struct ScanExample {
    name: String,
    pointer: String,
    field: String,
}

#[derive(Serialize, TS)]
pub(super) struct ScanWorkspace {
    id: String,
    root: String,
    name: String,
    /// Lần quét cả workspace gần nhất.
    #[ts(type = "number | null")]
    at: Option<i64>,
    items: u32,
    places: u32,
}

#[derive(Serialize, TS)]
pub(super) struct ScanReport {
    values: Vec<ScanValue>,
    workspaces: Vec<ScanWorkspace>,
}

pub(super) async fn list(ctx: Ctx, _: Nothing) -> Result<ScanReport, ApiError> {
    ctx.blocking(|ctx| {
        let runs = ctx.db().scan_runs()?;
        let workspaces = machine(ctx)?
            .into_iter()
            .map(|row| {
                let run = runs.iter().find(|run| run.workspace == row.id);
                ScanWorkspace {
                    at: run.map(|run| run.at),
                    items: run.map_or(0, |run| run.items),
                    places: run.map_or(0, |run| run.places),
                    id: row.id,
                    root: row.path,
                    name: row.name,
                }
            })
            .collect();
        let mut values = vec![];
        for row in ctx.db().scan_values()? {
            let places = ctx.db().scan_places(&row.key)?;
            let example = places.into_iter().find(|place| !place.pointer.is_empty());
            values.push(ScanValue {
                status: ScanStatus::of(&row),
                manage: manage_page(&row.rule).map(str::to_owned),
                confidence: confidence_of(&row.confidence),
                key: row.key,
                reason: row.reason,
                rule: row.rule,
                label: row.label,
                masked: row.masked,
                committed: row.committed,
                first_seen: row.first_seen,
                last_seen: row.last_seen,
                places: row.places,
                workspaces: row.workspaces,
                example: example.map(|place| ScanExample {
                    name: place.name,
                    pointer: place.pointer,
                    field: place.field,
                }),
            });
        }
        Ok(ScanReport { values, workspaces })
    })
    .await
}

#[derive(Deserialize, TS)]
pub(super) struct ValueKey {
    key: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanPlace {
    workspace: String,
    /// Thư mục của workspace, để mở hoặc làm việc với nó.
    root: String,
    workspace_name: String,
    item: String,
    name: String,
    pointer: String,
    from: u32,
    to: u32,
    field: String,
    ignored: bool,
}

pub(super) async fn places(ctx: Ctx, params: ValueKey) -> Result<Vec<ScanPlace>, ApiError> {
    ctx.blocking(move |ctx| {
        let rows = ctx.db().scan_places(&params.key)?;
        let known = ctx.db().workspaces()?;
        let places = rows.into_iter().filter_map(|row| {
            let workspace = known.iter().find(|one| one.id == row.workspace)?;
            Some(ScanPlace {
                root: workspace.path.clone(),
                workspace_name: workspace.name.clone(),
                workspace: row.workspace,
                item: row.item,
                name: row.name,
                pointer: row.pointer,
                from: row.start,
                to: row.stop,
                field: row.field,
                ignored: row.ignored,
            })
        });
        Ok(places.collect())
    })
    .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct MarkParams {
    keys: Vec<String>,
    status: ScanStatus,
    reason: Option<String>,
}

/// Đánh dấu cách xử lý. "Không phải bí mật" và "mở lại" còn sửa danh sách bỏ qua của từng workspace.
pub(super) async fn mark(ctx: Ctx, params: MarkParams) -> Result<(), ApiError> {
    let reason = params.reason.unwrap_or_default();
    match params.status {
        ScanStatus::Ignored => relist(&ctx, &params.keys, Some(&reason)).await?,
        ScanStatus::New => relist(&ctx, &params.keys, None).await?,
        ScanStatus::Stored | ScanStatus::Revoked | ScanStatus::Accepted => {}
    }
    ctx.db()
        .set_scan_status(&params.keys, params.status.saved(), &reason)?;
    ctx.app.emit(None, AppEvent::ScanChanged);
    Ok(())
}

/// Thêm các giá trị vào danh sách bỏ qua của những workspace đang có chúng, hoặc bỏ ra khi `reason`
/// là `None`.
async fn relist(ctx: &Ctx, keys: &[String], reason: Option<&str>) -> Result<(), ApiError> {
    let salt = ctx.scan_salt()?;
    let known = ctx.db().workspaces()?;
    let mut places = vec![];
    for key in keys {
        places.extend(
            ctx.db()
                .scan_places(key)?
                .into_iter()
                .map(|row| (key.clone(), row)),
        );
    }
    let mut roots: Vec<(String, String)> = places
        .iter()
        .filter_map(|(_, row)| {
            let workspace = known.iter().find(|one| one.id == row.workspace)?;
            Some((workspace.id.clone(), workspace.path.clone()))
        })
        .collect();
    roots.sort();
    roots.dedup();
    let mut opened = vec![];
    let mut secrets = vec![];
    for (id, root) in roots {
        let there = ctx.at(Some(root)).await?;
        secrets.extend(there.known_secrets().await?);
        opened.push((id, there));
    }
    for (id, there) in opened {
        let scanner = there.secret_scanner_with(secrets.clone())?;
        let root = there.space()?.root.clone();
        let mut ignores = ignore::read(&root)?;
        let mut touched = vec![];
        for item in there.files(items).await? {
            let Item::Doc(item, doc) = item else { continue };
            if !places
                .iter()
                .any(|(_, row)| row.workspace == id && row.item == item)
            {
                continue;
            }
            for spot in spots(&scanner, &doc)? {
                let key = spot.key(&salt, &id, &item);
                if !keys.contains(&key) {
                    continue;
                }
                match reason {
                    Some(reason) => ignores.add(spot.value(), &spot.place(&item), reason),
                    None => ignores.remove(spot.value(), &spot.place(&item)),
                }
                touched.push(key);
            }
        }
        if reason.is_some() && touched.is_empty() {
            return Err(ApiError::new(
                ErrorCode::Conflict,
                "các chỗ này đã đổi từ lần quét trước. Quét lại rồi làm tiếp",
            ));
        }
        // Không có gì để bỏ ra thì không tạo file mới trong workspace.
        if reason.is_some() || root.join(IGNORE_FILE).exists() {
            ignore::write(&there, &root, &ignores)?;
        }
        ctx.db().set_scan_ignored(&id, &touched, reason.is_some())?;
    }
    Ok(())
}
