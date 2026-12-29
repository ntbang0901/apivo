//! Choosing and changing the password of an account on a server.

use serde::Deserialize;
use ts_rs::TS;

use super::{connect, failure, reach};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.choosePassword", choose),
        Route::new("remote.changePassword", change),
    ]
}

#[derive(Deserialize, TS)]
struct ChoosePassword {
    server: String,
    address: String,
    pin: Option<String>,
    login: String,
    /// The one-time code the server owner sent.
    code: String,
    password: String,
}

async fn choose(ctx: Ctx, params: ChoosePassword) -> Result<(), ApiError> {
    let pin = params.pin.as_deref();
    let (remote, _) = reach(&ctx, &params.server, &params.address, pin).await?;
    remote
        .choose_password(params.login.trim(), params.code.trim(), &params.password)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
struct ChangePassword {
    server: String,
    old: String,
    new: String,
}

async fn change(ctx: Ctx, params: ChangePassword) -> Result<(), ApiError> {
    let (remote, _) = connect(&ctx.app, &params.server)?;
    remote
        .change_password(&params.old, &params.new)
        .await
        .map_err(failure)
}
