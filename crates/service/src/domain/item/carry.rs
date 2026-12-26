//! Biến của collection khi phần tử dùng chúng sang một collection khác trong cùng workspace.

use std::collections::BTreeSet;

use s1post_dynamic::expression::uses_of;
use s1post_model::variable_names;
use s1post_store::{Doc, StoreError, VariableDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::transfer::LeftVariables;
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Biến đang được dùng của một collection mà phần tử sắp rời đi.
pub(super) struct Left {
    pub id: String,
    pub name: String,
    pub variables: Vec<VariableDoc>,
}

impl From<Left> for LeftVariables {
    fn from(left: Left) -> Self {
        Self {
            name: left.name,
            variables: left.variables.into_iter().map(|one| one.name).collect(),
        }
    }
}

/// Những biến đã chép sang collection mới, để hoàn tác thì bỏ lại đúng chúng.
#[derive(Serialize, Deserialize, TS)]
pub(super) struct Brought {
    scope: String,
    names: Vec<String>,
}

/// Các biến đang được dùng của những collection chứa `ids`, tính cả chữ chưa lưu.
pub(super) async fn used_by(ctx: &Ctx, ids: Vec<String>) -> Result<Vec<Left>, ApiError> {
    let drafts = ctx.db().drafts(&ctx.space()?.id)?;
    ctx.files(move |files| {
        let mut text = String::new();
        for id in &ids {
            files.tree(id)?.visit(&mut |one| {
                text += &serde_json::to_string(one.doc.as_ref()).unwrap_or_default();
                if let Some(draft) = drafts.get(&one.id) {
                    text += &draft.to_string();
                }
            });
        }
        used(files, &ids, &text)
    })
    .await
}

/// Các biến của những collection chứa `ids` mà `text` dùng tới, kể cả biến chỉ được dùng qua giá
/// trị của biến khác.
pub(super) fn used(files: &Workspace, ids: &[String], text: &str) -> Result<Vec<Left>, StoreError> {
    let mut found = vec![];
    for id in files.collections() {
        let is_home = |one: &String| {
            let line = files.lineage(one);
            line.iter().skip(1).any(|above| above.id == *id)
        };
        if let Doc::Collection(doc) = files.get(id)?.doc.as_ref()
            && ids.iter().any(is_home)
        {
            let mut text = text.to_owned();
            let mut names = BTreeSet::new();
            loop {
                let more: Vec<&VariableDoc> = doc
                    .variables
                    .iter()
                    .filter(|one| one.enabled && !names.contains(&one.name))
                    .filter(|one| mentions(&text, &one.name))
                    .collect();
                if more.is_empty() {
                    break;
                }
                for one in more {
                    names.insert(one.name.clone());
                    text += &one.value.as_ref().map(Value::to_string).unwrap_or_default();
                }
            }
            let mut variables: Vec<VariableDoc> = vec![];
            // Cùng tên thì dòng sau thắng.
            for one in doc.variables.iter().filter(|one| one.enabled) {
                if names.contains(&one.name) {
                    variables.retain(|kept| kept.name != one.name);
                    variables.push(one.clone());
                }
            }
            if !variables.is_empty() {
                found.push(Left {
                    id: id.clone(),
                    name: doc.name.clone(),
                    variables,
                });
            }
        }
    }
    Ok(found)
}

/// Bỏ khỏi `left` những gì collection chứa `into` đã có, và chính collection đó.
pub(super) async fn missing_in(
    ctx: &Ctx,
    into: &str,
    mut left: Vec<Left>,
) -> Result<(String, Vec<Left>), ApiError> {
    let into = into.to_owned();
    let (scope, mut known) = ctx
        .files(move |files| {
            let line = files.lineage(&into);
            let scope = line.last().map(|entry| entry.id.clone()).unwrap_or(into);
            let Doc::Collection(doc) = files.get(&scope)?.doc.as_ref() else {
                return Ok((scope, BTreeSet::new()));
            };
            let declared = doc.variables.iter().filter(|one| one.enabled);
            let known = declared.map(|one| one.name.clone()).collect();
            Ok((scope, known))
        })
        .await?;
    let space = ctx.space()?.id.clone();
    let values = ctx.db().local_values(&space, &scope)?.into_iter();
    known.extend(values.map(|(name, _)| name));
    let secrets = ctx.db().secrets(&ctx.secret_owner(&scope)?)?.into_iter();
    known.extend(secrets.map(|row| row.name));
    left.retain(|one| one.id != scope);
    for one in &mut left {
        // Hai collection cũ có biến cùng tên thì chỉ lấy của cái đứng trước.
        one.variables
            .retain(|variable| known.insert(variable.name.clone()));
    }
    left.retain(|one| !one.variables.is_empty());
    Ok((scope, left))
}

/// Chép khai báo cùng giá trị riêng của máy này sang `scope`. Hỏng thì không để lại gì ở đó.
pub(super) async fn bring(ctx: &Ctx, scope: String, left: Vec<Left>) -> Result<Brought, ApiError> {
    let names: Vec<String> = left
        .iter()
        .flat_map(|one| one.variables.iter().map(|variable| variable.name.clone()))
        .collect();
    if let Err(error) = write(ctx, &scope, left).await {
        // Chưa chỗ nào ở nơi nhận có những tên này, nên bỏ hết là trả nó về như cũ.
        forget_values(ctx, &scope, &names)?;
        return Err(error);
    }
    ctx.emit(AppEvent::ValuesChanged {
        scopes: vec![scope.clone()],
    });
    Ok(Brought { scope, names })
}

/// Khai báo ghi sau cùng, nên hỏng ở đâu thì file của collection cũng còn nguyên.
async fn write(ctx: &Ctx, scope: &str, left: Vec<Left>) -> Result<(), ApiError> {
    let space = ctx.space()?.id.clone();
    for one in &left {
        let values = ctx.db().local_values(&space, &one.id)?;
        let owner = ctx.secret_owner(&one.id)?;
        let secrets = ctx.db().secrets(&owner)?;
        for variable in &one.variables {
            let name = &variable.name;
            if let Some((_, value)) = values.iter().find(|(known, _)| *known == name) {
                ctx.db()
                    .set_local_value(&space, scope, name, value.as_ref())?;
            }
            if secrets.iter().any(|row| row.name == *name)
                && let Some(value) = ctx.db().secret(ctx.app.key()?, &owner, name)?
            {
                ctx.set_value(scope, name, &Value::String(value), true)?;
            }
        }
    }
    let added: Vec<VariableDoc> = left.into_iter().flat_map(|one| one.variables).collect();
    let target = scope.to_owned();
    ctx.files(move |files| {
        let mut doc = files.get(&target)?.doc.as_ref().clone();
        if let Doc::Collection(collection) = &mut doc {
            collection.variables.extend(added);
            files.save(&target, doc, None)?;
        }
        Ok(())
    })
    .await
}

fn forget_values(ctx: &Ctx, scope: &str, names: &[String]) -> Result<(), ApiError> {
    let space = ctx.space()?.id.clone();
    let owner = ctx.secret_owner(scope)?;
    for name in names {
        ctx.db().forget_local_value(&space, scope, name)?;
        ctx.db().remove_secret(&owner, name)?;
    }
    Ok(())
}

/// Bỏ những biến đã chép sang khi hoàn tác việc chuyển.
pub(super) async fn take_out(ctx: &Ctx, brought: Brought) -> Result<(), ApiError> {
    let Brought { scope, names } = brought;
    forget_values(ctx, &scope, &names)?;
    let target = scope.clone();
    ctx.files(move |files| {
        // Collection đã bị xóa sau khi chuyển thì không còn gì để bỏ.
        let Ok(entry) = files.get(&target) else {
            return Ok(());
        };
        let mut doc = entry.doc.as_ref().clone();
        if let Doc::Collection(collection) = &mut doc {
            for name in &names {
                let last = collection
                    .variables
                    .iter()
                    .rposition(|one| one.name == *name);
                if let Some(at) = last {
                    collection.variables.remove(at);
                }
            }
            files.save(&target, doc, None)?;
        }
        Ok(())
    })
    .await?;
    ctx.emit(AppEvent::ValuesChanged {
        scopes: vec![scope],
    });
    Ok(())
}

/// `text` là JSON, nên dấu nháy kép trong script đã thành `\"`.
pub(super) fn mentions(text: &str, name: &str) -> bool {
    let quoted = || {
        [
            format!("'{name}'"),
            format!("`{name}`"),
            format!("\\\"{name}\\\""),
        ]
        .iter()
        .any(|form| text.contains(form.as_str()))
    };
    // Tên còn đứng được trong biểu thức, như `{{tên | upper}}` hay làm tham số của một hàm.
    !name.is_empty()
        && (variable_names(text).any(|token| !uses_of(token, name).is_empty()) || quoted())
}
