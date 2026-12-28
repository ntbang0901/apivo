//! macOS LaunchAgent.

use std::{fs, path::PathBuf, thread, time::Duration};

use super::{Call, System};

const LABEL: &str = if cfg!(debug_assertions) {
    "dev.s1post.desktop.monitor.dev"
} else {
    "dev.s1post.desktop.monitor"
};
const APP: &str = "dev.s1post.desktop";

pub(super) fn path(system: &System) -> PathBuf {
    system
        .home
        .join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"))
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
        <string>s1post</string>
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
    <string>{APP}</string>
    <key>EnvironmentVariables</key>
    <dict>
        <key>S1POST_DATA</key>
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
fn unload(system: &System) {
    let service = format!("{}/{LABEL}", target(system));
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
    unload(system);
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

pub(super) fn uninstall(system: &System) -> Result<(), String> {
    unload(system);
    let path = path(system);
    match fs::remove_file(&path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("could not delete {}: {error}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Only an install for this data directory: an app on other data must not take it over.
pub(super) fn is_stale(system: &System, call: &Call<'_>) -> bool {
    let ours = format!("<string>{}</string>", xml(&call.data.to_string_lossy()));
    fs::read_to_string(path(system))
        .is_ok_and(|written| written != plist(call) && written.contains(&ours))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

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
        install(&system, &call("/cu/s1post", "/du-lieu")).unwrap();
        assert!(!is_stale(&system, &call("/cu/s1post", "/du-lieu")));
        assert!(is_stale(&system, &call("/moi/s1post", "/du-lieu")));
        assert!(!is_stale(&system, &call("/moi/s1post", "/du-lieu-thu")));
    }
}
