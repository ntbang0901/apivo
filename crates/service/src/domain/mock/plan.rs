//! Đọc mock cùng biến của nó từ workspace đang mở.

use s1post_core::Scopes;
use s1post_mock::Plan;
use s1post_runner::Redactor;

use crate::{ApiError, ctx::Ctx, values::Layer};

/// Kế hoạch trả lời, và bộ che cho nhật ký của nó.
pub(super) async fn build(ctx: &Ctx, mock: &str) -> Result<(Plan, Redactor), ApiError> {
    let id = mock.to_owned();
    let layers = ctx
        .files(move |files| {
            let doc = Plan::doc(files, &id).ok();
            let environment = doc.and_then(|doc| doc.environment.as_deref());
            let environment =
                environment.map_or_else(Vec::new, |id| Layer::environments(files, id));
            let collection = doc.and_then(|doc| doc.collection.as_deref());
            let collection = collection.and_then(|id| Layer::read(files, id));
            Ok((environment, collection, Layer::globals(files)))
        })
        .await?;
    let (environment, collection, globals) = layers;
    let scopes = Scopes {
        environment: ctx.stack(&environment)?,
        collection: ctx.stack(collection.as_slice())?,
        globals: ctx.stack(&[globals])?,
        ..Scopes::default()
    };
    let id = mock.to_owned();
    let plan = ctx
        .files(move |files| Ok(Plan::read(files, &id, &scopes)))
        .await?
        .map_err(|error| ApiError::refused(error.to_string()))?;
    let mut redactor = Redactor::new();
    // Người gọi mock có thể gửi bí mật của bất kỳ môi trường nào.
    ctx.learn_every_secret(&mut redactor).await?;
    Ok((plan, redactor))
}
