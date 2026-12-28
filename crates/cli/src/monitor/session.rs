//! Opens the app core for one command, and finds what the user names.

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

/// Opens this machine's data next to an app that may be running.
pub fn options() -> Result<Options> {
    let data_dir = machine::data_dir()?;
    // Background runs must call this very program, not a link to it.
    let program = env::current_exe()
        .ok()
        .map(|program| program.canonicalize().unwrap_or(program))
        .filter(|_| !cfg!(windows));
    Ok(Options {
        key: Arc::new(FileKey(data_dir.join("key"))),
        data_dir,
        // External stores that fetch through a command look for it with this shell, as when the app is open.
        shell: Shell::Login,
        program,
        bin_dirs: vec![],
    })
}

pub fn app() -> Result<App> {
    App::start_beside(options()?).map_err(failed)
}

/// Unlocks a password-protected vault when the password is given, so the run can use its values.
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
            .map_err(|_| anyhow!("the password in {PASSWORD} does not unlock the vault"))?;
    }
    Ok(())
}

/// The workspace the user names, or the one holding the current folder.
pub fn workspace_root(given: Option<&Path>) -> Result<PathBuf> {
    if let Some(given) = given {
        if !Workspace::is_workspace(given) {
            bail!("{}: not an s1post workspace", given.display());
        }
        return Ok(given.to_owned());
    }
    let here = env::current_dir().context("cannot determine the current folder")?;
    let found = here
        .ancestors()
        .find(|place| Workspace::is_workspace(place));
    found
        .map(Path::to_owned)
        .context("this folder is not inside a workspace. Add --workspace <FOLDER>")
}

pub struct Session {
    pub app: App,
    /// ID of the workspace.
    pub workspace: String,
    pub root: PathBuf,
}

impl Session {
    pub async fn open(given: &[PathBuf]) -> Result<Self> {
        if given.len() > 1 {
            bail!("this command takes only one --workspace");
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

    /// Reads the workspace files, to turn typed names into IDs and back.
    pub fn files(&self) -> Result<Workspace> {
        Workspace::open(&self.root).with_context(|| self.root.display().to_string())
    }

    pub async fn monitors(&self) -> Result<Vec<Value>> {
        match self.call("monitor.list", json!({})).await? {
            Value::Array(all) => Ok(all),
            _ => Ok(vec![]),
        }
    }

    /// Deleted monitors count only with `removed_too`, and only when no existing one matches.
    pub async fn monitor(&self, typed: &str, removed_too: bool) -> Result<Value> {
        let all = self.monitors().await?;
        let (removed, mut kept): (Vec<Value>, Vec<Value>) =
            all.into_iter().partition(|one| !one["removedAt"].is_null());
        if removed_too && !kept.iter().any(|one| is_called(one, typed)) {
            kept.extend(removed);
        }
        pick(&kept, typed)
    }

    /// Prefer the deleted one, so a name shared with an existing monitor can still be restored.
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

/// By ID, then exact name, then name ignoring case.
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
            "no monitor \"{}\". List them with: s1post monitor list",
            clean(typed)
        ),
        _ => {
            let ids: Vec<&str> = found.iter().filter_map(|one| one["id"].as_str()).collect();
            bail!(
                "{} monitors are named \"{}\". Use an ID: {}",
                found.len(),
                clean(typed),
                ids.join(", ")
            )
        }
    }
}

/// Why the file cannot be read. Everything read from such a file is only a default, not what the user
/// set. A bad schedule is different: the file still reads and can be edited.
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
