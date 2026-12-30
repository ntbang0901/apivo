//! Choosing and changing the password of an account on a server.

use serde::Deserialize;
use ts_rs::TS;

use super::{connect, failure, reach};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.choosePassword", choose),
        Route::new("remote.changePassword", change),
        Route::new("remote.sendsMail", sends_mail),
        Route::new("remote.forgotPassword", forgot),
        Route::new("remote.resetPassword", reset),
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
struct SignInPlace {
    server: String,
    address: String,
    pin: Option<String>,
}

/// Whether "Forgot password?" leads anywhere on this server.
async fn sends_mail(ctx: Ctx, params: SignInPlace) -> Result<bool, ApiError> {
    let pin = params.pin.as_deref();
    let (remote, _) = reach(&ctx, &params.server, &params.address, pin).await?;
    Ok(remote.hello().await.map_err(failure)?.password_mail)
}

#[derive(Deserialize, TS)]
struct ForgotPassword {
    server: String,
    address: String,
    pin: Option<String>,
    email: String,
}

async fn forgot(ctx: Ctx, params: ForgotPassword) -> Result<(), ApiError> {
    let pin = params.pin.as_deref();
    let (remote, _) = reach(&ctx, &params.server, &params.address, pin).await?;
    remote
        .forgot_password(params.email.trim())
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
struct ResetPassword {
    server: String,
    address: String,
    pin: Option<String>,
    /// The link from the mail, pasted.
    link: String,
    password: String,
}

/// The code a reset link carries.
fn code_in(link: &str) -> Option<String> {
    let link = url::Url::parse(link.trim()).ok()?;
    let (_, code) = link.query_pairs().find(|(name, _)| name == "code")?;
    Some(code.into_owned())
}

/// Only the code is taken from the link: it goes to the server the person is signing in to, over
/// the connection whose certificate they already checked.
async fn reset(ctx: Ctx, params: ResetPassword) -> Result<(), ApiError> {
    let code = code_in(&params.link).ok_or_else(|| {
        ApiError::invalid("this is not a reset link. Copy the whole link from the mail")
    })?;
    let pin = params.pin.as_deref();
    let (remote, _) = reach(&ctx, &params.server, &params.address, pin).await?;
    remote
        .reset_password(&code, &params.password)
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
