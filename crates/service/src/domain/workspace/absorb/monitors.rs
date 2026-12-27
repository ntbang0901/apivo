//! Monitor đi theo collection của nó, cùng lịch đang bật, kết quả và giá trị chép từ két.

use s1post_store::StoreError;

use super::Receipt;
use crate::{ApiError, ctx::Ctx, domain::monitor};

/// Monitor mà workspace nhận đã có, vì từng được chép tay sang, thì ở lại.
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

/// Trả file về khu nháp, kèm những gì người dùng đã sửa ở nơi nhận.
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

/// Lấy file ra khỏi workspace này rồi đặt vào workspace kia. `false` khi không có gì để chuyển.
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
