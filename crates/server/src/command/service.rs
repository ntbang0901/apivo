//! The files and commands that make `serve` a service of this machine: systemd on Linux, launchd on
//! macOS.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::door::error::Trouble;

/// The system account the Linux service runs as, without a login.
pub const USER: &str = "apivo";
pub const USUAL_NAME: &str = "apivo-server";
const BINARY: &str = "usr/local/bin/apivo-server";
const LINUX_DATA: &str = "/var/lib/apivo";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Linux { systemd: bool },
    Mac,
    Other,
}

/// Runs a program and returns what it printed, or what it said when it failed.
pub type Run = Box<dyn Fn(&str, &[&str]) -> Result<String, String> + Send + Sync>;

/// What installing needs to know and do about the machine, so tests can stand in for it.
pub struct Machine {
    pub system: System,
    pub uid: u32,
    pub home: PathBuf,
    /// Put in front of every system path.
    pub root: PathBuf,
    /// The program that is running.
    pub exe: PathBuf,
    /// How long a started service is given to answer.
    pub patience: Duration,
    pub run: Run,
}

impl Machine {
    pub fn this() -> Result<Self, Trouble> {
        let system = if cfg!(target_os = "linux") {
            System::Linux {
                systemd: Path::new("/run/systemd/system").is_dir(),
            }
        } else if cfg!(target_os = "macos") {
            System::Mac
        } else {
            System::Other
        };
        #[cfg(unix)]
        let uid = rustix::process::geteuid().as_raw();
        #[cfg(not(unix))]
        let uid = 0;
        Ok(Self {
            system,
            uid,
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default(),
            root: PathBuf::from("/"),
            exe: std::env::current_exe()?,
            patience: Duration::from_secs(30),
            run: Box::new(ran),
        })
    }
}

fn ran(program: &str, args: &[&str]) -> Result<String, String> {
    let done = std::process::Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("could not run {program}: {error}"))?;
    if done.status.success() {
        return Ok(String::from_utf8_lossy(&done.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&done.stderr);
    Err(format!("{program} {}: {}", args.join(" "), said.trim()))
}

/// One word of a unit file: `%` and, in a command, `$` would otherwise be replaced by systemd.
fn word(text: &str, in_command: bool) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    if text.chars().all(plain) {
        return text.into();
    }
    let mut quoted = text
        .replace('\\', r"\\")
        .replace('"', r#"\""#)
        .replace('%', "%%");
    if in_command {
        quoted = quoted.replace('$', "$$");
    }
    format!("\"{quoted}\"")
}

pub struct Unit<'a> {
    pub exe: &'a str,
    pub data: &'a str,
    /// Folders outside the data folder that backups go to.
    pub writable: Vec<String>,
    pub low_port: bool,
}

pub fn unit(unit: &Unit) -> String {
    let mut text = format!(
        "[Unit]
Description=apivo server
After=network-online.target
Wants=network-online.target
# Without this systemd gives up after a few tries, for example while the network is still coming up.
StartLimitIntervalSec=0

[Service]
ExecStart={} serve --data {}
User={USER}
",
        word(unit.exe, true),
        word(unit.data, true),
    );
    if unit.data == LINUX_DATA {
        text += "StateDirectory=apivo\nStateDirectoryMode=0700\n";
    } else {
        text += &format!("ReadWritePaths={}\n", word(unit.data, false));
    }
    for folder in &unit.writable {
        text += &format!("ReadWritePaths={}\n", word(folder, false));
    }
    if unit.low_port {
        text += "AmbientCapabilities=CAP_NET_BIND_SERVICE\n";
    }
    text += "Restart=always
RestartSec=2
TimeoutStopSec=20
MemoryMax=75%
OOMPolicy=continue
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX

[Install]
WantedBy=multi-user.target
";
    text
}

pub fn label(name: &str) -> String {
    format!("app.apivo.{name}")
}

pub fn plist(label: &str, exe: &str, data: &str, errors: &str) -> String {
    let xml = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let (label, exe, data, errors) = (xml(label), xml(exe), xml(data), xml(errors));
    // The server keeps its own log files, so only what goes wrong before that is collected here.
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{label}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{exe}</string>
		<string>serve</string>
		<string>--data</string>
		<string>{data}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<true/>
	<key>ExitTimeOut</key>
	<integer>20</integer>
	<key>StandardOutPath</key>
	<string>/dev/null</string>
	<key>StandardErrorPath</key>
	<string>{errors}</string>
</dict>
</plist>
"#
    )
}

/// Where each file of an installed service is.
pub struct Placed {
    pub binary: PathBuf,
    pub definition: PathBuf,
}

pub fn placed(machine: &Machine, name: &str) -> Placed {
    match machine.system {
        System::Mac => Placed {
            binary: machine.home.join(".local/bin/apivo-server"),
            definition: machine
                .home
                .join("Library/LaunchAgents")
                .join(format!("{}.plist", label(name))),
        },
        _ => Placed {
            binary: machine.root.join(BINARY),
            definition: machine
                .root
                .join(format!("etc/systemd/system/{name}.service")),
        },
    }
}

/// Stops the service if there is one. A machine without it says so, which is fine.
pub fn stop(machine: &Machine, name: &str) {
    let _ = match machine.system {
        System::Mac => (machine.run)(
            "launchctl",
            &["bootout", &format!("gui/{}/{}", machine.uid, label(name))],
        ),
        _ => (machine.run)("systemctl", &["stop", name]),
    };
}

/// Loads the definition and starts it, also after a restart of the machine.
pub async fn start(machine: &Machine, name: &str) -> Result<(), Trouble> {
    let failed = |said: String| Trouble::conflict(&format!("the service could not start: {said}"));
    let run = |program: &str, args: &[&str]| (machine.run)(program, args).map_err(failed);
    if machine.system != System::Mac {
        run("systemctl", &["daemon-reload"])?;
        run("systemctl", &["enable", name])?;
        run("systemctl", &["restart", name])?;
        return Ok(());
    }
    let user = format!("gui/{}", machine.uid);
    let definition = placed(machine, name).definition;
    let definition = definition.display().to_string();
    let mut tries = 0;
    loop {
        match run("launchctl", &["bootstrap", &user, &definition]) {
            Ok(_) => return Ok(()),
            Err(error) if tries == 10 => return Err(error),
            Err(_) => tries += 1,
        }
        // launchd takes a moment to let go of a service that was just removed, and refuses one the
        // user once disabled. Only then enable it: that leaves a record behind for good.
        let _ = run("launchctl", &["enable", &format!("{user}/{}", label(name))]);
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Whether the service itself is up, not merely something that answers on its port.
pub fn is_running(machine: &Machine, name: &str) -> bool {
    match machine.system {
        System::Mac => (machine.run)(
            "launchctl",
            &["print", &format!("gui/{}/{}", machine.uid, label(name))],
        )
        .is_ok_and(|said| said.contains("state = running")),
        _ => (machine.run)("systemctl", &["is-active", name])
            .is_ok_and(|said| said.trim() == "active"),
    }
}

/// The user and group the Linux service runs as, made if they are not there.
pub fn service_user(machine: &Machine) -> Result<(u32, u32), Trouble> {
    let failed =
        |said: String| Trouble::conflict(&format!("could not make the system user {USER}: {said}"));
    if (machine.run)("id", &["-u", USER]).is_err() {
        (machine.run)(
            "useradd",
            &[
                "--system",
                "--user-group",
                "--no-create-home",
                "--home-dir",
                LINUX_DATA,
                "--shell",
                "/usr/sbin/nologin",
                USER,
            ],
        )
        .map_err(failed)?;
    }
    let number = |flag: &str| {
        let said = (machine.run)("id", &[flag, USER]).map_err(failed)?;
        said.trim()
            .parse()
            .map_err(|_| failed(format!("id said {said:?}")))
    };
    Ok((number("-u")?, number("-g")?))
}

/// Gives a folder and everything in it to the service. A link is given away, never followed.
#[cfg(unix)]
pub fn give(folder: &Path, (user, group): (u32, u32)) -> io::Result<()> {
    std::os::unix::fs::lchown(folder, Some(user), Some(group))?;
    if !fs::symlink_metadata(folder)?.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(folder)? {
        give(&entry?.path(), (user, group))?;
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn give(_: &Path, _: (u32, u32)) -> io::Result<()> {
    Ok(())
}

/// Puts the running program where the service starts it from. Replacing the file by renaming works
/// while the old one still runs.
pub fn copy_program(from: &Path, to: &Path) -> io::Result<()> {
    if fs::canonicalize(to).is_ok_and(|to| fs::canonicalize(from).is_ok_and(|from| from == to)) {
        return Ok(());
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = to.with_extension("new");
    let _ = fs::remove_file(&new);
    fs::copy(from, &new)?;
    readable(&new, 0o755)?;
    fs::rename(&new, to)
}

pub fn write_definition(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, text)?;
    readable(path, 0o644)
}

/// The umask of whoever runs this must not decide who can read a program or a unit file.
#[cfg(unix)]
fn readable(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn readable(_: &Path, _: u32) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: &str = "[Unit]
Description=apivo server
After=network-online.target
Wants=network-online.target
# Without this systemd gives up after a few tries, for example while the network is still coming up.
StartLimitIntervalSec=0

[Service]
ExecStart=/usr/local/bin/apivo-server serve --data /var/lib/apivo
User=apivo
StateDirectory=apivo
StateDirectoryMode=0700
Restart=always
RestartSec=2
TimeoutStopSec=20
MemoryMax=75%
OOMPolicy=continue
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX

[Install]
WantedBy=multi-user.target
";

    fn usual() -> Unit<'static> {
        Unit {
            exe: "/usr/local/bin/apivo-server",
            data: "/var/lib/apivo",
            writable: vec![],
            low_port: false,
        }
    }

    #[test]
    fn the_unit_locks_the_service_down_to_its_data() {
        assert_eq!(unit(&usual()), UNIT);
    }

    /// With `ProtectSystem=strict` every folder the server writes to has to be named, or backups
    /// fail with "read-only file system".
    #[test]
    fn folders_outside_the_usual_one_are_opened_to_the_service() {
        let text = unit(&Unit {
            data: "/srv/team 100%/$data",
            writable: vec!["/mnt/backups".into()],
            low_port: true,
            ..usual()
        });
        for line in [
            "ExecStart=/usr/local/bin/apivo-server serve --data \"/srv/team 100%%/$$data\"",
            "ReadWritePaths=\"/srv/team 100%%/$data\"",
            "ReadWritePaths=/mnt/backups",
            "AmbientCapabilities=CAP_NET_BIND_SERVICE",
        ] {
            assert!(text.lines().any(|found| found == line), "{line}\n{text}");
        }
        assert!(!text.contains("StateDirectory"), "{text}");
    }

    #[test]
    fn the_plist_keeps_the_server_running_for_this_user() {
        let text = plist(
            "app.apivo.apivo-server",
            "/Users/an/.local/bin/apivo-server",
            "/Users/an/Library/Application Support/R&D",
            "/Users/an/Library/Logs/apivo-server.log",
        );
        assert_eq!(
            text,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>app.apivo.apivo-server</string>
	<key>ProgramArguments</key>
	<array>
		<string>/Users/an/.local/bin/apivo-server</string>
		<string>serve</string>
		<string>--data</string>
		<string>/Users/an/Library/Application Support/R&amp;D</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<true/>
	<key>ExitTimeOut</key>
	<integer>20</integer>
	<key>StandardOutPath</key>
	<string>/dev/null</string>
	<key>StandardErrorPath</key>
	<string>/Users/an/Library/Logs/apivo-server.log</string>
</dict>
</plist>
"#
        );
    }
}
