//! Two-factor sign-in of the signed-in account.

use qrcode::{Color, QrCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::{ServerId, account::signed, failure};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.startTwoFactor", start),
        Route::new("remote.confirmTwoFactor", confirm),
        Route::new("remote.disableTwoFactor", disable),
        Route::new("remote.newRecoveryCodes", renew),
    ]
}

#[derive(Serialize, TS)]
struct TwoFactorSetup {
    /// To type into an authenticator that can't read the picture.
    secret: String,
    /// The QR code, a string per row with `1` for a dark square. The app draws it itself: nothing
    /// that came from the server is put on the page as markup.
    qr: Vec<String>,
}

#[derive(Deserialize)]
struct Setup {
    secret: String,
    uri: String,
}

#[derive(Deserialize, TS)]
struct TwoFactorCode {
    server: String,
    code: String,
}

#[derive(Deserialize, TS)]
struct TwoFactorProof {
    server: String,
    password: String,
    code: String,
}

#[derive(Serialize, Deserialize, TS)]
struct RecoveryCodes {
    codes: Vec<String>,
}

fn squares(text: &str) -> Result<Vec<String>, ApiError> {
    let code = QrCode::new(text).map_err(|_| ApiError::refused("the sign-in code is too long"))?;
    let width = code.width();
    Ok(code
        .to_colors()
        .chunks(width)
        .map(|row| {
            row.iter()
                .map(|color| if *color == Color::Dark { '1' } else { '0' })
                .collect()
        })
        .collect())
}

async fn start(ctx: Ctx, params: ServerId) -> Result<TwoFactorSetup, ApiError> {
    let setup: Setup = signed(&ctx, &params.server)?
        .post("/api/v1/me/second-factor/start", &json!({}))
        .await
        .map_err(failure)?;
    Ok(TwoFactorSetup {
        qr: squares(&setup.uri)?,
        secret: setup.secret,
    })
}

async fn confirm(ctx: Ctx, params: TwoFactorCode) -> Result<RecoveryCodes, ApiError> {
    signed(&ctx, &params.server)?
        .post(
            "/api/v1/me/second-factor/confirm",
            &json!({ "code": params.code }),
        )
        .await
        .map_err(failure)
}

async fn disable(ctx: Ctx, params: TwoFactorProof) -> Result<(), ApiError> {
    let body = json!({ "password": params.password, "code": params.code });
    let _: Value = signed(&ctx, &params.server)?
        .post("/api/v1/me/second-factor/off", &body)
        .await
        .map_err(failure)?;
    Ok(())
}

async fn renew(ctx: Ctx, params: TwoFactorProof) -> Result<RecoveryCodes, ApiError> {
    let body = json!({ "password": params.password, "code": params.code });
    signed(&ctx, &params.server)?
        .post("/api/v1/me/recovery-codes", &body)
        .await
        .map_err(failure)
}
