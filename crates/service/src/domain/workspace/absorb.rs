//! Chuyển mọi thứ trong khu nháp vào một workspace có sẵn, và trả về được.

mod data;
mod monitors;

use std::collections::{BTreeMap, BTreeSet};

use s1post_local::Handover;
use s1post_store::{Doc, GLOBALS, StoreError, VariableDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use self::data::DataCopy;
use super::scratch;
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::{
        cookies::{self, CookieSlot},
        grpc::carry,
        item::{move_whole, take_back},
        mock, monitor, presets,
    },
    values::Layer,
};

#[derive(Deserialize, TS)]
pub(super) struct Absorb {
    /// Thư mục của workspace nhận.
    to: String,
    collections: bool,
    environments: bool,
    datasets: bool,
    history: bool,
    drafts: bool,
}

/// Một lần chuyển phần tử, đủ để đưa về.
#[derive(Clone, Serialize, Deserialize, TS)]
struct MovedItems {
    created: Vec<String>,
    trash: Vec<String>,
}

/// Những gì đã chuyển. Giao diện giữ lại để hoàn tác.
#[derive(Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct Receipt {
    /// Thư mục của khu nháp và của workspace nhận.
    from: String,
    to: String,
    items: Vec<MovedItems>,
    monitors: Vec<String>,
    /// File dữ liệu của dataset đã chép sang.
    data: Vec<DataCopy>,
    /// File định nghĩa gRPC và code dùng chung của mock đã chép sang.
    files: Vec<String>,
    history: Vec<i64>,
    runs: Vec<i64>,
    drafts: Vec<String>,
    tokens: Vec<String>,
    /// Nháp mất collection định lưu vào vì collection ở lại: ID nháp và ID collection.
    orphaned: Vec<(String, String)>,
    environments: Vec<String>,
    /// Tên chủ của giá trị bí mật trước và sau khi chuyển.
    owners: Vec<(String, String)>,
    /// ID của những mock trước và sau khi chuyển.
    mocks: Vec<(String, String)>,
    /// Biến toàn cục đã thêm vào workspace nhận.
    globals: Vec<String>,
    /// Mẫu header đã thêm vào workspace nhận.
    presets: Vec<String>,
    cookies: Vec<CookieSlot>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct Absorbed {
    receipt: Receipt,
    /// Biến toàn cục trùng tên khác giá trị: workspace nhận giữ giá trị của nó.
    kept_globals: Vec<String>,
    /// File như vậy cùng chỗ khác nội dung: workspace nhận giữ bản của nó.
    kept_files: BTreeSet<String>,
}

/// Những gì trùng mà khác nên theo bản của workspace nhận.
#[derive(Default)]
struct Kept {
    globals: Vec<String>,
    files: BTreeSet<String>,
}

pub(super) fn refuse_running(ctx: &Ctx, workspace: &str) -> Result<(), ApiError> {
    if ctx.app.runs().is_busy(workspace) || monitor::is_running(&ctx.app, workspace)? {
        return Err(ApiError::refused(
            "the scratch space has an unfinished run. Stop it and try again",
        ));
    }
    Ok(())
}

pub(super) async fn everything(ctx: &Ctx, to: &str) -> Result<Absorbed, ApiError> {
    let params = Absorb {
        to: to.to_owned(),
        collections: true,
        environments: true,
        datasets: true,
        history: true,
        drafts: true,
    };
    move_out(ctx, params).await
}

pub(super) async fn absorb(ctx: Ctx, params: Absorb) -> Result<Absorbed, ApiError> {
    let _alone = ctx.app.scratch().lock().await;
    move_out(&ctx, params).await
}

/// Nơi gọi đã giữ khu nháp cho riêng mình.
async fn move_out(ctx: &Ctx, params: Absorb) -> Result<Absorbed, ApiError> {
    let row =
        scratch::current(ctx)?.ok_or_else(|| ApiError::not_found("the scratch space is empty"))?;
    let source = ctx.at(Some(row.path.clone())).await?;
    let target = ctx.at(Some(params.to.clone())).await?;
    if source.space()?.id == target.space()?.id {
        return Err(ApiError::invalid(
            "choose a workspace other than the scratch space",
        ));
    }
    refuse_running(ctx, &row.id)?;
    let mut receipt = Receipt {
        from: row.path,
        to: target.space()?.root.display().to_string(),
        ..Receipt::default()
    };
    match carry_over(&source, &target, &params, &mut receipt).await {
        Ok(kept) => {
            announce(&source, &target);
            Ok(Absorbed {
                receipt,
                kept_globals: kept.globals,
                kept_files: kept.files,
            })
        }
        Err(error) => {
            put_back(&source, &target, &receipt).await?;
            Err(error)
        }
    }
}

/// Đưa mọi thứ về khu nháp như trước lần chuyển.
pub(super) async fn unabsorb(ctx: Ctx, params: Unabsorb) -> Result<(), ApiError> {
    let _alone = ctx.app.scratch().lock().await;
    let receipt = params.receipt;
    let source = ctx.at(Some(receipt.from.clone())).await?;
    let target = ctx.at(Some(receipt.to.clone())).await?;
    let turned = |pairs: &[(String, String)]| {
        let pairs = pairs.iter();
        pairs.map(|(old, new)| (new.clone(), old.clone())).collect()
    };
    let moved: Vec<String> = receipt.mocks.iter().map(|(_, new)| new.clone()).collect();
    mock::stop_here(&target, &moved).await?;
    let back = Handover {
        history: receipt.history.clone(),
        runs: receipt.runs.clone(),
        monitors: receipt.monitors.clone(),
        drafts: receipt
            .drafts
            .iter()
            .map(|id| {
                let parent = receipt.orphaned.iter().find(|(draft, _)| draft == id);
                (id.clone(), parent.map(|(_, parent)| parent.clone().into()))
            })
            .collect(),
        tokens: receipt.tokens.clone(),
        environments: receipt.environments.clone(),
        owners: turned(&receipt.owners),
        mocks: turned(&receipt.mocks),
    };
    // File đứng trước vì dễ hỏng hơn, ví dụ khi thùng rác đã bị dọn: lúc đó lịch sử và nháp vẫn ở
    // cạnh những request của chúng.
    put_back(&source, &target, &receipt).await?;
    ctx.db()
        .hand_over(&target.space()?.id, &source.space()?.id, &back)?;
    announce(&source, &target);
    Ok(())
}

#[derive(Deserialize, TS)]
pub(super) struct Unabsorb {
    receipt: Receipt,
}

/// Bỏ khỏi workspace nhận những gì đã thêm, trừ phần nằm trong cơ sở dữ liệu vì phần đó đổi trong
/// một giao dịch.
async fn put_back(source: &Ctx, target: &Ctx, receipt: &Receipt) -> Result<(), ApiError> {
    let space = target.space()?;
    if !receipt.cookies.is_empty() {
        cookies::drop_slots(space.cookies(&target.app)?, &receipt.cookies);
        space.save_cookies(&target.app)?;
    }
    drop_globals(target, &receipt.globals).await?;
    monitors::put_back(source, target, &receipt.monitors).await?;
    presets::drop_added(target, &receipt.presets).await?;
    for moved in receipt.items.iter().rev() {
        take_back(source, target, &moved.created, &moved.trash).await?;
    }
    let from = source.space()?.root.clone();
    carry::take_back(from, space.root.clone(), receipt.files.clone()).await?;
    data::drop_copies(target, &receipt.data).await
}

fn announce(source: &Ctx, target: &Ctx) {
    source.emit(AppEvent::HistoryChanged);
    target.emit(AppEvent::HistoryChanged);
    target.emit(AppEvent::RunsChanged);
    source.emit(AppEvent::MonitorsChanged);
    target.emit(AppEvent::MonitorsChanged);
    target.emit(AppEvent::ValuesChanged {
        scopes: vec![GLOBALS.to_owned()],
    });
}

/// Những phần tử sắp chuyển, đọc trước khi chúng rời khu nháp.
struct Leaving {
    collections: Vec<String>,
    mocks: Vec<String>,
    environments: Vec<String>,
    datasets: Vec<String>,
    /// Gồm cả mọi thứ nằm bên trong.
    all: BTreeSet<String>,
}

fn leaving(files: &Workspace, params: &Absorb) -> Leaving {
    let pick = |wanted: bool, ids: &[String]| if wanted { ids.to_vec() } else { vec![] };
    let mut found = Leaving {
        collections: pick(params.collections, files.collections()),
        mocks: pick(params.collections, files.mocks()),
        environments: pick(params.environments, files.environments()),
        datasets: pick(params.datasets, files.datasets()),
        all: BTreeSet::new(),
    };
    let mut waiting: Vec<String> = [
        &found.collections,
        &found.mocks,
        &found.environments,
        &found.datasets,
    ]
    .into_iter()
    .flatten()
    .cloned()
    .collect();
    while let Some(id) = waiting.pop() {
        if let Ok(entry) = files.get(&id) {
            waiting.extend(entry.children.iter().cloned());
        }
        found.all.insert(id);
    }
    found
}

/// Ghi vào `receipt` từng việc đã làm, để hỏng ở bước nào cũng đưa về được.
async fn carry_over(
    source: &Ctx,
    target: &Ctx,
    params: &Absorb,
    receipt: &mut Receipt,
) -> Result<Kept, ApiError> {
    let mut kept = Kept::default();
    let wanted = Absorb {
        to: String::new(),
        ..*params
    };
    let leaving = source
        .files(move |files| Ok(leaving(files, &wanted)))
        .await?;
    // Environment đi trước, vì collection chỉ giữ những environment mà nơi nhận đã có.
    for ids in [&leaving.environments, &leaving.collections] {
        carry_items(source, target, ids, receipt, &mut kept.files).await?;
    }
    // Dừng trước thì `pm.state` được ghi nốt rồi mới đổi chủ.
    mock::stop_here(source, &leaving.mocks).await?;
    let mocks = carry_items(source, target, &leaving.mocks, receipt, &mut kept.files).await?;
    receipt.mocks = leaving.mocks.iter().cloned().zip(mocks).collect();
    let paths = data::copy_files(source, target, &leaving.datasets, &mut receipt.data).await?;
    let datasets = &leaving.datasets;
    let datasets = carry_items(source, target, datasets, receipt, &mut kept.files).await?;
    data::point_to(target, datasets, paths).await?;
    if params.collections {
        monitors::carry(source, target, receipt).await?;
    }
    kept.globals = add_globals(source, target, &mut receipt.globals).await?;
    receipt.presets = presets::carry(source, target).await?;
    let space = target.space()?;
    let drafts = source.space()?;
    receipt.cookies =
        cookies::add_missing(drafts.cookies(&source.app)?, space.cookies(&target.app)?);
    if !receipt.cookies.is_empty() {
        space.save_cookies(&target.app)?;
    }
    let (from, to) = (&source.space()?.id, &space.id);
    let db = source.db();
    let mut handover = Handover {
        owners: receipt.owners.clone(),
        monitors: receipt.monitors.clone(),
        environments: leaving.environments.clone(),
        mocks: receipt.mocks.clone(),
        ..Handover::default()
    };
    if params.history {
        handover.history = db.history_ids(from)?;
        handover.runs = db.run_ids(from)?;
    }
    if params.collections {
        let mut tokens = db.tokens(from)?;
        tokens.sort_by_key(|token| !token.active);
        handover.tokens = tokens.into_iter().map(|token| token.id).collect();
    }
    if params.drafts {
        let taken = db.drafts(to)?;
        let mut definitions = vec![];
        for (id, draft) in db.drafts(from)? {
            let is_unsaved = draft["saved"].is_null();
            if taken.contains_key(&id) || !(is_unsaved || leaving.all.contains(&id)) {
                continue;
            }
            let doc = Doc::deserialize(&draft["doc"]).ok();
            definitions.extend(doc.as_ref().and_then(carry::definition_of).cloned());
            let lost = draft["parent"]
                .as_str()
                .filter(|parent| !leaving.all.contains(*parent));
            if let Some(parent) = lost {
                receipt.orphaned.push((id.clone(), parent.to_owned()));
            }
            handover.drafts.push((id, lost.map(|_| Value::Null)));
        }
        // Nháp chưa lưu không nằm trong những phần tử vừa chuyển nên file của nó phải chép riêng.
        let roots = (source.space()?.root.clone(), space.root.clone());
        let carried = carry::carry(roots.0, roots.1, definitions, vec![]).await?;
        receipt.files.extend(carried.files);
        kept.files.extend(carried.kept);
    }
    db.hand_over(from, to, &handover)?;
    receipt.history = handover.history;
    receipt.runs = handover.runs;
    receipt.tokens = handover.tokens;
    receipt.drafts = handover.drafts.into_iter().map(|(id, _)| id).collect();
    receipt.environments = handover.environments;
    Ok(kept)
}

/// Trả về ID ở nơi nhận.
async fn carry_items(
    source: &Ctx,
    target: &Ctx,
    ids: &[String],
    receipt: &mut Receipt,
    kept_files: &mut BTreeSet<String>,
) -> Result<Vec<String>, ApiError> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let moved = move_whole(source, ids.to_vec(), &receipt.from, &receipt.to).await?;
    receipt.items.push(MovedItems {
        created: moved.created,
        trash: moved.trash,
    });
    receipt.files.extend(moved.files);
    kept_files.extend(moved.kept);
    for (old, new) in ids.iter().zip(&moved.ids) {
        receipt
            .owners
            .push((source.secret_owner(old)?, target.secret_owner(new)?));
    }
    Ok(moved.ids)
}

/// Các dòng khai báo biến toàn cục trong file.
fn declared(files: &Workspace) -> Vec<VariableDoc> {
    Layer::globals(files).variables
}

fn declare(files: &mut Workspace, variables: Vec<VariableDoc>) -> Result<(), StoreError> {
    let mut doc = files.get(GLOBALS)?.doc.as_ref().clone();
    if let Doc::Environment(doc) = &mut doc {
        doc.variables = variables;
    }
    files.save(GLOBALS, doc, None)?;
    Ok(())
}

/// Tên mọi biến toàn cục của một workspace, kể cả biến chỉ có giá trị trên máy này.
fn global_names(ctx: &Ctx, declared: &[VariableDoc]) -> Result<BTreeSet<String>, ApiError> {
    let local = ctx.db().local_values(&ctx.space()?.id, GLOBALS)?;
    let secrets = ctx.db().secrets(&ctx.secret_owner(GLOBALS)?)?;
    let local = local.into_iter().filter(|(_, value)| value.is_some());
    Ok(declared
        .iter()
        .map(|variable| variable.name.clone())
        .chain(local.map(|(name, _)| name))
        .chain(secrets.into_iter().map(|row| row.name))
        .collect())
}

/// Giá trị đang được dùng của từng biến toàn cục.
fn global_values(ctx: &Ctx, files: Vec<VariableDoc>) -> Result<BTreeMap<String, Value>, ApiError> {
    let layer = Layer {
        id: GLOBALS.to_owned(),
        name: String::new(),
        variables: files,
    };
    let merged = ctx.merge(&layer)?.scope.values.into_iter();
    let on = merged.filter(|variable| !variable.disabled);
    Ok(on.map(|variable| (variable.key, variable.value)).collect())
}

/// Thêm vào workspace nhận những biến toàn cục nó chưa có. Trả về tên những biến trùng mà khác giá
/// trị, nơi nhận giữ nguyên của nó.
async fn add_globals(
    source: &Ctx,
    target: &Ctx,
    added: &mut Vec<String>,
) -> Result<Vec<String>, ApiError> {
    let theirs = source.files(|files| Ok(declared(files))).await?;
    let ours = target.files(|files| Ok(declared(files))).await?;
    let known = global_names(target, &ours)?;
    let coming = global_names(source, &theirs)?;
    let new: BTreeSet<&String> = coming.difference(&known).collect();
    let old_values = global_values(target, ours)?;
    let new_values = global_values(source, theirs.clone())?;
    let kept = coming
        .iter()
        .filter(|name| known.contains(*name) && old_values.get(*name) != new_values.get(*name))
        .cloned()
        .collect();
    added.extend(new.iter().map(|name| (*name).clone()));
    let lines: Vec<VariableDoc> = theirs
        .into_iter()
        .filter(|variable| new.contains(&variable.name))
        .collect();
    if !lines.is_empty() {
        target
            .files(move |files| {
                let mut variables = declared(files);
                variables.extend(lines);
                declare(files, variables)
            })
            .await?;
    }
    let local = source.db().local_values(&source.space()?.id, GLOBALS)?;
    let owner = source.secret_owner(GLOBALS)?;
    for name in new {
        if let Some(Some(value)) = local.get(name) {
            target.set_value(GLOBALS, name, value, false)?;
        }
        if source.db().has_secret(&owner, name)? {
            let value = source.secret(GLOBALS, name)?.unwrap_or_default();
            target.set_value(GLOBALS, name, &value.into(), true)?;
        }
    }
    Ok(kept)
}

async fn drop_globals(target: &Ctx, names: &[String]) -> Result<(), ApiError> {
    if names.is_empty() {
        return Ok(());
    }
    let dropped = names.to_vec();
    target
        .files(move |files| {
            let mut variables = declared(files);
            variables.retain(|variable| !dropped.contains(&variable.name));
            declare(files, variables)
        })
        .await?;
    let owner = target.secret_owner(GLOBALS)?;
    for name in names {
        target
            .db()
            .forget_local_value(&target.space()?.id, GLOBALS, name)?;
        target.db().remove_secret(&owner, name)?;
    }
    Ok(())
}
