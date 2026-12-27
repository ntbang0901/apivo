//! Giá trị mặc định của cài đặt, và mang cài đặt sang máy khác.

use std::{fs, path::PathBuf};

use s1post_core::APP_NAME;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;

use crate::{
    ApiError, AppSettings,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("settings.defaults", defaults),
        Route::new("settings.export", export),
        Route::new("settings.read", read),
    ]
}

/// Dấu nhận ra file cài đặt của app.
const KIND: &str = "settings";

async fn defaults(_: Ctx, _: Nothing) -> Result<AppSettings, ApiError> {
    Ok(AppSettings::default())
}

#[derive(Deserialize, TS)]
struct SettingsPath {
    path: PathBuf,
}

/// Mật khẩu proxy và mật khẩu chứng chỉ nằm trong kho mã hóa, không nằm trong cài đặt.
async fn export(ctx: Ctx, params: SettingsPath) -> Result<(), ApiError> {
    let mut settings = AppSettings::clone(&ctx.app.settings());
    // Có người dán cả `user:mật khẩu@` vào ô máy chủ.
    if let Some((_, host)) = settings.proxy.host.rsplit_once('@') {
        settings.proxy.host = host.to_owned();
    }
    let whole = json!({ "s1post": KIND, "version": 1, "settings": settings });
    let text = serde_json::to_string_pretty(&whole)? + "\n";
    tokio::task::spawn_blocking(move || fs::write(&params.path, text).map_err(at(params.path)))
        .await?
}

#[derive(Serialize, TS)]
struct ReadSettings {
    /// Cài đặt đang dùng, thay bằng những mục có trong file. Chưa có gì được lưu.
    settings: AppSettings,
    /// Những mục có trong file mà bản app này không hiểu.
    skipped: Vec<String>,
}

async fn read(ctx: Ctx, params: SettingsPath) -> Result<ReadSettings, ApiError> {
    let text = tokio::task::spawn_blocking(move || {
        fs::read_to_string(&params.path).map_err(at(params.path))
    })
    .await??;
    let whole: Value = serde_json::from_str(&text)
        .map_err(|_| ApiError::refused("file này không phải JSON, hoặc đã bị hỏng"))?;
    let (Some(KIND), Some(Value::Object(given))) =
        (whole["s1post"].as_str(), whole.get("settings"))
    else {
        return Err(ApiError::refused(format!(
            "đây không phải file cài đặt của {APP_NAME}. Hãy chọn file được lưu bằng nút Xuất cài đặt"
        )));
    };
    let Value::Object(mut now) = serde_json::to_value(ctx.app.settings().as_ref())? else {
        return Err(ApiError::internal("cài đặt không phải là một object"));
    };
    let mut skipped = vec![];
    for (key, value) in given {
        if !take(&mut now, key, value) {
            skipped.push(key.clone());
        }
    }
    let mut settings: AppSettings = serde_json::from_value(Value::Object(now))?;
    settings.intro = ctx.app.settings().intro;
    Ok(ReadSettings {
        settings: settings.complete(),
        skipped,
    })
}

/// Thử từng mục một, để một mục lạ không làm hỏng cả file.
fn take(now: &mut Map<String, Value>, key: &str, value: &Value) -> bool {
    let Some(old) = now.get(key).cloned() else {
        return false;
    };
    now.insert(key.to_owned(), value.clone());
    let fits = serde_json::from_value::<AppSettings>(Value::Object(now.clone())).is_ok();
    if !fits {
        now.insert(key.to_owned(), old);
    }
    fits
}

fn at(path: PathBuf) -> impl FnOnce(std::io::Error) -> ApiError {
    move |error| ApiError::refused(format!("{}: {error}", path.display()))
}
