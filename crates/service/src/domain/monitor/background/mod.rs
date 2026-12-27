//! Chạy monitor cả khi app đã đóng: nhờ hệ điều hành gọi `s1post monitor tick` mỗi phút.
//!
//! Một công tắc cho cả máy. Test không gọi `launchctl`, `systemctl` hay `crontab` thật: chúng đưa một
//! thư mục đóng vai thư mục nhà, và các lệnh được ghi vào đó.

mod cron;
mod launchd;
mod systemd;

use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use s1post_local::now;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, App, ctx::Ctx, route::Nothing};

/// Thư mục đóng vai thư mục nhà khi thử.
pub(crate) const ENV: &str = "S1POST_BACKGROUND";
/// Mỗi phút một lần, nên cũ hơn chừng này là hệ điều hành đã thôi gọi.
const STALE: i64 = 150_000;

#[derive(Clone, Debug)]
pub(crate) struct Fake {
    pub dir: PathBuf,
    /// Đợi dấu của một lần gọi thật sự trước khi báo đã bật.
    pub confirm: Option<Duration>,
}

impl Fake {
    pub fn from_env() -> Option<Self> {
        let dir = std::env::var_os(ENV).filter(|dir| !dir.is_empty())?;
        Some(Self {
            dir: dir.into(),
            confirm: None,
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, TS)]
pub(super) struct BackgroundStatus {
    /// Hệ điều hành này và bản app này chạy nền được.
    supported: bool,
    on: bool,
    /// Hệ điều hành đã thật sự gọi trong vài phút gần đây.
    running: bool,
    /// File đã cài.
    file: Option<String>,
    /// Điều người dùng cần biết hay cần làm thêm.
    note: Option<String>,
}

/// Những gì một bộ lập lịch cần để gọi lại app.
struct Call<'a> {
    program: &'a Path,
    data: &'a Path,
}

/// Nơi chạy lệnh của hệ điều hành.
struct System {
    home: PathBuf,
    record: bool,
}

impl System {
    /// Ghi lệnh vào `lenh.txt` thay vì chạy khi đang thử.
    fn run(&self, program: &str, args: &[&str]) -> Result<(), String> {
        if self.record {
            return self
                .note(&format!("{program} {}", args.join(" ")))
                .map_err(|error| error.to_string());
        }
        let done = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("không chạy được {program}: {error}"))?;
        match done.status.success() {
            true => Ok(()),
            false => Err(format!(
                "{program} báo lỗi: {}",
                String::from_utf8_lossy(&done.stderr).trim()
            )),
        }
    }

    fn note(&self, line: &str) -> io::Result<()> {
        fs::create_dir_all(&self.home)?;
        let mut file = fs::File::options()
            .create(true)
            .append(true)
            .open(self.home.join("lenh.txt"))?;
        writeln!(file, "{line}")
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Launchd,
    Systemd,
    Cron,
    None,
}

fn kind(system: &System) -> Kind {
    if cfg!(target_os = "macos") {
        Kind::Launchd
    } else if !cfg!(unix) {
        Kind::None
    } else if system.record
        || system
            .run("systemctl", &["--user", "show-environment"])
            .is_ok()
    {
        Kind::Systemd
    } else {
        Kind::Cron
    }
}

fn system(app: &App) -> Option<(System, Option<Duration>)> {
    match app.fake_background() {
        Some(fake) => {
            let system = System {
                home: fake.dir.clone(),
                record: true,
            };
            Some((system, fake.confirm))
        }
        None => {
            let system = System {
                home: std::env::home_dir()?,
                record: false,
            };
            Some((system, Some(Duration::from_secs(10))))
        }
    }
}

/// File đã cài. Trên Linux xét cả hai cách, vì cách được chọn tùy phiên đã bật.
fn installed(system: &System, kind: Kind) -> Option<String> {
    let timer = || file_at(systemd::timer(system));
    let line = || cron::installed(system).then(|| "crontab".to_owned());
    match kind {
        Kind::Launchd => file_at(launchd::path(system)),
        Kind::Systemd => timer().or_else(line),
        Kind::Cron => line().or_else(timer),
        Kind::None => None,
    }
}

fn remove(system: &System, kind: Kind) -> Result<(), String> {
    match kind {
        Kind::Launchd => launchd::uninstall(system),
        Kind::Systemd | Kind::Cron => {
            cron::uninstall(system)?;
            systemd::uninstall(system)
        }
        Kind::None => Ok(()),
    }
}

fn file_at(path: PathBuf) -> Option<String> {
    path.is_file().then(|| path.display().to_string())
}

fn last_call(app: &App) -> Option<i64> {
    let mark = app.db().state("", "monitorTick").ok().flatten()?;
    mark.get("at").and_then(Value::as_i64)
}

fn read(app: &App) -> BackgroundStatus {
    let Some((system, _)) = system(app) else {
        return BackgroundStatus::default();
    };
    let kind = kind(&system);
    if matches!(kind, Kind::None) || app.program().is_none() {
        return BackgroundStatus::default();
    }
    let file = installed(&system, kind);
    let on = file.is_some();
    // Chỉ timer mới dừng khi người dùng đăng xuất; crontab thì không.
    let is_timer = file.as_deref().is_some_and(|file| file.ends_with(".timer"));
    BackgroundStatus {
        supported: true,
        on,
        running: on && last_call(app).is_some_and(|at| now() - at < STALE),
        file,
        note: is_timer.then(|| systemd::LINGER.to_owned()),
    }
}

fn install(app: &App) -> Result<BackgroundStatus, ApiError> {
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
                Kind::Launchd => "macOS chưa cho chạy nền. Mở Cài đặt hệ thống, Mục đăng nhập, bật s1post",
                _ => "hệ điều hành chưa gọi được app. Xem `systemctl --user status s1post-monitor`",
            }
            .to_owned());
            return Ok(status);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    status.running = true;
    Ok(status)
}

fn uninstall(app: &App) -> Result<BackgroundStatus, ApiError> {
    if let Some((system, _)) = system(app) {
        remove(&system, kind(&system)).map_err(ApiError::refused)?;
    }
    Ok(read(app))
}

/// App đã đổi chỗ, chẳng hạn vừa được cập nhật sang thư mục khác, thì trỏ lại cho đúng.
pub(super) fn repoint(app: &App) {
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
        app.diary().note(&format!("chạy nền: {}", error.message));
    }
}

async fn blocking(
    ctx: Ctx,
    work: impl FnOnce(&App) -> Result<BackgroundStatus, ApiError> + Send + 'static,
) -> Result<BackgroundStatus, ApiError> {
    tokio::task::spawn_blocking(move || work(&ctx.app)).await?
}

pub(super) async fn status(ctx: Ctx, _: Nothing) -> Result<BackgroundStatus, ApiError> {
    blocking(ctx, |app| Ok(read(app))).await
}

pub(super) async fn on(ctx: Ctx, _: Nothing) -> Result<BackgroundStatus, ApiError> {
    blocking(ctx, install).await
}

pub(super) async fn off(ctx: Ctx, _: Nothing) -> Result<BackgroundStatus, ApiError> {
    blocking(ctx, uninstall).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bật từ một phiên không nói chuyện được với systemd thì ra crontab. Phiên khác phải thấy và
    /// tắt được nó, không thì app báo đã tắt trong khi monitor vẫn chạy.
    #[test]
    fn a_schedule_made_the_other_way_is_still_seen_and_removed() {
        let home = tempfile::tempdir().unwrap();
        let system = System {
            home: home.path().to_owned(),
            record: true,
        };
        let call = Call {
            program: Path::new("/opt/s1post"),
            data: Path::new("/du-lieu"),
        };
        cron::install(&system, &call).unwrap();
        assert_eq!(
            installed(&system, Kind::Systemd).as_deref(),
            Some("crontab")
        );
        remove(&system, Kind::Systemd).unwrap();
        assert_eq!(installed(&system, Kind::Systemd), None);

        systemd::install(&system, &call).unwrap();
        assert!(installed(&system, Kind::Cron).is_some());
        remove(&system, Kind::Cron).unwrap();
        assert_eq!(installed(&system, Kind::Cron), None);
    }
}
