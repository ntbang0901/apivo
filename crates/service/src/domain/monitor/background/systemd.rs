//! Timer của systemd cho người dùng.

use std::{fs, path::PathBuf};

use s1post_core::APP_NAME;

use super::{Call, System};

const NAME: &str = "s1post-monitor";

pub(super) const LINGER: &str = "Lịch chỉ chạy khi bạn đang đăng nhập. Muốn chạy cả khi chưa đăng nhập, chạy lệnh: loginctl enable-linger";

fn dir(system: &System) -> PathBuf {
    let given = std::env::var_os("XDG_CONFIG_HOME").filter(|_| !system.record);
    given
        .map_or_else(|| system.home.join(".config"), PathBuf::from)
        .join("systemd/user")
}

pub(super) fn timer(system: &System) -> PathBuf {
    dir(system).join(format!("{NAME}.timer"))
}

/// `%` mở đầu một ký hiệu của systemd, còn `"` và `\` phải thoát trong chuỗi.
fn quoted(text: &str) -> String {
    let text = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    format!("\"{text}\"")
}

fn data_line(call: &Call<'_>) -> String {
    let data = quoted(&format!("S1POST_DATA={}", call.data.display()));
    format!("Environment={data}\n")
}

fn service(call: &Call<'_>) -> String {
    let data = data_line(call);
    let program = quoted(&call.program.to_string_lossy());
    // `@` đặt tên gọi của chương trình, để app biết mình đang là lệnh `s1post`.
    format!(
        "[Unit]\nDescription=Monitor của {APP_NAME}\n\n[Service]\nType=oneshot\n{data}ExecStart=@{program} s1post monitor tick\n"
    )
}

fn timing() -> String {
    format!(
        "[Unit]\nDescription=Monitor của {APP_NAME}\n\n[Timer]\nOnCalendar=*:0/1\nPersistent=true\nAccuracySec=5s\n\n[Install]\nWantedBy=timers.target\n"
    )
}

pub(super) fn install(system: &System, call: &Call<'_>) -> Result<(), String> {
    let dir = dir(system);
    let failed = |error: std::io::Error| format!("không ghi được vào {}: {error}", dir.display());
    fs::create_dir_all(&dir).map_err(failed)?;
    fs::write(dir.join(format!("{NAME}.service")), service(call)).map_err(failed)?;
    fs::write(timer(system), timing()).map_err(failed)?;
    system.run("systemctl", &["--user", "daemon-reload"])?;
    let timer = format!("{NAME}.timer");
    system.run("systemctl", &["--user", "enable", "--now", &timer])?;
    // Không `--no-block` thì lệnh này đứng tới khi lượt đầu chạy xong.
    let service = format!("{NAME}.service");
    system.run("systemctl", &["--user", "start", "--no-block", &service])
}

pub(super) fn uninstall(system: &System) -> Result<(), String> {
    if !timer(system).is_file() {
        return Ok(());
    }
    let timer_name = format!("{NAME}.timer");
    system.run("systemctl", &["--user", "disable", "--now", &timer_name])?;
    // Giữ file service: bỏ nó rồi `daemon-reload` giữa một lượt là systemd quên nó là `oneshot`, áp
    // hạn khởi động mặc định và giết lượt đang chạy. Không có timer thì không ai gọi nó.
    let _ = fs::remove_file(timer(system));
    system.run("systemctl", &["--user", "daemon-reload"])
}

pub(super) fn is_stale(system: &System, call: &Call<'_>) -> bool {
    if !timer(system).is_file() {
        return false;
    }
    let path = dir(system).join(format!("{NAME}.service"));
    let ours = data_line(call);
    fs::read_to_string(path)
        .is_ok_and(|written| written != service(call) && written.contains(&ours))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn paths_with_spaces_and_percent_signs_survive_the_unit_file() {
        let call = Call {
            program: Path::new("/opt/S 1 100%/s1post"),
            data: Path::new("/home/a \"b\""),
        };
        let unit = service(&call);
        assert!(
            unit.contains("ExecStart=@\"/opt/S 1 100%%/s1post\" s1post monitor tick\n"),
            "{unit}"
        );
        assert!(
            unit.contains("Environment=\"S1POST_DATA=/home/a \\\"b\\\"\"\n"),
            "{unit}"
        );
    }

    /// `start` đợi một service `oneshot` chạy xong, mà một lượt monitor có thể lâu cả giờ.
    #[test]
    fn turning_it_on_does_not_wait_for_the_first_run_to_end() {
        let home = tempfile::tempdir().unwrap();
        let system = System {
            home: home.path().to_owned(),
            record: true,
        };
        let call = Call {
            program: Path::new("/opt/s1post"),
            data: Path::new("/du-lieu"),
        };
        install(&system, &call).unwrap();
        let ran = std::fs::read_to_string(home.path().join("lenh.txt")).unwrap();
        assert!(
            ran.contains("systemctl --user start --no-block s1post-monitor.service"),
            "{ran}"
        );
    }

    /// Bỏ file service rồi `daemon-reload` giữa một lượt là systemd quên nó là `oneshot`, áp hạn khởi
    /// động mặc định và giết lượt đang chạy. Còn file service mà không có timer thì không ai gọi.
    #[test]
    fn turning_it_off_keeps_the_service_file_so_a_run_in_progress_is_not_killed() {
        let home = tempfile::tempdir().unwrap();
        let system = System {
            home: home.path().to_owned(),
            record: true,
        };
        let call = Call {
            program: Path::new("/opt/s1post"),
            data: Path::new("/du-lieu"),
        };
        install(&system, &call).unwrap();

        uninstall(&system).unwrap();

        assert!(!timer(&system).exists());
        assert!(dir(&system).join("s1post-monitor.service").is_file());
        // File còn lại không được làm app tự bật lại khi nó đổi chỗ.
        let moved = Call {
            program: Path::new("/opt/moi/s1post"),
            data: call.data,
        };
        assert!(!is_stale(&system, &moved));
    }
}
