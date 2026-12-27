//! Mở phần ruột của app cho một lệnh, và tìm thứ người dùng gọi tên.

use std::{
    env,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_local::FileKey;
use s1post_service::{ApiError, App, Options, Shell};
use s1post_store::{Doc, Entry, Workspace};
use serde_json::{Value, json};

use crate::{machine, text::clean, vault::PASSWORD};

pub fn failed(error: ApiError) -> anyhow::Error {
    anyhow!(error.message)
}

/// Mở dữ liệu của máy này cạnh app có thể đang chạy.
pub fn options() -> Result<Options> {
    let data_dir = machine::data_dir()?;
    // Chạy nền phải gọi đúng chương trình này, không phải lối tắt trỏ tới nó.
    let program = env::current_exe()
        .ok()
        .map(|program| program.canonicalize().unwrap_or(program))
        .filter(|_| !cfg!(windows));
    Ok(Options {
        key: Arc::new(FileKey(data_dir.join("key"))),
        data_dir,
        shell: Shell::Off,
        program,
        bin_dirs: vec![],
    })
}

pub fn app() -> Result<App> {
    App::start_beside(options()?).map_err(failed)
}

/// Két có mật khẩu và người chạy đã đưa mật khẩu thì mở, để lượt chạy dùng được giá trị trong đó.
pub async fn unlock(app: &App) -> Result<()> {
    let Some(password) = env::var(PASSWORD).ok().filter(|text| !text.is_empty()) else {
        return Ok(());
    };
    let state = app
        .call(None, "vault.state", json!({}))
        .await
        .map_err(failed)?;
    if state["locked"] == true {
        let params = json!({ "words": password, "recovery": false });
        app.call(None, "vault.unlock", params)
            .await
            .map_err(|_| anyhow!("mật khẩu trong {PASSWORD} không mở được két"))?;
    }
    Ok(())
}

/// Workspace người dùng chỉ, hoặc cái chứa thư mục đang đứng.
pub fn workspace_root(given: Option<&Path>) -> Result<PathBuf> {
    if let Some(given) = given {
        if !Workspace::is_workspace(given) {
            bail!("{}: không phải workspace của s1post", given.display());
        }
        return Ok(given.to_owned());
    }
    let here = env::current_dir().context("không biết đang đứng ở thư mục nào")?;
    let found = here
        .ancestors()
        .find(|place| Workspace::is_workspace(place));
    found
        .map(Path::to_owned)
        .context("thư mục này không nằm trong workspace nào. Thêm --workspace <THƯ MỤC>")
}

pub struct Session {
    pub app: App,
    /// ID của workspace.
    pub workspace: String,
    pub root: PathBuf,
}

impl Session {
    pub async fn open(given: &[PathBuf]) -> Result<Self> {
        if given.len() > 1 {
            bail!("lệnh này chỉ nhận một --workspace");
        }
        let root = workspace_root(given.first().map(PathBuf::as_path))?;
        let root = std::path::absolute(&root)?;
        let app = app()?;
        let workspace = app.attach(&root).await.map_err(failed)?;
        Ok(Self {
            app,
            workspace,
            root,
        })
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value> {
        let workspace = Some(self.workspace.as_str());
        self.app
            .call(workspace, method, params)
            .await
            .map_err(failed)
    }

    /// Đọc file của workspace, để đổi tên người dùng gõ thành ID và ngược lại.
    pub fn files(&self) -> Result<Workspace> {
        Workspace::open(&self.root).with_context(|| self.root.display().to_string())
    }

    pub async fn monitors(&self) -> Result<Vec<Value>> {
        match self.call("monitor.list", json!({})).await? {
            Value::Array(all) => Ok(all),
            _ => Ok(vec![]),
        }
    }

    /// Monitor đã xóa chỉ được tính khi `removed_too`, và chỉ khi không cái nào còn đó khớp.
    pub async fn monitor(&self, typed: &str, removed_too: bool) -> Result<Value> {
        let all = self.monitors().await?;
        let (removed, mut kept): (Vec<Value>, Vec<Value>) =
            all.into_iter().partition(|one| !one["removedAt"].is_null());
        if removed_too && !kept.iter().any(|one| is_called(one, typed)) {
            kept.extend(removed);
        }
        pick(&kept, typed)
    }

    /// Ưu tiên cái đã xóa, để tên trùng với một monitor còn đó vẫn lấy lại được.
    pub async fn removed_monitor(&self, typed: &str) -> Result<Value> {
        let all = self.monitors().await?;
        let removed: Vec<Value> = all
            .iter()
            .filter(|one| !one["removedAt"].is_null())
            .cloned()
            .collect();
        pick(&removed, typed).or_else(|_| pick(&all, typed))
    }
}

fn is_called(monitor: &Value, typed: &str) -> bool {
    let same = |name: &str| name.to_lowercase() == typed.to_lowercase();
    monitor["id"] == typed || monitor["name"].as_str().is_some_and(same)
}

/// Theo ID, rồi theo đúng tên, rồi theo tên không kể hoa thường.
fn pick(all: &[Value], typed: &str) -> Result<Value> {
    if let Some(found) = all.iter().find(|one| one["id"] == typed) {
        return Ok(found.clone());
    }
    let lower = typed.to_lowercase();
    let named = |exact: bool| -> Vec<&Value> {
        let same = |name: &str| match exact {
            true => name == typed,
            false => name.to_lowercase() == lower,
        };
        let found = all
            .iter()
            .filter(|one| one["name"].as_str().is_some_and(same));
        found.collect()
    };
    let mut found = named(true);
    if found.is_empty() {
        found = named(false);
    }
    match found[..] {
        [one] => Ok(one.clone()),
        [] => bail!(
            "không có monitor \"{}\". Xem danh sách: s1post monitor list",
            clean(typed)
        ),
        _ => {
            let ids: Vec<&str> = found.iter().filter_map(|one| one["id"].as_str()).collect();
            bail!(
                "có {} monitor tên \"{}\". Gọi bằng ID: {}",
                found.len(),
                clean(typed),
                ids.join(", ")
            )
        }
    }
}

pub fn id_of(monitor: &Value) -> &str {
    monitor["id"].as_str().unwrap_or_default()
}

pub fn name_of(monitor: &Value) -> String {
    clean(monitor["name"].as_str().unwrap_or_default()).into_owned()
}

/// Tên các folder từ collection tới phần tử, rồi tên của nó.
fn path_of(files: &Workspace, id: &str) -> Vec<String> {
    let line = files.lineage(id).into_iter().rev();
    line.map(|entry| entry.doc.name().to_owned()).collect()
}

fn only(files: &Workspace, found: Vec<&Entry>, what: &str, typed: &str) -> Result<String> {
    match found[..] {
        [one] => Ok(one.id.clone()),
        [] => bail!("workspace không có {what} \"{}\"", clean(typed)),
        _ => {
            let places: Vec<String> = found
                .iter()
                .map(|entry| format!("{} ({})", path_of(files, &entry.id).join("/"), entry.id))
                .collect();
            bail!(
                "có nhiều {what} khớp \"{}\": {}. Ghi ID hoặc đường dẫn đầy đủ",
                clean(typed),
                clean(&places.join(", "))
            )
        }
    }
}

pub fn collection(files: &Workspace, typed: &str) -> Result<String> {
    let all = files
        .collections()
        .iter()
        .filter_map(|id| files.get(id).ok());
    let found = all
        .filter(|entry| entry.id == typed || entry.doc.name() == typed)
        .collect();
    only(files, found, "collection", typed)
}

pub fn environment(files: &Workspace, typed: &str) -> Result<String> {
    let all = files
        .environments()
        .iter()
        .filter_map(|id| files.get(id).ok());
    let found = all
        .filter(|entry| entry.id == typed || entry.doc.name() == typed)
        .collect();
    only(files, found, "environment", typed)
}

/// Folder hay request, gọi bằng ID, tên hoặc đường dẫn "Folder/Request".
pub fn item(files: &Workspace, within: Option<&str>, typed: &str) -> Result<String> {
    let inside =
        |id: &str| within.is_none_or(|top| files.lineage(id).iter().any(|entry| entry.id == top));
    let found = files
        .entries()
        .filter(|entry| matches!(entry.doc.as_ref(), Doc::Folder(_) | Doc::Request(_)))
        .filter(|entry| inside(&entry.id))
        .filter(|entry| {
            let path = path_of(files, &entry.id);
            entry.id == typed
                || entry.doc.name() == typed
                || path.join("/") == typed
                || path.get(1..).is_some_and(|rest| rest.join("/") == typed)
        });
    let mut found: Vec<&Entry> = found.collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    only(files, found, "folder hay request", typed)
}

/// ID các request nằm trong những phần tử này, theo đúng thứ tự đã ghi.
pub fn requests_in(files: &Workspace, items: &[String]) -> Vec<String> {
    let mut found: Vec<String> = vec![];
    let mut waiting: Vec<String> = items.iter().rev().cloned().collect();
    while let Some(id) = waiting.pop() {
        let Ok(entry) = files.get(&id) else { continue };
        if matches!(entry.doc.as_ref(), Doc::Request(_)) && !found.contains(&id) {
            found.push(id);
        }
        waiting.extend(entry.children.iter().rev().cloned());
    }
    found
}
