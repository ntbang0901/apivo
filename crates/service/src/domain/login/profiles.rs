//! Các profile của AWS CLI trên máy này. Chỉ đọc khi người dùng chọn lấy khóa từ đó.

use s1post_auth::{AwsProfileInfo, list_aws_profiles};
use serde::Serialize;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Nothing};

/// Không kèm khóa nào.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct AwsProfileView {
    name: String,
    region: Option<String>,
    /// Phải đăng nhập trên trình duyệt mới có khóa.
    needs_login: bool,
    /// Vì sao profile này không dùng được.
    problem: Option<String>,
}

pub(super) async fn profiles(ctx: Ctx, _: Nothing) -> Result<Vec<AwsProfileView>, ApiError> {
    let directory = ctx.app.aws();
    let directory = directory.ok_or_else(|| ApiError::refused("cannot find the home directory"))?;
    let found = list_aws_profiles(&directory);
    let found = found.map_err(|error| ApiError::refused(error.to_string()))?;
    Ok(found.into_iter().map(AwsProfileView::from).collect())
}

impl From<AwsProfileInfo> for AwsProfileView {
    fn from(info: AwsProfileInfo) -> Self {
        Self {
            name: info.name,
            region: info.region,
            needs_login: info.needs_login,
            problem: info.problem,
        }
    }
}
