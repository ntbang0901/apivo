//! Monitors go with their collection, with the enabled schedule, results and values copied from the
//! vault.

use s1post_store::StoreError;

use super::Receipt;
use crate::{ApiError, ctx::Ctx, domain::monitor};

/// A monitor the receiving workspace already has, from a manual copy, stays.
pub(super) async fn carry(
    source: &Ctx,
    target: &Ctx,
    receipt: &mut Receipt,
) -> Result<(), ApiError> {
    let (from, to) = (&source.space()?.id, &target.space()?.id);
    for id in ids(source).await? {
        if !shift(source, target, &id).await? {
            continue;
        }
        receipt
            .owners
            .push((monitor::copy_owner(from, &id), monitor::copy_owner(to, &id)));
        receipt.monitors.push(id);
    }
    Ok(())
}

/// Returns the file to the scratch space, with the user's edits at the destination.
pub(super) async fn put_back(source: &Ctx, target: &Ctx, ids: &[String]) -> Result<(), ApiError> {
    for id in ids {
        shift(target, source, id).await?;
    }
    Ok(())
}

async fn ids(ctx: &Ctx) -> Result<Vec<String>, ApiError> {
    ctx.files(|files| Ok(files.monitors().iter().map(|one| one.id.clone()).collect()))
        .await
}

/// Takes the file out of this workspace and puts it in the other. `false` when there is nothing to
/// move.
async fn shift(from: &Ctx, to: &Ctx, id: &str) -> Result<bool, ApiError> {
    let wanted = id.to_owned();
    if to
        .files(move |files| Ok(files.monitor(&wanted).is_ok()))
        .await?
    {
        return Ok(false);
    }
    let wanted = id.to_owned();
    let taken = from
        .files(move |files| match files.take_monitor(&wanted) {
            Err(StoreError::NotFound(_)) => Ok(None),
            taken => taken.map(Some),
        })
        .await?;
    let Some((text, place)) = taken else {
        return Ok(false);
    };
    let (copy, spot) = (text.clone(), place.clone());
    if let Err(error) = to.files(move |files| files.put_monitor(&copy, &spot)).await {
        from.files(move |files| files.put_monitor(&text, &place))
            .await?;
        return Err(error);
    }
    Ok(true)
}
