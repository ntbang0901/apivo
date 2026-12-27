//! Mở phần ruột của app cho một lệnh, và tìm thứ người dùng gọi tên.

use std::{
    env,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_local::FileKey;
use s1post_service::{ApiError, App, Options, Shell};
use s1post_store::Workspace;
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
        // Kho ngoài lấy giá trị bằng lệnh tìm lệnh đó theo shell này, như khi app đang mở.
        shell: Shell::Login,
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

/// Lỗi của file không đọc được. Mọi thứ đọc ra từ file đó chỉ là mặc định, không phải điều người
/// dùng đã đặt. Lịch sai thì khác: file vẫn đọc được và sửa được.
pub fn unreadable(monitor: &Value) -> Option<String> {
    let nothing_read = monitor["targets"].as_array().is_some_and(Vec::is_empty)
        && monitor["schedule"]["cron"] == "";
    let problem = monitor["problem"].as_str().filter(|_| nothing_read);
    problem.map(|problem| clean(problem).into_owned())
}

pub fn id_of(monitor: &Value) -> &str {
    monitor["id"].as_str().unwrap_or_default()
}

pub fn name_of(monitor: &Value) -> String {
    clean(monitor["name"].as_str().unwrap_or_default()).into_owned()
}
