//! Thay chữ: xem trước, làm, rồi hoàn tác. Mỗi lần thay là một việc, hoặc xong hết hoặc không đổi gì.

use s1post_inspect::find::Finder;
use s1post_store::{Doc, Save, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    SearchScope,
    change::{Change, changes},
    problems::{ReplaceProblem, problems},
    source,
};
use crate::{ApiError, ctx::Ctx};

#[derive(Deserialize, TS)]
pub(super) struct ReplaceParams {
    pub scope: SearchScope,
    pub with: String,
    /// Dấu của kết quả người dùng đã xem.
    pub stamp: String,
    /// Những chỗ người dùng đã bỏ chọn.
    pub skip: Vec<SkippedItem>,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct SkippedItem {
    pub id: String,
    /// Không có là bỏ qua cả phần tử.
    pub hits: Option<Vec<HitPlace>>,
}

#[derive(Clone, PartialEq, Eq, Hash, Deserialize, TS)]
pub(super) struct HitPlace {
    pub pointer: String,
    pub from: u32,
}

#[derive(Serialize, TS)]
struct ReplaceWarning {
    id: String,
    name: String,
    problem: ReplaceProblem,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReplacePlan {
    hits: usize,
    /// Số phần tử sẽ ghi thẳng ra file.
    saved: usize,
    /// Số phần tử đang có thay đổi chưa lưu, chỉ đổi trong bản đang sửa.
    unsaved: usize,
    warnings: Vec<ReplaceWarning>,
    /// Những biến sẽ đổi tên ở nơi khai báo. Những nơi đang dùng chúng không đổi theo.
    renamed: Vec<RenamedVariable>,
}

#[derive(Serialize, TS)]
struct RenamedVariable {
    scope: String,
    from: String,
    to: String,
}

#[derive(Clone, Serialize, Deserialize, TS)]
struct ReplacedItem {
    id: String,
    doc: Doc,
}

/// Nội dung trước khi thay, kèm bản vừa ghi để biết sau đó có ai sửa tiếp không.
#[derive(Clone, Serialize, Deserialize, TS)]
struct ReplaceUndo {
    id: String,
    doc: Doc,
    revision: String,
}

#[derive(Serialize, TS)]
pub(super) struct Replaced {
    hits: usize,
    /// Bản đang sửa sau khi thay, để giao diện đưa vào tab đang mở.
    drafts: Vec<ReplacedItem>,
    undo: Vec<ReplaceUndo>,
}

pub(super) async fn plan(ctx: Ctx, params: ReplaceParams) -> Result<ReplacePlan, ApiError> {
    let finder = Finder::new(&params.scope.query.clone().into())?;
    let changes = ctx.files(move |files| {
        let sources = source::sources(files, &params.scope)?;
        Ok(changes(&params, &finder, &sources.list))
    });
    let changes = changes.await??;
    let warnings = changes.iter().flat_map(|change| {
        let name = change.before.name().to_owned();
        problems(change)
            .into_iter()
            .map(move |problem| ReplaceWarning {
                id: change.id.clone(),
                name: name.clone(),
                problem,
            })
    });
    let renamed = changes.iter().flat_map(|change| {
        let names = change.renamed.iter().cloned();
        names.map(|(from, to)| RenamedVariable {
            scope: change.id.clone(),
            from,
            to,
        })
    });
    Ok(ReplacePlan {
        warnings: warnings.collect(),
        hits: changes.iter().map(|change| change.hits).sum(),
        saved: changes.iter().filter(|change| !change.unsaved).count(),
        unsaved: changes.iter().filter(|change| change.unsaved).count(),
        renamed: renamed.collect(),
    })
}

pub(super) async fn replace(ctx: Ctx, params: ReplaceParams) -> Result<Replaced, ApiError> {
    let finder = Finder::new(&params.scope.query.clone().into())?;
    let work = move |files: &mut Workspace| {
        files.reload()?;
        let sources = source::sources(files, &params.scope)?;
        let changes = match changes(&params, &finder, &sources.list) {
            Ok(changes) => changes,
            Err(error) => return Ok(Err(error)),
        };
        let hits = changes.iter().map(|change| change.hits).sum();
        let (unsaved, saved): (Vec<_>, Vec<_>) =
            changes.into_iter().partition(|change| change.unsaved);
        let saves = saved.iter().map(|change| Save {
            id: change.id.clone(),
            doc: change.after.clone(),
            expected: change.revision.clone(),
        });
        let revisions = files.save_all(saves.collect())?;
        let undo = saved.into_iter().zip(revisions);
        Ok(Ok(Replaced {
            hits,
            drafts: unsaved
                .into_iter()
                .map(|Change { id, after, .. }| ReplacedItem { id, doc: after })
                .collect(),
            undo: undo
                .map(|(Change { id, before, .. }, revision)| ReplaceUndo {
                    id,
                    doc: before,
                    revision,
                })
                .collect(),
        }))
    };
    ctx.files(work).await?
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct RestoreParams {
    items: Vec<ReplaceUndo>,
    /// Vẫn đưa về phần còn lại khi có phần tử đã được sửa tiếp.
    skip_changed: bool,
}

#[derive(Serialize, TS)]
pub(super) struct Reverted {
    /// Số phần tử đã về như cũ.
    restored: usize,
    /// ID những phần tử đã được sửa hay bị xóa sau khi thay, nên không đụng tới.
    changed: Vec<String>,
}

/// Đưa các phần tử về nội dung trước khi thay. Có phần tử đã được sửa tiếp thì không làm gì mà chỉ
/// kể ra, trừ khi người gọi bảo bỏ qua.
pub(super) async fn restore(ctx: Ctx, params: RestoreParams) -> Result<Reverted, ApiError> {
    ctx.files(move |files| {
        files.reload()?;
        let is_same = |item: &ReplaceUndo| match files.get(&item.id) {
            Ok(entry) => entry.problem.is_none() && entry.revision == item.revision,
            Err(_) => false,
        };
        let (same, changed): (Vec<_>, Vec<_>) = params.items.into_iter().partition(is_same);
        let changed: Vec<String> = changed.into_iter().map(|item| item.id).collect();
        if !changed.is_empty() && !params.skip_changed {
            return Ok(Reverted {
                restored: 0,
                changed,
            });
        }
        let saves = same.into_iter().map(|item| Save {
            id: item.id,
            doc: item.doc,
            expected: Some(item.revision),
        });
        let restored = files.save_all(saves.collect())?.len();
        Ok::<_, StoreError>(Reverted { restored, changed })
    })
    .await
}
