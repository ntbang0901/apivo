//! Đọc file và kho của máy để gom thứ cần xuất.

use s1post_exchange::write::Writer;
use s1post_runner::Redactor;
use s1post_shared::export::{self, Allowed, Gathered, Picked, PlainSecret};

use super::Selection;
use crate::{ApiError, ctx::Ctx, domain::scan};

pub(super) struct Selected {
    pub gathered: Gathered,
    pub plain: Vec<PlainSecret>,
    pub unsaved: Vec<String>,
}

pub(super) async fn gather(
    ctx: &Ctx,
    selection: Selection,
    writer: &'static dyn Writer,
) -> Result<Selected, ApiError> {
    let is_everything = selection.items.is_none();
    let items = selection.items.clone();
    let drafts = ctx.db().drafts(&ctx.space()?.id)?;
    let picked = ctx
        .files(move |files| Picked::read(files, items.as_deref()))
        .await?;
    let allowed = Allowed {
        secrets: selection.secrets == Some(true),
        local_values: selection.local_values == Some(true),
    };
    // Bí mật của môi trường không được chọn vẫn có thể bị viết thẳng trong thứ đang xuất. Kho chưa mở
    // được thì chỉ mất phần dò này, không chặn việc xuất.
    let mut known = Redactor::new();
    let _ = ctx.learn_every_secret(&mut known).await;
    let judge = scan::judge(ctx).await?;
    ctx.blocking(move |ctx| {
        let mut gathered = export::gather(picked, Some(ctx.values()?), allowed, known)?;
        // Người dùng không gọi tên biến toàn cục, nên không có biến nào thì đừng thêm một file trống.
        if is_everything {
            gathered
                .export
                .globals
                .take_if(|globals| globals.variables.is_empty());
        }
        let is_left_out = |id: &String| gathered.left_out.iter().any(|one| one.item == *id);
        let ids = gathered.paths.keys().filter(|id| !is_left_out(id));
        let mut unsaved: Vec<String> = ids
            .filter(|id| drafts.contains_key(*id))
            .map(|id| gathered.paths[id].clone())
            .collect();
        unsaved.sort();
        Ok(Selected {
            plain: export::plain_secrets(&gathered, &judge, writer)?,
            gathered,
            unsaved,
        })
    })
    .await
}
