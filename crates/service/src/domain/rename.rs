//! Đổi tên một biến ở nơi khai báo và mọi chỗ đang dùng nó, như một việc: xong hết hoặc không đổi gì.

mod reach;
mod text;
mod undo;
mod work;

use std::collections::HashMap;

use s1post_store::{Doc, Kind, Save, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx, route::Route};
use reach::{Asked, Drafts, Reach};
pub(crate) use undo::Renames;
use undo::Undo;
use work::{VariableUse, look};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("variables.uses", uses),
        Route::new("variables.rename", rename),
        Route::new("variables.undoRename", undo::undo),
    ]
}

/// Bản đang sửa của một phần tử, dùng thay cho bản trong file.
#[derive(Clone, Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct EditedDoc {
    id: String,
    doc: Doc,
    /// Chỗ sẽ lưu, khi phần tử chưa có file.
    parent: Option<String>,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct RenameVariable {
    /// Nơi khai báo biến: environment, collection hoặc `globals`.
    scope: String,
    name: String,
    /// Tên mới. Chưa có thì chỉ tìm nơi dùng.
    to: Option<String>,
    /// Những nơi khác cũng có biến cùng tên mà người dùng chọn đổi luôn.
    others: Vec<String>,
    drafts: Vec<EditedDoc>,
}

#[derive(Serialize, TS)]
struct UsedItem {
    id: String,
    kind: Kind,
    name: String,
    path: Vec<String>,
    method: Option<String>,
    /// Có thay đổi chưa lưu; bản đang sửa cũng được đổi theo.
    unsaved: bool,
    uses: Vec<VariableUse>,
}

#[derive(Serialize, TS)]
struct SameName {
    scope: String,
    name: String,
    kind: Kind,
}

#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VariableUses {
    items: Vec<UsedItem>,
    total: usize,
    /// Số giá trị trên máy này nhắc tới biến. Chúng không nằm trong file.
    local: usize,
    /// Những nơi khác có biến cùng tên và có chung chỗ dùng. Chúng không tự đổi theo.
    others: Vec<SameName>,
    /// Tên những nơi đang đổi mà đã có biến mang tên mới. Có thì không đổi được.
    taken: Vec<String>,
    /// Tên những nơi khác đã có biến mang tên mới.
    clashes: Vec<String>,
    /// Tên những phần tử có script gọi biến bằng tên chỉ biết lúc chạy.
    unsure: Vec<String>,
    /// Tên những phần tử có file hỏng nên không tìm được.
    unread: Vec<String>,
}

fn asked(params: RenameVariable) -> (Vec<String>, String, Option<String>, Drafts) {
    let mut scopes = vec![params.scope];
    scopes.extend(params.others);
    let drafts = params.drafts.into_iter();
    let drafts = drafts.map(|draft| (draft.id, (draft.doc, draft.parent)));
    (scopes, params.name, params.to, drafts.collect())
}

async fn uses(ctx: Ctx, params: RenameVariable) -> Result<VariableUses, ApiError> {
    let (scopes, name, to, drafts) = asked(params);
    let wanted = name.clone();
    let held = match &to {
        Some(to) => held_values(&ctx, &scopes, &name, to)?,
        None => vec![],
    };
    let (mut result, layers) = ctx
        .files(move |files| {
            let asked = Asked {
                scopes: &scopes,
                name: &name,
                to: to.as_deref(),
                held: &held,
                drafts: &drafts,
            };
            let reach = asked.reach(files)?;
            let layers = value_places(&reach);
            Ok((list(files, &asked, reach), layers))
        })
        .await?;
    result.local = local_uses(&ctx, &layers, &wanted)?.len();
    result.total += result.local;
    Ok(result)
}

fn list(files: &Workspace, asked: &Asked<'_>, reach: Reach) -> VariableUses {
    let mut result = VariableUses {
        taken: reach.taken,
        clashes: reach.clashes,
        ..VariableUses::default()
    };
    for spot in &reach.spots {
        let draft = asked.drafts.get(&spot.id).map(|(doc, _)| doc);
        let entry = files.get(&spot.id).ok();
        if draft.is_none() && entry.is_some_and(|entry| entry.problem.is_some()) {
            result
                .unread
                .extend(entry.map(|entry| entry.doc.name().to_owned()));
            continue;
        }
        let Some(doc) = draft.or(entry.map(|entry| entry.doc.as_ref())) else {
            continue;
        };
        let found = look(doc, spot, asked.name, None, reach.scopes);
        if found.unsure {
            result.unsure.push(doc.name().to_owned());
        }
        if found.uses.is_empty() {
            continue;
        }
        result.total += found.uses.len();
        result.items.push(UsedItem {
            id: spot.id.clone(),
            kind: spot.kind,
            name: doc.name().to_owned(),
            path: spot.path.clone(),
            method: match doc {
                Doc::Request(doc) => Some(doc.method.clone()),
                _ => None,
            },
            unsaved: draft.is_some(),
            uses: found.uses,
        });
    }
    let same = reach.twins.into_iter().map(|twin| SameName {
        scope: twin.id,
        name: twin.name,
        kind: twin.kind,
    });
    result.others = same.collect();
    result
}

/// ID những nơi mà giá trị riêng của máy có thể nhắc tới biến này.
fn value_places(reach: &Reach) -> Vec<String> {
    let holds = |kind| matches!(kind, Kind::Collection | Kind::Environment);
    let spots = reach.spots.iter();
    let spots = spots.filter(|spot| spot.sees && holds(spot.kind));
    spots.map(|spot| spot.id.clone()).collect()
}

/// Nơi chứa, tên và giá trị của những biến mà giá trị trên máy này có `{{name}}`.
fn local_uses(
    ctx: &Ctx,
    places: &[String],
    name: &str,
) -> Result<Vec<(String, String, String)>, ApiError> {
    let space = &ctx.space()?.id;
    let mut found = vec![];
    for place in places {
        for (own, value) in ctx.db().local_values(space, place)? {
            if let Some(Value::String(value)) = value
                && !text::in_template(&value, name).is_empty()
            {
                found.push((place.clone(), own, value));
            }
        }
    }
    Ok(found)
}

#[derive(Serialize, TS)]
struct SavedCopy {
    doc: Doc,
    revision: String,
}

/// Một phần tử vừa đổi, để giao diện đưa vào tab đang mở.
#[derive(Serialize, TS)]
struct RenamedItem {
    id: String,
    /// Bản đang sửa sau khi đổi. `null` khi phần tử không có gì chưa lưu.
    draft: Option<Doc>,
    /// Bản vừa ghi ra file. `null` khi phần tử chưa có file.
    saved: Option<SavedCopy>,
}

#[derive(Serialize, TS)]
struct Renamed {
    items: Vec<RenamedItem>,
    /// Số chỗ đã đổi, không tính nơi khai báo.
    total: usize,
    /// Gửi lại bằng `variables.undoRename` để hoàn tác.
    undo: String,
}

fn check(name: &str) -> Result<(), ApiError> {
    let reason = if name.trim().is_empty() {
        "tên biến đang trống"
    } else if name.trim() != name {
        "tên biến không được có khoảng trắng ở hai đầu"
    } else if name.contains(['{', '}', '|', '\n']) {
        "tên biến không được có dấu { } hay |"
    } else if name.starts_with(['$', '?']) {
        "tên biến không được bắt đầu bằng $ hay ?, vì đó là cách viết của biến có sẵn"
    } else {
        return Ok(());
    };
    Err(ApiError::invalid(reason))
}

/// Tài liệu trước và sau khi đổi tên.
struct Change {
    id: String,
    file: Option<(Doc, Doc, String)>,
    draft: Option<(Doc, Doc)>,
    uses: usize,
}

fn changes(
    files: &Workspace,
    asked: &Asked<'_>,
    to: &str,
) -> Result<(Vec<Change>, Vec<String>), ApiError> {
    let reach = asked.reach(files)?;
    if let Some(place) = reach.taken.first() {
        return Err(ApiError::refused(format!(
            "{place} đã có biến tên {to}, hãy chọn tên khác"
        )));
    }
    let mut changes = vec![];
    for spot in &reach.spots {
        let turn = |doc: &Doc| -> Result<Option<(Doc, usize)>, ApiError> {
            let found = look(doc, spot, asked.name, Some(to), reach.scopes);
            let uses = found.uses.len();
            let after = found.apply(doc)?;
            Ok((after != *doc).then_some((after, uses)))
        };
        let entry = files.get(&spot.id).ok();
        let entry = entry.filter(|entry| entry.problem.is_none());
        let file = match entry {
            Some(entry) => turn(&entry.doc)?.map(|(after, uses)| {
                let before = entry.doc.as_ref().clone();
                ((before, after, entry.revision.clone()), uses)
            }),
            None => None,
        };
        let draft = match asked.drafts.get(&spot.id) {
            Some((doc, _)) => turn(doc)?.map(|(after, uses)| ((doc.clone(), after), uses)),
            None => None,
        };
        let uses = draft.as_ref().map(|(_, uses)| *uses);
        let uses = uses.or(file.as_ref().map(|(_, uses)| *uses));
        if let Some(uses) = uses {
            changes.push(Change {
                id: spot.id.clone(),
                file: file.map(|(file, _)| file),
                draft: draft.map(|(draft, _)| draft),
                uses,
            });
        }
    }
    Ok((changes, value_places(&reach)))
}

async fn rename(ctx: Ctx, params: RenameVariable) -> Result<Renamed, ApiError> {
    let (scopes, name, to, drafts) = asked(params);
    let to = to.ok_or_else(|| ApiError::invalid("chưa có tên mới"))?;
    check(&to)?;
    if to == name {
        return Err(ApiError::invalid("tên mới giống hệt tên cũ"));
    }
    let held = held_values(&ctx, &scopes, &name, &to)?;
    let (old, new, places) = (name.clone(), to.clone(), scopes.clone());
    let done = ctx.files(move |files| {
        files.reload()?;
        let asked = Asked {
            scopes: &places,
            name: &old,
            to: Some(&new),
            held: &held,
            drafts: &drafts,
        };
        let (changes, layers) = match changes(files, &asked, &new) {
            Ok(found) => found,
            Err(error) => return Ok(Err(error)),
        };
        let revisions = save(files, &changes)?;
        Ok(Ok((changes, layers, revisions)))
    });
    let (changes, layers, revisions) = done.await??;
    let mut undo = Undo::new(&scopes, &name, &to);
    let total = changes.iter().map(|change| change.uses).sum::<usize>();
    let mut items = vec![];
    for change in changes {
        let mut item = RenamedItem {
            id: change.id.clone(),
            draft: None,
            saved: None,
        };
        if let Some((before, after, _)) = change.file {
            let revision = revisions.get(&change.id).cloned().unwrap_or_default();
            undo.file(&change.id, before, revision.clone());
            item.saved = Some(SavedCopy {
                doc: after,
                revision,
            });
        }
        if let Some((before, after)) = change.draft {
            undo.draft(&change.id, before, after.clone());
            item.draft = Some(after);
        }
        items.push(item);
    }
    let local = move_values(&ctx, &scopes, &layers, &name, &to, &mut undo);
    if let Err(error) = local {
        // File đã đổi mà giá trị trên máy thì chưa: đưa mọi thứ về như cũ rồi mới báo.
        undo.restore(&ctx, &HashMap::new()).await?;
        return Err(error);
    }
    ctx.emit(AppEvent::ValuesChanged { scopes: layers });
    let kept = undo.uses_local();
    let id = ctx.space()?.renames.keep(undo);
    Ok(Renamed {
        items,
        total: total + kept,
        undo: id,
    })
}

/// Bản mới của từng phần tử đã ghi, theo ID.
fn save(files: &mut Workspace, changes: &[Change]) -> Result<HashMap<String, String>, StoreError> {
    let saves: Vec<Save> = changes
        .iter()
        .filter_map(|change| {
            let (_, after, revision) = change.file.as_ref()?;
            Some(Save {
                id: change.id.clone(),
                doc: after.clone(),
                expected: Some(revision.clone()),
            })
        })
        .collect();
    let ids: Vec<String> = saves.iter().map(|save| save.id.clone()).collect();
    Ok(ids.into_iter().zip(files.save_all(saves)?).collect())
}

/// Những nơi mà giá trị dưới tên `to` sẽ mất nếu biến `from` mang tên đó. File không nhắc tới chúng nên
/// chỉ tìm trong tài liệu thì không thấy.
fn held_values(
    ctx: &Ctx,
    scopes: &[String],
    from: &str,
    to: &str,
) -> Result<Vec<String>, ApiError> {
    let db = ctx.db();
    let space = &ctx.space()?.id;
    let mut held = vec![];
    for scope in scopes {
        let own = |name| Ok::<_, ApiError>(db.local_value(space, scope, name)?.flatten());
        let kept = own(to)?;
        let owner = ctx.secret_owner(scope)?;
        let is_held = (kept.is_some() && kept != own(from)?)
            || (db.has_secret(&owner, to)? && {
                let key = ctx.app.key()?;
                db.secret(key, &owner, to)? != db.secret(key, &owner, from)?
            });
        if is_held {
            held.push(scope.clone());
        }
    }
    Ok(held)
}

/// Giá trị riêng của máy đi theo tên mới, và `{{tên cũ}}` nằm trong chúng cũng đổi.
fn move_values(
    ctx: &Ctx,
    scopes: &[String],
    layers: &[String],
    name: &str,
    to: &str,
    undo: &mut Undo,
) -> Result<(), ApiError> {
    let space = ctx.space()?.id.clone();
    for scope in scopes {
        move_value(ctx, scope, name, to)?;
    }
    for (scope, own, value) in local_uses(ctx, layers, name)? {
        let uses = text::in_template(&value, name);
        let after = text::renamed(&value, &uses, to);
        let new = Value::from(after.as_str());
        ctx.db().set_local_value(&space, &scope, &own, Some(&new))?;
        undo.value(scope, own, value, after);
    }
    Ok(())
}

fn move_value(ctx: &Ctx, scope: &str, from: &str, to: &str) -> Result<(), ApiError> {
    let db = ctx.db();
    let space = ctx.space()?.id.clone();
    if let Some(value) = db.local_value(&space, scope, from)? {
        db.set_local_value(&space, scope, to, value.as_ref())?;
        db.forget_local_value(&space, scope, from)?;
    } else {
        // Dấu "script đã xóa biến này" của một biến cũ cùng tên sẽ làm biến vừa đổi tên mất giá trị.
        db.forget_local_value(&space, scope, to)?;
    }
    let owner = ctx.secret_owner(scope)?;
    let row = db.secrets(&owner)?.into_iter().find(|row| row.name == from);
    if let Some(row) = row
        && let Some(value) = db.secret(ctx.app.key()?, &owner, from)?
    {
        db.put_secret(ctx.app.key()?, &owner, to, &value, &row.info)?;
        db.remove_secret(&owner, from)?;
    }
    Ok(())
}

fn conflict(names: &[String], undo: &Undo) -> ApiError {
    let (from, to) = undo.names();
    ApiError::new(
        ErrorCode::Conflict,
        format!(
            "{} đã được sửa tiếp sau khi đổi tên nên không hoàn tác được. Muốn quay lại thì đổi tên {to} thành {from}",
            names.join(", ")
        ),
    )
}
