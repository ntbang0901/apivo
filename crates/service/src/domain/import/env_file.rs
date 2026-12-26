//! Theo dõi file `.env` đã nhập: báo khi file đổi, cho xem khác gì, và cập nhật khi người dùng đồng ý.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, new_debouncer};
use s1post_exchange::{Alone, Chosen, DOTENV, Source, Unreadable, looks_secret};
use s1post_local::{EnvFile, SecretInfo};
use s1post_store::{VariableDoc, new_id};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{
    all,
    gather::explain,
    journal::{self, Desk},
};
use crate::{
    ApiError, App, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
    space::{SETTLE, Space},
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("envFile.list", list),
        Route::new("envFile.diff", diff),
        Route::new("envFile.update", update),
        Route::new("envFile.forget", forget),
    ]
}

/// Giá trị đọc được từ file lần cuối, theo thứ tự trong file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Snapshot(Vec<(String, String)>);

impl Snapshot {
    pub fn new(variables: &[VariableDoc]) -> Self {
        let text = |one: &VariableDoc| {
            let value = one.value.as_ref();
            value.map(s1post_core::value_to_text).unwrap_or_default()
        };
        let row = |one: &VariableDoc| (one.name.clone(), text(one));
        Self(variables.iter().map(row).collect())
    }
}

/// Một biến lấy từ file `.env`, giá trị ở lại trên máy này.
#[derive(Clone, Deserialize, TS)]
pub(super) struct EnvValue {
    pub name: String,
    pub value: String,
    pub secret: bool,
}

const SAVED: &str = "values";

fn owner(ctx: &Ctx, environment: &str) -> Result<String, ApiError> {
    Ok(format!("env-file/{}/{environment}", ctx.space()?.id))
}

pub(super) fn save(ctx: &Ctx, file: &EnvFile, snapshot: &Snapshot) -> Result<(), ApiError> {
    let text = serde_json::to_string(snapshot)?;
    let owner = owner(ctx, &file.environment)?;
    ctx.db()
        .put_secret(ctx.app.key()?, &owner, SAVED, &text, &SecretInfo::default())?;
    Ok(ctx.db().save_env_file(&ctx.space()?.id, file)?)
}

pub(super) fn drop_saved(ctx: &Ctx, environment: &str) -> Result<(), ApiError> {
    ctx.db().forget_env_file(&ctx.space()?.id, environment)?;
    Ok(ctx.db().remove_secret(&owner(ctx, environment)?, SAVED)?)
}

pub(super) fn saved(ctx: &Ctx, environment: &str) -> Result<Option<(EnvFile, Snapshot)>, ApiError> {
    let files = ctx.db().env_files(&ctx.space()?.id)?;
    let Some(file) = files
        .into_iter()
        .find(|file| file.environment == environment)
    else {
        return Ok(None);
    };
    let text = ctx
        .db()
        .secret(ctx.app.key()?, &owner(ctx, environment)?, SAVED)?;
    let snapshot = text.map(|text| serde_json::from_str(&text)).transpose()?;
    Ok(Some((file, snapshot.unwrap_or_default())))
}

/// Đọc file cùng dấu của nó. Lấy dấu trước, để file đổi trong lúc đọc thì lần sau vẫn thấy khác.
fn read(path: &Path) -> Result<(String, Snapshot), ApiError> {
    let failed = |error: std::io::Error| ApiError::refused(explain(&error));
    let stamp = stamp(path).map_err(failed)?;
    let bytes = fs::read(path).map_err(failed)?;
    let variables = parse(&bytes).map_err(|error| {
        let line = error
            .at
            .map(|(line, _)| format!("dòng {line}: "))
            .unwrap_or_default();
        ApiError::refused(format!("{line}{}", error.message))
    })?;
    Ok((stamp, Snapshot::new(&variables)))
}

fn parse(bytes: &[u8]) -> Result<Vec<VariableDoc>, Unreadable> {
    let format = all()
        .find(|format| format.id() == DOTENV)
        .ok_or_else(|| Unreadable::new("không đọc được file .env"))?;
    let source = Source {
        name: ".env",
        bytes,
    };
    let bundle = format.read(&source, &Chosen::new(format.options(), &Map::new()), &Alone)?;
    Ok(bundle
        .environments
        .into_iter()
        .flat_map(|one| one.variables)
        .collect())
}

fn stamp(path: &Path) -> std::io::Result<String> {
    let info = fs::metadata(path)?;
    let since = info
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Ok(format!("{}:{}", since.as_nanos(), info.len()))
}

/// Đặt giá trị cho các biến của một environment. File của workspace chỉ ghi rằng biến có mặt.
pub(super) fn fill(
    desk: &mut Desk,
    environment: &str,
    values: &[EnvValue],
) -> Result<(), ApiError> {
    let mut variables = desk.variables(environment)?;
    let mut secrets = vec![];
    for one in values {
        let known = variables.iter().position(|known| known.name == one.name);
        let at = known.unwrap_or_else(|| {
            variables.push(VariableDoc {
                name: one.name.clone(),
                ..VariableDoc::default()
            });
            variables.len() - 1
        });
        let variable = &mut variables[at];
        if one.secret && !variable.secret {
            variable.secret = true;
            variable.value = None;
        }
        secrets.push(variable.secret);
    }
    desk.set_variables(environment, variables)?;
    for (one, secret) in values.iter().zip(secrets) {
        desk.set_value(
            environment,
            &one.name,
            &Value::from(one.value.clone()),
            secret,
        )?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum EnvFileState {
    Same,
    Changed,
    Missing,
}

#[derive(Serialize, TS)]
struct WatchedEnvFile {
    environment: String,
    path: String,
    state: EnvFileState,
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<WatchedEnvFile>, ApiError> {
    let files = ctx.db().env_files(&ctx.space()?.id)?;
    let known: Vec<String> = ctx.files(|files| Ok(files.environments().to_vec())).await?;
    // Environment đang nằm trong thùng rác có thể quay lại, nên chỉ ẩn chứ không quên.
    let mine = files
        .into_iter()
        .filter(|file| known.contains(&file.environment))
        .collect::<Vec<_>>();
    tokio::task::spawn_blocking(move || {
        mine.into_iter()
            .map(|file| {
                Ok(WatchedEnvFile {
                    state: state(&ctx, &file)?,
                    environment: file.environment,
                    path: file.path,
                })
            })
            .collect()
    })
    .await?
}

fn state(ctx: &Ctx, file: &EnvFile) -> Result<EnvFileState, ApiError> {
    let path = Path::new(&file.path);
    match stamp(path) {
        Err(_) => return Ok(EnvFileState::Missing),
        Ok(stamp) if stamp == file.stamp => return Ok(EnvFileState::Same),
        Ok(_) => {}
    }
    let (Ok((stamp, now)), Some((_, old))) = (read(path), saved(ctx, &file.environment)?) else {
        return Ok(EnvFileState::Changed);
    };
    if now != old {
        return Ok(EnvFileState::Changed);
    }
    // Lưu lại mà không sửa gì thì không đáng báo, và lần sau khỏi phải so.
    ctx.db().save_env_file(
        &ctx.space()?.id,
        &EnvFile {
            stamp,
            ..file.clone()
        },
    )?;
    Ok(EnvFileState::Same)
}

#[derive(Deserialize, TS)]
struct EnvironmentId {
    environment: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum EnvChangeKind {
    Added,
    Changed,
    Removed,
}

/// Một dòng khác giữa lần đọc trước và file bây giờ.
#[derive(Serialize, TS)]
struct EnvChange {
    name: String,
    kind: EnvChangeKind,
    secret: bool,
    /// `null` khi là bí mật, hoặc khi không có giá trị ở phía đó.
    before: Option<String>,
    after: Option<String>,
}

struct Compared {
    file: EnvFile,
    now: Snapshot,
    changes: Vec<EnvChange>,
}

async fn compare(ctx: &Ctx, environment: String) -> Result<Compared, ApiError> {
    let id = environment.clone();
    let layer = ctx.files(move |files| {
        files.get(&id)?;
        Ok(crate::values::Layer::read(files, &id).unwrap_or_default())
    });
    let layer = layer.await?;
    let ctx = ctx.clone();
    tokio::task::spawn_blocking(move || {
        let (file, old) = saved(&ctx, &environment)?
            .ok_or_else(|| ApiError::not_found("environment này không theo dõi file .env nào"))?;
        let (stamp, now) = read(Path::new(&file.path))?;
        let is_secret = |name: &str, value: &str| {
            let known = layer.variables.iter().find(|one| one.name == name);
            known.map_or_else(|| looks_secret(name, value), |one| one.secret)
        };
        let changes = changes(&old, &now, is_secret);
        let file = EnvFile { stamp, ..file };
        Ok(Compared { file, now, changes })
    })
    .await?
}

fn changes(
    old: &Snapshot,
    now: &Snapshot,
    is_secret: impl Fn(&str, &str) -> bool,
) -> Vec<EnvChange> {
    let find = |list: &Snapshot, name: &str| {
        list.0
            .iter()
            .find(|one| one.0 == name)
            .map(|one| one.1.clone())
    };
    let row = |name: &str, before: Option<String>, after: Option<String>| {
        let kind = match (&before, &after) {
            (None, _) => EnvChangeKind::Added,
            (_, None) => EnvChangeKind::Removed,
            _ => EnvChangeKind::Changed,
        };
        let value = after
            .as_ref()
            .or(before.as_ref())
            .map(String::as_str)
            .unwrap_or_default();
        let secret = is_secret(name, value);
        let shown = |value: Option<String>| value.filter(|_| !secret);
        EnvChange {
            name: name.to_owned(),
            kind,
            secret,
            before: shown(before),
            after: shown(after),
        }
    };
    let current = now.0.iter().filter_map(|(name, value)| {
        let before = find(old, name);
        (before.as_ref() != Some(value)).then(|| row(name, before, Some(value.clone())))
    });
    let is_gone = |(name, _): &&(String, String)| find(now, name).is_none();
    let gone = old.0.iter().filter(is_gone);
    let gone = gone.map(|(name, value)| row(name, Some(value.clone()), None));
    current.chain(gone).collect()
}

async fn diff(ctx: Ctx, params: EnvironmentId) -> Result<Vec<EnvChange>, ApiError> {
    Ok(compare(&ctx, params.environment).await?.changes)
}

#[derive(Serialize, TS)]
struct EnvFileUpdated {
    /// Dùng với `import.undo`.
    id: String,
    changes: usize,
}

async fn update(ctx: Ctx, params: EnvironmentId) -> Result<EnvFileUpdated, ApiError> {
    let environment = params.environment;
    let Compared { file, now, changes } = compare(&ctx, environment.clone()).await?;
    let count = changes.len();
    let ((), done) = journal::run(&ctx, move |desk| {
        let find = |name: &str| {
            now.0
                .iter()
                .find(|one| one.0 == name)
                .map(|one| one.1.clone())
        };
        let (gone, kept): (Vec<_>, Vec<_>) = changes
            .into_iter()
            .partition(|one| one.kind == EnvChangeKind::Removed);
        let values: Vec<EnvValue> = kept
            .into_iter()
            .map(|one| EnvValue {
                value: find(&one.name).unwrap_or_default(),
                name: one.name,
                secret: one.secret,
            })
            .collect();
        fill(desk, &environment, &values)?;
        let mut variables = desk.variables(&environment)?;
        // Biến có giá trị chung là do người khác viết vào workspace, không phải của file này.
        variables
            .retain(|one| one.value.is_some() || !gone.iter().any(|gone| gone.name == one.name));
        desk.set_variables(&environment, variables)?;
        for one in &gone {
            desk.forget_value(&environment, &one.name)?;
        }
        desk.watch(file, &now)
    })
    .await?;
    let id = new_id();
    ctx.app.imports().remember(id.clone(), done);
    Ok(EnvFileUpdated { id, changes: count })
}

/// Thôi theo dõi. Giá trị đã nhập vẫn còn.
async fn forget(ctx: Ctx, params: EnvironmentId) -> Result<(), ApiError> {
    drop_saved(&ctx, &params.environment)?;
    watch(&ctx.app, ctx.space()?);
    ctx.emit(AppEvent::EnvFilesChanged);
    Ok(())
}

/// Nghe mọi file `.env` của workspace này. Không nghe được thì người dùng vẫn thấy file đã đổi khi
/// quay lại cửa sổ, vì lúc đó giao diện hỏi lại.
pub(crate) fn watch(app: &App, space: &Arc<Space>) {
    let files = app.db().env_files(&space.id).unwrap_or_default();
    // Hệ điều hành báo bằng đường dẫn thật, không qua symlink.
    let real = |file: EnvFile| {
        let path = PathBuf::from(file.path);
        let dir = fs::canonicalize(path.parent()?).ok()?;
        Some(dir.join(path.file_name()?))
    };
    let paths: HashSet<PathBuf> = files.into_iter().filter_map(real).collect();
    let dirs: HashSet<PathBuf> = paths
        .iter()
        .filter_map(|path| path.parent().map(Path::to_owned))
        .collect();
    let (id, app) = (space.id.clone(), app.downgrade());
    let heard = move |result: DebounceEventResult| {
        let (Some(app), Ok(events)) = (app.upgrade(), result) else {
            return;
        };
        if events
            .iter()
            .any(|event| event.paths.iter().any(|path| paths.contains(path)))
        {
            app.emit(Some(id.clone()), AppEvent::EnvFilesChanged);
        }
    };
    let watcher = (!dirs.is_empty())
        .then(|| new_debouncer(SETTLE, None, heard).ok())
        .flatten();
    space.watch_env_files(watcher.map(|mut watcher| {
        for dir in dirs {
            let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
        }
        watcher
    }));
}
