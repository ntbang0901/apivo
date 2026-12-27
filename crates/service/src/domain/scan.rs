//! Nhắc khi mật khẩu, token hay khóa nằm trần trong file của workspace, và cất chúng đi.
//!
//! Giá trị tìm được không bao giờ rời phía Rust: giao diện chỉ nhận chỗ đứng và bản đã che, rồi chỉ
//! lại chỗ đó khi muốn làm gì với giá trị.

mod check;
mod chosen;
mod code;
mod fix;
mod history;
mod ignore;
mod mark;
mod moving;
mod page;
mod patterns;
mod replace;
mod run;
mod settings;
mod sources;
mod spots;
mod undo;

use s1post_shared::scan::ScanMode;
use s1post_store::Doc;
use serde::Deserialize;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

pub(crate) use check::{judge, refuse_new_secrets, refuse_new_secrets_in_preset};
pub(crate) use undo::ScanState;

/// Workspace đang chặn những chỗ viết thẳng cho tới khi chúng được xử lý.
pub(crate) fn blocks(ctx: &Ctx) -> Result<bool, ApiError> {
    Ok(ctx.scan_settings()?.mode == ScanMode::Block)
}

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("scan.settings", settings::read),
        Route::new("scan.setMode", settings::set_mode),
        Route::new("scan.check", check::check),
        Route::new("scan.commit", check::commit),
        Route::new("scan.ignore", ignore::ignore),
        Route::new("scan.move", fix::keep),
        Route::new("scan.undo", undo::undo),
        Route::new("scan.run", run::run),
        Route::new("scan.stop", run::stop),
        Route::new("scan.history", history::history),
        Route::new("scan.list", page::list),
        Route::new("scan.places", page::places),
        Route::new("scan.mark", mark::mark),
        Route::new("scan.kinds", patterns::kinds),
        Route::new("scan.patterns", patterns::list),
        Route::new("scan.savePattern", patterns::add),
        Route::new("scan.removePattern", patterns::remove),
        Route::new("scan.tryPattern", patterns::check),
    ]
}

/// Một phần tử cần xét.
#[derive(Clone, Deserialize, TS)]
#[ts(optional_fields)]
struct ScanItem {
    id: String,
    /// Bản đang sửa, dùng thay cho bản trong file.
    doc: Option<Doc>,
    /// Chỗ sẽ lưu, khi phần tử chưa có file.
    parent: Option<String>,
}

/// Nội dung của từng phần tử được nhắc tới. Phần tử không có bản đang sửa thì đọc từ file, không còn
/// file thì bỏ qua.
async fn docs(ctx: &Ctx, items: Vec<ScanItem>) -> Result<Vec<(String, Doc)>, ApiError> {
    ctx.files(move |files| {
        let docs = items.into_iter().filter_map(|item| {
            let saved = || {
                files
                    .get(&item.id)
                    .ok()
                    .filter(|entry| entry.problem.is_none())
                    .map(|entry| entry.doc.as_ref().clone())
            };
            let doc = item.doc.or_else(saved)?;
            Some((item.id, doc))
        });
        Ok(docs.collect())
    })
    .await
}
