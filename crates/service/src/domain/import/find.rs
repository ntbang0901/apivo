//! Tìm dữ liệu của app khác ở chỗ mặc định trên máy này. Chỉ đọc khi người dùng bấm, và không ghi gì vào
//! thư mục của app khác.

use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::files::read_up_to;
use crate::{ApiError, ctx::Ctx};

#[derive(Clone, Copy, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum OtherApp {
    Insomnia,
    ThunderClient,
    Bruno,
}

#[derive(Deserialize, TS)]
pub(super) struct FindData {
    app: OtherApp,
    /// `false` chỉ hỏi sẽ đọc những đâu, chưa đọc gì.
    look: bool,
}

#[derive(Debug, Default, Serialize, TS)]
pub(super) struct FoundData {
    /// Những nơi được tìm, viết gọn bằng `~` để người dùng đọc.
    searched: Vec<String>,
    places: Vec<FoundPlace>,
}

#[derive(Debug, Serialize, TS)]
pub(super) struct FoundPlace {
    /// Đường dẫn để nhập: một thư mục, hoặc file đại diện cho thư mục đó.
    path: String,
    shown: String,
    requests: Option<usize>,
    /// Mili giây từ 1970.
    #[ts(type = "number | null")]
    modified: Option<u64>,
}

/// File dữ liệu lớn hơn mức này thì không đếm request.
const COUNTED: u64 = 32 * 1024 * 1024;
/// Đủ để đếm một collection lớn mà không đi lạc vào cả ổ đĩa.
const MOST_FILES: usize = 10_000;

const EDITORS: [&str; 4] = ["Code", "Code - Insiders", "VSCodium", "Cursor"];
const THUNDER: &str = "User/globalStorage/rangav.vscode-thunder-client";

pub(super) async fn find(ctx: Ctx, params: FindData) -> Result<FoundData, ApiError> {
    let home = ctx.app.home();
    let (home, given) = home.ok_or_else(|| ApiError::refused("không biết thư mục nhà ở đâu"))?;
    let found = tokio::task::spawn_blocking(move || {
        let system = System::current(home, given);
        search(&system, params.app, params.look)
    });
    Ok(found.await?)
}

/// Những gì quyết định chỗ một app cất dữ liệu.
pub(super) struct System {
    home: PathBuf,
    /// Nơi các app để cấu hình, mỗi hệ điều hành một kiểu.
    config: Vec<PathBuf>,
}

impl System {
    /// Với thư mục nhà được chỉ định thì biến môi trường của máy không được dẫn ra ngoài nó.
    fn current(home: PathBuf, given: bool) -> Self {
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

    fn shown(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        }
    }

    /// Chỗ người dùng tự đặt cho Thunder Client trong cài đặt của editor. Đường dẫn họ gõ có thể là
    /// chính thư mục dữ liệu, hoặc thư mục chứa `thunder-tests`.
    fn moved_thunder(&self) -> impl Iterator<Item = PathBuf> {
        let settings = EDITORS.iter().flat_map(|editor| {
            let under = move |config: &PathBuf| config.join(editor).join("User/settings.json");
            self.config.iter().map(under)
        });
        settings
            .filter_map(|path| read_up_to(&path, COUNTED).ok())
            .filter_map(|bytes| custom_location(&String::from_utf8_lossy(&bytes)))
            .filter(|path| path.is_absolute())
            .flat_map(|path| [path.join("thunder-tests"), path])
    }

    /// Thư mục của `app` ở mọi nơi nó có thể nằm.
    fn roots(&self, app: OtherApp) -> Vec<PathBuf> {
        let under = |name: &str| {
            let found = self.config.iter().map(|config| config.join(name));
            found.collect::<Vec<_>>()
        };
        let linux = env::consts::OS == "linux";
        match app {
            OtherApp::Insomnia => {
                let mut roots = under("Insomnia");
                if linux {
                    // Bản cài bằng Flatpak và Snap để dữ liệu ở chỗ riêng.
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

pub(super) fn search(system: &System, app: OtherApp, look: bool) -> FoundData {
    let roots = system.roots(app);
    let searched = roots.iter().map(|root| system.shown(root)).collect();
    if !look {
        return FoundData {
            searched,
            places: vec![],
        };
    }
    let places = match app {
        OtherApp::Insomnia => roots
            .iter()
            .filter_map(|root| insomnia(system, root))
            .collect(),
        OtherApp::ThunderClient => roots
            .iter()
            .cloned()
            .chain(system.moved_thunder())
            .collect::<BTreeSet<_>>()
            .iter()
            .filter_map(|root| thunder(system, root))
            .collect(),
        OtherApp::Bruno => roots.iter().flat_map(|root| bruno(system, root)).collect(),
    };
    FoundData { searched, places }
}

/// File cài đặt của VS Code là JSON có chú thích và dấu phẩy thừa, nên chỉ lấy đúng một mục.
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

fn modified(path: &Path) -> Option<u64> {
    let time = fs::metadata(path).ok()?.modified().ok()?;
    time.duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis()
        .try_into()
        .ok()
}

fn place(
    system: &System,
    path: &Path,
    shown: &Path,
    requests: Option<usize>,
    changed: Option<u64>,
) -> FoundPlace {
    FoundPlace {
        path: path.display().to_string(),
        shown: system.shown(shown),
        requests,
        modified: changed,
    }
}

fn insomnia(system: &System, root: &Path) -> Option<FoundPlace> {
    let workspaces = root.join("insomnia.Workspace.db");
    if !workspaces.is_file() {
        return None;
    }
    let requests = root.join("insomnia.Request.db");
    let count = read_up_to(&requests, COUNTED).ok().map(|bytes| {
        let mut alive = BTreeSet::new();
        for line in String::from_utf8_lossy(&bytes).lines() {
            let Ok(record) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let Some(id) = record["_id"].as_str() else {
                continue;
            };
            if record["$$deleted"] == Value::Bool(true) {
                alive.remove(id);
            } else {
                alive.insert(id.to_owned());
            }
        }
        alive.len()
    });
    let changed = modified(&requests).max(modified(&workspaces));
    Some(place(system, &workspaces, root, count, changed))
}

/// Số request trong một file JSON của Thunder Client: cả một mảng, hoặc mục `requests`.
fn thunder_requests(path: &Path) -> usize {
    let value: Option<Value> = read_up_to(path, COUNTED)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let list = value
        .as_ref()
        .map(|value| value.get("requests").unwrap_or(value));
    list.and_then(Value::as_array).map_or(0, Vec::len)
}

fn thunder(system: &System, root: &Path) -> Option<FoundPlace> {
    let flat = ["thunderCollection.json", "thunderclient.json"].map(|name| root.join(name));
    let split: Vec<PathBuf> = fs::read_dir(root.join("collections"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .take(MOST_FILES)
        .collect();
    if split.is_empty() && !flat.iter().any(|file| file.is_file()) {
        return None;
    }
    let count = thunder_requests(&flat[1])
        + split
            .iter()
            .map(|path| thunder_requests(path))
            .sum::<usize>();
    let changed = flat
        .iter()
        .chain(&split)
        .filter_map(|path| modified(path))
        .max();
    Some(place(system, root, root, Some(count), changed))
}

fn is_collection(dir: &Path) -> bool {
    ["bruno.json", "opencollection.yml"]
        .iter()
        .any(|name| dir.join(name).is_file())
}

/// Số file request trong một collection Bruno.
fn bruno_requests(dir: &Path) -> usize {
    let mut waiting = vec![dir.to_owned()];
    let (mut seen, mut count) = (0, 0);
    while let Some(dir) = waiting.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            seen += 1;
            if seen > MOST_FILES {
                return count;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !name.starts_with('.')
                    && !["node_modules", "environments"].contains(&name.as_str())
                {
                    waiting.push(entry.path());
                }
            } else if [".bru", ".yml"].iter().any(|end| name.ends_with(end))
                && ![
                    "collection.bru",
                    "folder.bru",
                    "folder.yml",
                    "opencollection.yml",
                ]
                .contains(&name.as_str())
            {
                count += 1;
            }
        }
    }
    count
}

/// Bruno để collection ở nơi người dùng chọn, và ghi lại những nơi đã mở.
fn bruno(system: &System, root: &Path) -> Vec<FoundPlace> {
    let preferences: Value = read_up_to(&root.join("preferences.json"), COUNTED)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let paths = |value: &Value| {
        let list = value.as_array().into_iter().flatten();
        list.filter_map(Value::as_str)
            .map(PathBuf::from)
            .collect::<Vec<_>>()
    };
    let mut candidates = paths(&preferences["lastOpenedCollections"]);
    let mut workspaces = paths(&preferences["workspaces"]["lastOpenedWorkspaces"]);
    workspaces.push(root.join("default-workspace"));
    for workspace in workspaces {
        let listed = fs::read_to_string(workspace.join("workspace.yml")).unwrap_or_default();
        candidates.extend(listed.lines().filter_map(|line| {
            let path = line
                .trim_start()
                .trim_start_matches("- ")
                .strip_prefix("path:")?;
            Some(workspace.join(path.trim().trim_matches(['"', '\''])))
        }));
        let inside = fs::read_dir(workspace.join("collections"));
        candidates.extend(
            inside
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path()),
        );
    }
    let mut seen = BTreeSet::new();
    candidates
        .into_iter()
        .filter(|dir| is_collection(dir))
        .filter(|dir| seen.insert(fs::canonicalize(dir).unwrap_or_else(|_| dir.clone())))
        .map(|dir| {
            let changed = modified(&dir);
            place(system, &dir, &dir, Some(bruno_requests(&dir)), changed)
        })
        .collect()
}

#[cfg(test)]
mod tests;
