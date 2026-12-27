//! Bật, tắt và trỏ lại việc chạy nền.

use std::time::{Duration, Instant};

use s1post_core::APP_NAME;
use s1post_local::now;
use serde_json::Value;

use super::{
    BackgroundStatus, Call, Kind, cron, kind, last_call, launchd, read, remove, system, systemd,
};
use crate::{ApiError, App};

pub(super) fn install(app: &App) -> Result<BackgroundStatus, ApiError> {
    let refused = |why: &str| ApiError::refused(why.to_owned());
    let (system, confirm) = system(app).ok_or_else(|| refused("không tìm thấy thư mục nhà"))?;
    let program = app
        .program()
        .ok_or_else(|| refused("bản này không kèm lệnh s1post nên không chạy nền được"))?;
    if program.to_string_lossy().contains("/AppTranslocation/") {
        return Err(refused(
            "app đang chạy từ chỗ tạm của macOS. Hãy kéo app vào Applications rồi bật lại",
        ));
    }
    let call = Call {
        program,
        data: app.data_dir(),
    };
    let kind = kind(&system);
    let started = now();
    match kind {
        Kind::Launchd => launchd::install(&system, &call),
        Kind::Systemd => cron::uninstall(&system).and_then(|()| systemd::install(&system, &call)),
        Kind::Cron => cron::install(&system, &call),
        Kind::None => Err("hệ điều hành này chưa chạy nền được".to_owned()),
    }
    .map_err(ApiError::refused)?;
    let mut status = read(app);
    // Cron chỉ gọi vào đầu phút sau nên không đợi được, và lần gọi còn ghi từ trước không phải của nó.
    if matches!(kind, Kind::Cron) {
        status.running = last_call(app).is_some_and(|at| at >= started);
        return Ok(status);
    }
    let Some(wait) = confirm else {
        return Ok(status);
    };
    let waiting = Instant::now();
    while last_call(app).is_none_or(|at| at < started) {
        if waiting.elapsed() >= wait {
            status.running = false;
            status.note = Some(match kind {
                Kind::Launchd => format!(
                    "macOS chưa cho chạy nền. Mở Cài đặt hệ thống, Mục đăng nhập, bật {APP_NAME}"
                ),
                _ => "hệ điều hành chưa gọi được app. Xem `systemctl --user status s1post-monitor`"
                    .to_owned(),
            });
            return Ok(status);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    status.running = true;
    Ok(status)
}

pub(super) fn uninstall(app: &App) -> Result<BackgroundStatus, ApiError> {
    if let Some((system, _)) = system(app) {
        remove(&system, kind(&system)).map_err(ApiError::refused)?;
    }
    let mark = serde_json::json!({ "at": now() });
    app.db().set_state("", TURNED_OFF, Some(&mark))?;
    Ok(read(app))
}

/// Lúc người dùng tắt chạy nền lần cuối, để tiến trình nền còn đang sống biết mà thôi.
const TURNED_OFF: &str = "monitorBackgroundOff";

pub(crate) fn turned_off_since(app: &App, since: i64) -> Result<bool, ApiError> {
    let mark = app.db().state("", TURNED_OFF)?;
    let at = mark.and_then(|mark| mark.get("at").and_then(Value::as_i64));
    Ok(at.is_some_and(|at| at >= since))
}

/// App đã đổi chỗ, chẳng hạn vừa được cập nhật sang thư mục khác, thì trỏ lại cho đúng.
pub(crate) fn repoint(app: &App) {
    let Some((system, _)) = system(app) else {
        return;
    };
    let Some(program) = app.program() else {
        return;
    };
    let call = Call {
        program,
        data: app.data_dir(),
    };
    let stale = match kind(&system) {
        Kind::Launchd => launchd::is_stale(&system, &call),
        Kind::Systemd | Kind::Cron => {
            systemd::is_stale(&system, &call) || cron::is_stale(&system, &call)
        }
        Kind::None => false,
    };
    if stale && let Err(error) = install(app) {
        app.diary().note(&format!(
            "background run: {}",
            crate::diary::scrub(&error.message)
        ));
    }
}
