//! Nhập dữ liệu của app khác và tài liệu mô tả API vào workspace.

use s1post_exchange::{Format, OptionSpec};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![Route::new("import.formats", formats)]
}

fn all() -> impl Iterator<Item = &'static dyn Format> {
    let known = [s1post_exchange::formats(), s1post_spec::formats()];
    known.into_iter().flatten().copied()
}

/// Một định dạng nhập được, và những gì người dùng chọn được khi nhập nó.
#[derive(Serialize, TS)]
struct FormatInfo {
    id: &'static str,
    name: &'static str,
    options: &'static [OptionSpec],
}

async fn formats(_: Ctx, _: Nothing) -> Result<Vec<FormatInfo>, ApiError> {
    let info = |format: &dyn Format| FormatInfo {
        id: format.id(),
        name: format.name(),
        options: format.options(),
    };
    Ok(all().map(info).collect())
}
