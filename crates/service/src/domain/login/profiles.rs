//! AWS CLI profiles on this machine. Read only when the user chooses to take keys from one.

use s1post_auth::{AwsProfileInfo, list_aws_profiles};
use serde::Serialize;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Nothing};

/// Without any keys.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct AwsProfileView {
    name: String,
    region: Option<String>,
    /// Keys only after signing in through the browser.
    needs_login: bool,
    /// Why this profile cannot be used.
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
