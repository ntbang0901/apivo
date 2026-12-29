//! macOS LaunchAgent.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use apivo_local::home::FOLDER;

use super::{Call, System, earlier_data};

const LABEL: &str = if cfg!(debug_assertions) {
    "dev.apivo.desktop.monitor.dev"
} else {
    "dev.apivo.desktop.monitor"
};
/// The agent installed under the earlier name of the app. Removed or replaced, never written.
const EARLIER_LABEL: &str = if cfg!(debug_assertions) {
    "dev.s1post.desktop.monitor.dev"
} else {
    "dev.s1post.desktop.monitor"
};

fn agent(system: &System, label: &str) -> PathBuf {
    system
        .home
        .join("Library/LaunchAgents")
        .join(format!("{label}.plist"))
}

pub(super) fn path(system: &System) -> PathBuf {
    agent(system, LABEL)
}

fn names(written: &str, data: &Path) -> bool {
    written.contains(&format!(
        "<string>{}</string>",
        xml(&data.to_string_lossy())
    ))
}

/// The earlier agent, when it runs the monitors of this data.
pub(super) fn earlier_path(system: &System, data: &Path) -> Option<PathBuf> {
    let path = agent(system, EARLIER_LABEL);
    let written = fs::read_to_string(&path).ok()?;
    let is_ours = earlier_data(data).iter().any(|one| names(&written, one));
    is_ours.then_some(path)
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn plist(call: &Call<'_>) -> String {
    let program = xml(&call.program.to_string_lossy());
    let data = xml(&call.data.to_string_lossy());
    // An empty `StartCalendarInterval` means every minute, and a run missed during sleep is called
    // on wake.
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>Program</key>
    <string>{program}</string>
    <key>ProgramArguments</key>
    <array>
        <string>apivo</string>
        <string>monitor</string>
        <string>tick</string>
    </array>
    <key>StartCalendarInterval</key>
    <dict/>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
    <key>AssociatedBundleIdentifiers</key>
    <string>{FOLDER}</string>
    <key>EnvironmentVariables</key>
    <dict>
        <key>APIVO_DATA</key>
        <string>{data}</string>
    </dict>
</dict>
</plist>
"#
    )
}

fn target(system: &System) -> String {
    let user = match system.record {
        true => 0,
        false => user_id(),
    };
    format!("gui/{user}")
}

#[cfg(unix)]
fn user_id() -> u32 {
    rustix::process::getuid().as_raw()
}

#[cfg(not(unix))]
fn user_id() -> u32 {
    0
}

/// Unload what is loaded, and wait for launchd: loading over a job being unloaded is rejected.
fn unload(system: &System, label: &str) {
    let service = format!("{}/{label}", target(system));
    if system.run("launchctl", &["bootout", &service]).is_err() {
        return;
    }
    if system.record {
        return;
    }
    for _ in 0..20 {
        if system.run("launchctl", &["print", &service]).is_err() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

pub(super) fn install(system: &System, call: &Call<'_>) -> Result<(), String> {
    let path = path(system);
    let failed = |error: std::io::Error| format!("could not write {}: {error}", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    // Two agents would run every monitor twice.
    drop_earlier(system, call.data)?;
    unload(system, LABEL);
    fs::write(&path, plist(call)).map_err(failed)?;
    let domain = target(system);
    let service = format!("{domain}/{LABEL}");
    system.run("launchctl", &["enable", &service])?;
    system.run(
        "launchctl",
        &["bootstrap", &domain, &path.to_string_lossy()],
    )?;
    system.run("launchctl", &["kickstart", &service])
}

fn delete(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("could not delete {}: {error}", path.display()))
        }
        _ => Ok(()),
    }
}

fn drop_earlier(system: &System, data: &Path) -> Result<(), String> {
    let Some(path) = earlier_path(system, data) else {
        return Ok(());
    };
    unload(system, EARLIER_LABEL);
    delete(&path)
}

pub(super) fn uninstall(system: &System, data: &Path) -> Result<(), String> {
    drop_earlier(system, data)?;
    unload(system, LABEL);
    delete(&path(system))
}

/// Only an install for this data directory: an app on other data must not take it over.
pub(super) fn is_stale(system: &System, call: &Call<'_>) -> bool {
    earlier_path(system, call.data).is_some()
        || fs::read_to_string(path(system))
            .is_ok_and(|written| written != plist(call) && names(&written, call.data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_agent_for_the_same_data_is_pointed_at_a_moved_app() {
        let home = tempfile::tempdir().unwrap();
        let system = System {
            home: home.path().to_owned(),
            record: true,
        };
        let call = |program, data| Call {
            program: Path::new(program),
            data: Path::new(data),
        };
        install(&system, &call("/cu/apivo", "/du-lieu")).unwrap();
        assert!(!is_stale(&system, &call("/cu/apivo", "/du-lieu")));
        assert!(is_stale(&system, &call("/moi/apivo", "/du-lieu")));
        assert!(!is_stale(&system, &call("/moi/apivo", "/du-lieu-thu")));
    }

    /// Installed under the earlier name, with the data folder that name had.
    #[test]
    fn an_agent_of_the_earlier_name_is_replaced_not_doubled() {
        let home = tempfile::tempdir().unwrap();
        let system = System {
            home: home.path().to_owned(),
            record: true,
        };
        let call = Call {
            program: Path::new("/moi/apivo"),
            data: Path::new("/base/dev.apivo.desktop"),
        };
        let old = agent(&system, EARLIER_LABEL);
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "<string>/base/dev.s1post.desktop</string>").unwrap();
        assert!(is_stale(&system, &call));
        let other = Call {
            data: Path::new("/base/elsewhere"),
            ..call
        };
        assert!(!is_stale(&system, &other));

        install(&system, &call).unwrap();

        assert!(!old.exists());
        assert!(path(&system).is_file());
        assert!(!is_stale(&system, &call));
        let ran = fs::read_to_string(home.path().join("lenh.txt")).unwrap();
        assert!(
            ran.contains(&format!("bootout gui/0/{EARLIER_LABEL}")),
            "{ran}"
        );
    }
}
