//! systemd user timer.

use std::{fs, path::PathBuf};

use s1post_core::APP_NAME;

use super::{Call, System};

pub(super) const UNIT: &str = "s1post-monitor";

pub(super) const LINGER: &str = "Schedules only run while you are signed in. To run them when signed out too, run: loginctl enable-linger";

fn dir(system: &System) -> PathBuf {
    let given = std::env::var_os("XDG_CONFIG_HOME").filter(|_| !system.record);
    given
        .map_or_else(|| system.home.join(".config"), PathBuf::from)
        .join("systemd/user")
}

pub(super) fn timer(system: &System) -> PathBuf {
    dir(system).join(format!("{UNIT}.timer"))
}

/// `%` starts a systemd specifier, and `"` and `\` must be escaped in strings.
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
    // `@` sets the program name, so the app knows it is the `s1post` command.
    format!(
        "[Unit]\nDescription={APP_NAME} monitors\n\n[Service]\nType=oneshot\n{data}ExecStart=@{program} s1post monitor tick\n"
    )
}

fn timing() -> String {
    format!(
        "[Unit]\nDescription={APP_NAME} monitors\n\n[Timer]\nOnCalendar=*:0/1\nPersistent=true\nAccuracySec=5s\n\n[Install]\nWantedBy=timers.target\n"
    )
}

pub(super) fn install(system: &System, call: &Call<'_>) -> Result<(), String> {
    let dir = dir(system);
    let failed = |error: std::io::Error| format!("could not write to {}: {error}", dir.display());
    fs::create_dir_all(&dir).map_err(failed)?;
    fs::write(dir.join(format!("{UNIT}.service")), service(call)).map_err(failed)?;
    fs::write(timer(system), timing()).map_err(failed)?;
    system.run("systemctl", &["--user", "daemon-reload"])?;
    let timer = format!("{UNIT}.timer");
    system.run("systemctl", &["--user", "enable", "--now", &timer])?;
    // Without `--no-block` this command waits until the first run finishes.
    let service = format!("{UNIT}.service");
    system.run("systemctl", &["--user", "start", "--no-block", &service])
}

pub(super) fn uninstall(system: &System) -> Result<(), String> {
    if !timer(system).is_file() {
        return Ok(());
    }
    let timer_name = format!("{UNIT}.timer");
    system.run("systemctl", &["--user", "disable", "--now", &timer_name])?;
    // Keep the service file: removing it and reloading during a run makes systemd forget it is
    // `oneshot`, apply the default start timeout and kill the run. Without the timer nothing calls
    // it.
    let _ = fs::remove_file(timer(system));
    system.run("systemctl", &["--user", "daemon-reload"])
}

pub(super) fn is_stale(system: &System, call: &Call<'_>) -> bool {
    if !timer(system).is_file() {
        return false;
    }
    let path = dir(system).join(format!("{UNIT}.service"));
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

    /// `start` waits for a `oneshot` service to finish, and a monitor run may take an hour.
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

    /// Removing the service file and reloading during a run makes systemd forget it is `oneshot`,
    /// apply the default start timeout and kill the run. A service file without a timer is never
    /// called.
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
        // Leftover files must not turn the app back on when it moves.
        let moved = Call {
            program: Path::new("/opt/moi/s1post"),
            data: call.data,
        };
        assert!(!is_stale(&system, &moved));
    }
}
