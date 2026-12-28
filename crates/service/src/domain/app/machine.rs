//! What machine runs the app, enough to guess why it fails here and not elsewhere.

use std::{env, fs, path::Path};

/// Operating system name, version and chip type.
pub(super) fn system() -> String {
    let named = match env::consts::OS {
        "linux" => fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|text| value_of(&text, "PRETTY_NAME=")),
        "macos" => fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist")
            .ok()
            .and_then(|text| mac_version(&text)),
        _ => None,
    };
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").ok();
    let parts = [
        named.unwrap_or_else(|| env::consts::OS.into()),
        kernel.map_or_else(String::new, |kernel| format!("kernel {}", kernel.trim())),
        env::consts::ARCH.into(),
    ];
    join(&parts)
}

/// Desktop environment and graphics driver on Linux, where they often leave the window blank.
pub(super) fn desktop() -> Option<String> {
    if env::consts::OS != "linux" {
        return None;
    }
    let read = |name: &str| env::var(name).unwrap_or_default();
    let drivers = ["nvidia", "nouveau", "amdgpu", "radeon", "i915", "xe"]
        .into_iter()
        .filter(|name| Path::new("/sys/module").join(name).exists())
        .collect::<Vec<_>>();
    let package = env::var_os("APPIMAGE").map_or("", |_| "AppImage");
    Some(join(&[
        read("XDG_CURRENT_DESKTOP"),
        read("XDG_SESSION_TYPE"),
        drivers.join(" + "),
        package.into(),
    ]))
}

fn join(parts: &[String]) -> String {
    let parts = parts.iter().map(String::as_str);
    parts
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn value_of(text: &str, name: &str) -> Option<String> {
    let line = text.lines().find_map(|line| line.strip_prefix(name))?;
    Some(line.trim_matches('"').into())
}

fn mac_version(plist: &str) -> Option<String> {
    let (_, rest) = plist.split_once("<key>ProductVersion</key>")?;
    let (_, rest) = rest.split_once("<string>")?;
    Some(format!("macOS {}", rest.split('<').next()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_out_of_the_files_of_each_system() {
        let linux = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n";
        assert_eq!(value_of(linux, "PRETTY_NAME=").unwrap(), "Arch Linux");
        let mac = "<key>ProductName</key>\n<string>macOS</string>\n\
                   <key>ProductVersion</key>\n\t<string>15.2</string>";
        assert_eq!(mac_version(mac).unwrap(), "macOS 15.2");
        assert_eq!(
            join(&["KDE".into(), String::new(), "wayland".into()]),
            "KDE, wayland"
        );
    }
}
