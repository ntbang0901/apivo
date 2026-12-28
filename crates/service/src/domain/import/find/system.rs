use std::{
    env,
    path::{Path, PathBuf},
};

use s1post_shared::import::files::read_up_to;

use super::{LARGEST, OtherApp};

const EDITORS: [&str; 4] = ["Code", "Code - Insiders", "VSCodium", "Cursor"];
pub(super) const THUNDER: &str = "User/globalStorage/rangav.vscode-thunder-client";

/// What decides where an app keeps data.
pub(super) struct System {
    pub(super) home: PathBuf,
    /// Where apps keep configuration, different per operating system.
    pub(super) config: Vec<PathBuf>,
}

impl System {
    /// With a specified home directory, environment variables must not lead outside it.
    pub(super) fn current(home: PathBuf, given: bool) -> Self {
        let named = |name: &str| {
            let value = env::var_os(name).filter(|_| !given).map(PathBuf::from);
            value.filter(|dir| dir.is_absolute())
        };
        let config = match env::consts::OS {
            "macos" => vec![home.join("Library/Application Support")],
            "windows" => {
                vec![named("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming"))]
            }
            _ => vec![named("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"))],
        };
        Self { home, config }
    }

    pub(super) fn shown(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        }
    }

    /// The place the user set for Thunder Client in the editor settings. The path typed may be the
    /// data directory itself or the directory holding `thunder-tests`.
    pub(super) fn moved_thunder(&self) -> impl Iterator<Item = PathBuf> {
        let settings = EDITORS.iter().flat_map(|editor| {
            let under = move |config: &PathBuf| config.join(editor).join("User/settings.json");
            self.config.iter().map(under)
        });
        settings
            .filter_map(|path| read_up_to(&path, LARGEST).ok())
            .filter_map(|bytes| custom_location(&String::from_utf8_lossy(&bytes)))
            .filter(|path| path.is_absolute())
            .flat_map(|path| [path.join("thunder-tests"), path])
    }

    /// The directory of `app` wherever it may be.
    pub(super) fn roots(&self, app: OtherApp) -> Vec<PathBuf> {
        let under = |name: &str| {
            let found = self.config.iter().map(|config| config.join(name));
            found.collect::<Vec<_>>()
        };
        let linux = env::consts::OS == "linux";
        match app {
            OtherApp::Insomnia => {
                let mut roots = under("Insomnia");
                if linux {
                    // Flatpak and Snap installs keep data elsewhere.
                    roots.extend([
                        self.home
                            .join(".var/app/rest.insomnia.Insomnia/config/Insomnia"),
                        self.home.join("snap/insomnia/current/.config/Insomnia"),
                    ]);
                }
                roots
            }
            OtherApp::ThunderClient => EDITORS
                .iter()
                .flat_map(|editor| under(&format!("{editor}/{THUNDER}")))
                .collect(),
            OtherApp::Bruno => under("bruno"),
        }
    }
}

/// VS Code settings are JSON with comments and trailing commas, so only that one entry is taken.
fn custom_location(settings: &str) -> Option<PathBuf> {
    const KEY: &str = "\"thunder-client.customLocation\"";
    let written = settings
        .lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with("//"))
        .find_map(|line| Some(line.split_once(KEY)?.1))?;
    let value = written.trim_start().strip_prefix(':')?;
    let mut read = serde_json::Deserializer::from_str(value).into_iter::<String>();
    read.next()?.ok().map(PathBuf::from)
}
