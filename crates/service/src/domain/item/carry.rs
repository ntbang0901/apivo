//! Copies variables along with items to another collection of the same workspace, and drops them on
//! undo.

use s1post_store::{Doc, VariableDoc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::left::Left;
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Variables copied to the new collection, so undo drops exactly those.
#[derive(Serialize, Deserialize, TS)]
pub(super) struct Brought {
    scope: String,
    names: Vec<String>,
}

/// Copies declarations and local values into `scope`. On failure leaves nothing there.
pub(super) async fn bring(ctx: &Ctx, scope: String, left: Vec<Left>) -> Result<Brought, ApiError> {
    let names: Vec<String> = left
        .iter()
        .flat_map(|one| one.variables.iter().map(|variable| variable.name.clone()))
        .collect();
    if let Err(error) = write(ctx, &scope, left).await {
        // Nothing at the destination had these names, so dropping them all restores it.
        forget_values(ctx, &scope, &names)?;
        return Err(error);
    }
    ctx.emit(AppEvent::ValuesChanged {
        scopes: vec![scope.clone()],
    });
    Ok(Brought { scope, names })
}

/// The declaration is written last, so any failure leaves the collection file intact.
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

/// Drops the copied variables when undoing a move.
pub(super) async fn take_out(ctx: &Ctx, brought: Brought) -> Result<(), ApiError> {
    let Brought { scope, names } = brought;
    forget_values(ctx, &scope, &names)?;
    let target = scope.clone();
    ctx.files(move |files| {
        // A collection deleted after the move has nothing to drop.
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
