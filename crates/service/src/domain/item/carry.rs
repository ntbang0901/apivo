//! Biến của collection khi phần tử dùng chúng sang một collection khác trong cùng workspace.

use std::collections::{BTreeSet, HashMap, HashSet};

use s1post_dynamic::expression::Expression;
use s1post_model::variable_names;
use s1post_store::{Doc, Entry, StoreError, VariableDoc, Workspace};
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

/// Những collection đang chứa `ids`.
pub(super) fn homes(files: &Workspace, ids: &[String]) -> Result<Vec<Entry>, StoreError> {
    let is_home = |id: &str| {
        ids.iter().any(|one| {
            let line = files.lineage(one);
            line.iter().skip(1).any(|above| above.id == id)
        })
    };
    let found = files.collections().iter().filter(|id| is_home(id));
    found.map(|id| files.get(id).cloned()).collect()
}

/// Các biến đang được dùng của những collection chứa `ids`, tính cả chữ chưa lưu.
pub(super) async fn used_by(ctx: &Ctx, ids: Vec<String>) -> Result<Vec<Left>, ApiError> {
    let drafts = ctx.db().drafts(&ctx.space()?.id)?;
    let (homes, text) = ctx
        .files(move |files| {
            let mut text = String::new();
            for id in &ids {
                files.tree(id)?.visit(&mut |one| {
                    text += &serde_json::to_string(one.doc.as_ref()).unwrap_or_default();
                    if let Some(draft) = drafts.get(&one.id) {
                        text += &draft.to_string();
                    }
                });
            }
            Ok((homes(files, &ids)?, text))
        })
        .await?;
    ctx.blocking(move |ctx| used(ctx, &homes, &text)).await
}

/// Các biến của `homes` mà `text` dùng tới, kể cả biến chỉ được dùng qua giá trị của biến khác.
pub(super) fn used(ctx: &Ctx, homes: &[Entry], text: &str) -> Result<Vec<Left>, ApiError> {
    let space = &ctx.space()?.id;
    let mut left = vec![];
    for home in homes {
        let Doc::Collection(doc) = home.doc.as_ref() else {
            continue;
        };
        let mut values: HashMap<&str, String> = HashMap::new();
        for one in doc.variables.iter().filter(|one| one.enabled) {
            // Cùng tên thì dòng sau thắng.
            let value = one.value.as_ref().map(Value::to_string);
            values.insert(&one.name, value.unwrap_or_default());
        }
        for (name, value) in ctx.db().local_values(space, &home.id)? {
            if let Some(known) = values.get_mut(name.as_str()) {
                *known += &value.map(|one| one.to_string()).unwrap_or_default();
            }
        }
        let names: HashSet<&str> = values.keys().copied().collect();
        let mut found = mentioned(text, &names);
        let mut unread: Vec<&str> = found.iter().copied().collect();
        while let Some(name) = unread.pop() {
            for more in mentioned(&values[name], &names) {
                if found.insert(more) {
                    unread.push(more);
                }
            }
        }
        let mut variables: Vec<VariableDoc> = vec![];
        for one in doc.variables.iter().filter(|one| one.enabled) {
            if found.contains(one.name.as_str()) {
                variables.retain(|kept| kept.name != one.name);
                variables.push(one.clone());
            }
        }
        if !variables.is_empty() {
            left.push(Left {
                id: home.id.clone(),
                name: doc.name.clone(),
                variables,
            });
        }
    }
    Ok(left)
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

/// Những tên trong `names` mà `text` nhắc tới, trong `{{…}}` hay giữa hai dấu nháy của script. Chỉ đọc
/// `text` một lượt, vì cả collection nghìn request với vài trăm biến là chuyện thường. `text` là
/// JSON, nên dấu nháy kép trong đó đã thành `\"`.
pub(super) fn mentioned<'n>(text: &str, names: &HashSet<&'n str>) -> HashSet<&'n str> {
    let known = |name: &str| {
        names
            .get(name)
            .copied()
            .filter(|name: &&str| !name.is_empty())
    };
    let quoted = ["'", "`", "\\\""].into_iter();
    let mut found: HashSet<&str> = quoted
        .flat_map(|quote| text.split(quote))
        .filter_map(known)
        .collect();
    let tokens: HashSet<&str> = variable_names(text).collect();
    for token in tokens {
        found.extend(known(token));
        let plain = if token.contains('\\') {
            serde_json::from_str(&format!("\"{token}\"")).unwrap_or_default()
        } else {
            token.to_owned()
        };
        // Tên còn đứng được trong biểu thức, như `{{tên | upper}}` hay làm tham số của một hàm.
        if let Some(Ok(expression)) = Expression::parse(&plain) {
            found.extend(expression.variables().filter_map(known));
        }
    }
    found
}
