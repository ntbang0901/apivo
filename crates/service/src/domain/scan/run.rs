//! Quét cả workspace trên máy này.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

use s1post_local::{ScanPlaceRow, ScanSeen, WorkspaceRow};
use s1post_scan::{Confidence, Context, Ignores, Scanner, walk};
use s1post_store::{Doc, MANIFEST, StoreError, Workspace, mock_files_at_run};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    ignore,
    sources::entries,
    spots::{Spot, spots, spots_in_comments, spots_in_text},
};
use crate::{ApiError, AppEvent, ctx::Ctx};

pub(super) fn confidence_text(confidence: Confidence) -> &'static str {
    match confidence {
        Confidence::Low => "low",
        Confidence::Medium => "medium",
        Confidence::High => "high",
        Confidence::Certain => "certain",
    }
}

/// Những workspace trong danh sách của app mà thư mục còn đó.
pub(super) fn machine(ctx: &Ctx) -> Result<Vec<WorkspaceRow>, ApiError> {
    let mut rows = ctx.db().workspaces()?;
    rows.retain(|row| {
        row.listed && row.archived_at.is_none() && Path::new(&row.path).join("s1post.yaml").exists()
    });
    Ok(rows)
}

/// Một phần tử cần quét.
pub(super) struct Item {
    pub id: String,
    /// Tính từ thư mục workspace.
    path: String,
    content: Content,
}

enum Content {
    /// Phần tử, cùng nguyên văn file của nó để xét chú thích.
    Doc(Box<Doc>, String),
    /// File hỏng thì quét nguyên văn, vì khóa trong đó vẫn lộ.
    Text(String),
}

impl Item {
    pub fn spots(&self, scanner: &Scanner) -> Result<Vec<Spot>, ApiError> {
        match &self.content {
            Content::Doc(doc, text) => {
                let mut found = spots(scanner, doc)?;
                found.extend(spots_in_comments(scanner, text, doc)?);
                Ok(found)
            }
            Content::Text(text) => Ok(spots_in_text(scanner, &self.path, text)),
        }
    }

    /// File không phải phần tử nào, nên được gọi bằng đường dẫn.
    fn is_plain(&self) -> bool {
        self.id == self.path
    }

    /// Cách gọi một chỗ trong danh sách bỏ qua. Chỗ không thuộc ô nào thì gọi theo file.
    pub fn place(&self, spot: &Spot) -> String {
        let is_in_doc = !spot.pointer.is_empty();
        spot.place(if is_in_doc { &self.id } else { &self.path })
    }

    fn name(&self) -> &str {
        match &self.content {
            Content::Doc(doc, _) => doc.name(),
            Content::Text(_) => "",
        }
    }

    /// Chỗ trong một mẫu header thì gọi theo tên mẫu.
    fn name_of<'a>(&'a self, spot: &'a Spot) -> &'a str {
        if spot.preset.is_empty() {
            self.name()
        } else {
            &spot.preset
        }
    }
}

pub(super) fn items(files: &mut Workspace) -> Result<Vec<Item>, StoreError> {
    files.reload()?;
    let root = files.root().to_owned();
    let found = entries(files)?.into_iter().filter_map(|(id, entry)| {
        let text = fs::read_to_string(&entry.path);
        let content = if entry.problem.is_none() {
            let text = text.unwrap_or_default();
            Content::Doc(Box::new(entry.doc.as_ref().clone()), text)
        } else {
            Content::Text(text.ok()?)
        };
        let inside = entry.path.strip_prefix(&root).unwrap_or(&entry.path);
        let parts: Vec<_> = inside.iter().map(|part| part.to_string_lossy()).collect();
        Some(Item {
            id,
            path: parts.join("/"),
            content,
        })
    });
    let mut found: Vec<Item> = found.collect();
    // Không phải phần tử, nhưng cả nhóm dùng chung mẫu header trong đó.
    if let Ok(text) = fs::read_to_string(root.join(MANIFEST)) {
        found.push(Item {
            id: MANIFEST.to_owned(),
            path: MANIFEST.to_owned(),
            content: Content::Text(text),
        });
    }
    found.extend(loose_code(files)?);
    Ok(found)
}

/// Code mà mock nạp được nhưng không phải ô nào của nó: `mocks/_lib` và file `.js` nằm khác chỗ.
fn loose_code(files: &Workspace) -> Result<Vec<Item>, StoreError> {
    let root = files.root();
    let mut paths = BTreeSet::new();
    for id in files.mocks() {
        let yaml = &files.get(id)?.path;
        let nearby = mock_files_at_run(yaml.parent().unwrap_or(yaml)).into_iter();
        let nearby = nearby.map(|(path, ..)| path);
        paths.extend(nearby.filter(|path| path.extension().is_some_and(|end| end == "js")));
    }
    let read = |path: PathBuf| {
        let text = fs::read_to_string(&path).ok()?;
        let inside = path.strip_prefix(root).ok()?.iter();
        let inside: Vec<_> = inside.map(|part| part.to_string_lossy()).collect();
        let path = inside.join("/");
        Some(Item {
            id: path.clone(),
            path,
            content: Content::Text(text),
        })
    };
    Ok(paths.into_iter().filter_map(read).collect())
}

/// Tên workspace và mọi chuỗi trong các phần tử của nó, để thử mẫu.
pub(super) async fn strings(ctx: &Ctx, root: String) -> Result<(String, Vec<String>), ApiError> {
    let there = ctx.at(Some(root.clone())).await?;
    let id = there.space()?.id.clone();
    let name = ctx.db().workspace(&id)?.map_or(root, |row| row.name);
    let mut texts = vec![];
    for item in there.files(items).await? {
        match item.content {
            Content::Doc(doc, _) => {
                let value = serde_json::to_value(&doc).unwrap_or_default();
                walk(&value, &mut |piece| texts.push(piece.text.to_owned()));
            }
            Content::Text(text) => texts.push(text),
        }
    }
    Ok((name, texts))
}

/// Tên phần tử hay tên ô có thể chính là khóa vừa dán nhầm.
fn hidden_name(scanner: &Scanner, name: &str) -> String {
    let mut shown = name.to_owned();
    for found in scanner.scan(name, Context::Text).into_iter().rev() {
        shown.replace_range(found.range, &found.masked);
    }
    shown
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
        for spot in item.spots(scanner)? {
            seen.push(ScanSeen {
                value: spot.key(salt, workspace, &item.id),
                rule: spot.finding.rule.to_owned(),
                label: spot.finding.label.clone(),
                confidence: confidence_text(spot.finding.confidence).to_owned(),
                masked: spot.finding.masked.clone(),
                place: ScanPlaceRow {
                    workspace: workspace.to_owned(),
                    item: item.id.clone(),
                    start: spot.from,
                    stop: spot.to,
                    name: hidden_name(scanner, item.name_of(&spot)),
                    ignored: ignores.covers(spot.value(), &item.place(&spot)),
                    field: hidden_name(scanner, &spot.field),
                    pointer: spot.pointer,
                },
            });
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
                workspace: id.clone(),
            },
        );
        let found = there.files(items).await?;
        let scanner = there.secret_scanner_with(known.clone())?;
        let ignores = ignore::read(&there.space()?.root).unwrap_or_else(|error| {
            summary.failed.push(format!("{name}: {}", error.message));
            Ignores::default()
        });
        let (salt, workspace) = (salt.clone(), id.clone());
        let elements = found.iter().filter(|item| !item.is_plain()).count();
        let work = move || {
            scan_items(&scanner, &ignores, &salt, &workspace, &found).map(|seen| (elements, seen))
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
