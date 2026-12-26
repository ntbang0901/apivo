//! Chép biến theo phần tử sang một collection khác trong cùng workspace, và bỏ lại khi hoàn tác.

use s1post_store::{Doc, VariableDoc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::left::Left;
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Những biến đã chép sang collection mới, để hoàn tác thì bỏ lại đúng chúng.
#[derive(Serialize, Deserialize, TS)]
pub(super) struct Brought {
    scope: String,
    names: Vec<String>,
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
