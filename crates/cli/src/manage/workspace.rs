//! `s1post workspace …`: các workspace trên máy này.

mod activity;
mod context;

use std::{
    env, fs, path,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use s1post_local::{Db, WorkspaceRow};
use s1post_shared::{
    trash,
    workspace::{holds_home, is_scratch, local_id, own_paths, real},
};
use s1post_store::{Doc, GLOBALS, Kind, Workspace};
use serde_json::{Value, json};
use time::UtcOffset;

use super::{
    find,
    out::{Out, table},
    space::{self, Space},
};
use crate::{
    args::WorkspaceCommand,
    fail::{Code, Fail},
    vault,
};

/// Thay thùng rác của máy, như app.
const BIN: &str = "S1POST_TRASH";

pub async fn run(
    command: WorkspaceCommand,
    chosen: Option<&str>,
    out: &Out,
    offset: UtcOffset,
) -> Result<u8> {
    let open = |place: &Option<String>| space::open(place.as_deref().or(chosen), None);
    match command {
        WorkspaceCommand::List { filter, all } => list(filter.as_deref(), all, out)?,
        WorkspaceCommand::Get { place } => get(&open(&place)?, out)?,
        WorkspaceCommand::Context {
            place,
            section,
            limit,
        } => context::run(&open(&place)?, &section, limit, out, offset)?,
        WorkspaceCommand::Activity {
            place,
            limit,
            contributor,
            kinds,
            markdown,
            brief,
        } => {
            let wanted = activity::Wanted {
                limit,
                contributor,
                kinds,
                markdown,
                brief,
            };
            activity::run(&open(&place)?, &wanted, out, offset)?
        }
        WorkspaceCommand::Create {
            dir,
            name,
            description,
        } => create(&dir, name.as_deref(), description.as_deref(), out)?,
        WorkspaceCommand::Delete { place } => {
            delete(&space::open(Some(&place), None)?, out).await?
        }
        WorkspaceCommand::Add { dir } => add(&dir, out)?,
        WorkspaceCommand::Forget { place } => forget(&place, out)?,
    }
    Ok(0)
}

/// Số phần tử theo loại.
pub fn counts(files: &Workspace) -> Value {
    let count = |kinds: &[Kind]| {
        files
            .entries()
            .filter(|entry| kinds.contains(&entry.kind))
            .count()
    };
    let examples: usize = files
        .entries()
        .filter_map(|entry| match entry.doc.as_ref() {
            Doc::Request(doc) => Some(doc.examples.len()),
            _ => None,
        })
        .sum();
    json!({
        "collections": files.collections().len(),
        "folders": count(&[Kind::Folder]),
        "requests": count(&[Kind::Request, Kind::WebSocket]),
        "examples": examples,
        "environments": files.environments().len(),
        "datasets": files.datasets().len(),
        "mocks": files.mocks().len(),
    })
}

/// ID và tên của mọi phần tử, theo loại.
fn elements(files: &Workspace) -> Value {
    let of = |kinds: &[Kind]| -> Vec<Value> {
        let mut all: Vec<_> = files
            .entries()
            .filter(|entry| kinds.contains(&entry.kind) && entry.id != GLOBALS)
            .collect();
        all.sort_by(|one, two| one.path.cmp(&two.path));
        all.into_iter()
            .map(|entry| json!({"id": entry.id, "name": entry.doc.name()}))
            .collect()
    };
    json!({
        "collections": of(&[Kind::Collection]),
        "folders": of(&[Kind::Folder]),
        "requests": of(&[Kind::Request, Kind::WebSocket]),
        "environments": of(&[Kind::Environment]),
        "datasets": of(&[Kind::Dataset]),
        "mocks": of(&[Kind::Mock]),
    })
}

fn here() -> Option<PathBuf> {
    let here = env::current_dir().ok()?;
    space::root_from(&here).map(|root| real(&root))
}

fn list(filter: Option<&str>, all: bool, out: &Out) -> Result<()> {
    let db = vault::open()?;
    let here = here();
    let wanted = filter.map(find::folded);
    let shown: Vec<WorkspaceRow> = space::known(db.as_ref())?
        .into_iter()
        .filter(|row| row.listed && (all || row.archived_at.is_none()))
        .filter(|row| {
            wanted.as_ref().is_none_or(|wanted| {
                find::folded(&row.name).contains(wanted) || find::folded(&row.path).contains(wanted)
            })
        })
        .collect();
    let exists = |row: &WorkspaceRow| Workspace::is_workspace(Path::new(&row.path));
    let current = |row: &WorkspaceRow| here.as_ref() == Some(&real(Path::new(&row.path)));
    let json: Vec<Value> = shown
        .iter()
        .map(|row| {
            json!({
                "id": row.id,
                "name": row.name,
                "path": row.path,
                "exists": exists(row),
                "current": current(row),
                "archived": row.archived_at.is_some(),
            })
        })
        .collect();
    out.emit(&Value::from(json), || {
        if shown.is_empty() {
            return "Không có workspace nào. Thêm bằng s1post workspace add <THƯ MỤC>".to_owned();
        }
        let line = |row: &WorkspaceRow| {
            let mark = if current(row) { "*" } else { " " };
            let note = match (exists(row), row.archived_at) {
                (false, _) => "(không còn thư mục)",
                (true, Some(_)) => "(đã lưu trữ)",
                _ => "",
            };
            vec![
                format!("{mark} {}", row.name),
                row.path.clone(),
                note.to_owned(),
            ]
        };
        table(&shown.iter().map(line).collect::<Vec<_>>())
    })
}

/// Workspace có nằm trong danh sách của app không.
pub fn is_listed(space: &Space) -> Result<bool> {
    let Some(db) = space.db()? else {
        return Ok(false);
    };
    let id = space.local_id(db)?;
    Ok(db.workspace(id)?.is_some_and(|row| row.listed))
}

fn get(space: &Space, out: &Out) -> Result<()> {
    let files = &space.files;
    let manifest = files.manifest();
    let path = real(files.root()).display().to_string();
    let listed = is_listed(space)?;
    let counts = counts(files);
    let json = json!({
        "id": manifest.id,
        "name": manifest.name,
        "description": manifest.description,
        "path": path,
        "listed": listed,
        "counts": counts,
        "elements": elements(files),
    });
    out.emit(&json, || {
        let mut rows = vec![
            vec!["Tên".to_owned(), manifest.name.clone()],
            vec!["Thư mục".to_owned(), path.clone()],
        ];
        if !manifest.description.is_empty() {
            rows.push(vec!["Mô tả".to_owned(), manifest.description.clone()]);
        }
        let shown = [
            ("Collection", "collections"),
            ("Folder", "folders"),
            ("Request", "requests"),
            ("Ví dụ", "examples"),
            ("Environment", "environments"),
            ("Dataset", "datasets"),
            ("Mock", "mocks"),
        ];
        for (label, key) in shown {
            rows.push(vec![label.to_owned(), counts[key].to_string()]);
        }
        let listed = if listed { "có" } else { "chưa" };
        rows.push(vec!["Trong app".to_owned(), listed.to_owned()]);
        table(&rows)
    })
}

/// Ghi nhận thư mục để app thấy nó.
fn register(db: &Db, files: &Workspace) -> Result<()> {
    let id = local_id(db, files)?;
    let manifest = files.manifest();
    let root = real(files.root());
    db.remember_workspace(&id, &manifest.id, &root.to_string_lossy(), &manifest.name)?;
    Ok(())
}

/// Tạo workspace ở `dir`. Máy đã có app thì app thấy ngay.
pub fn start(dir: &Path, name: &str) -> Result<Workspace> {
    let dir = path::absolute(dir).with_context(|| dir.display().to_string())?;
    if holds_home(&dir) {
        return Err(Fail::refused(
            "thư mục này chứa mọi thứ khác của bạn. Hãy chọn một thư mục bên trong nó",
        )
        .into());
    }
    let files = Workspace::create(dir, name)?;
    if let Some(db) = vault::open()? {
        register(&db, &files)?;
    }
    Ok(files)
}

/// Tên đặt theo thư mục khi người dùng không đặt.
pub fn folder_title(dir: &Path) -> String {
    let dir = path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
    let name = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    name.unwrap_or_else(|| "Workspace".to_owned())
}

fn create(dir: &Path, name: Option<&str>, description: Option<&str>, out: &Out) -> Result<()> {
    let name = name.map_or_else(|| folder_title(dir), find::normal);
    if name.is_empty() {
        return Err(Fail::usage("workspace phải có tên").into());
    }
    let mut files = start(dir, &name)?;
    if let Some(text) = description {
        let mut manifest = files.manifest().clone();
        manifest.description = text.to_owned();
        files.set_manifest(manifest)?;
    }
    let path = real(files.root()).display().to_string();
    let json = json!({"id": files.manifest().id, "name": name, "path": path});
    out.emit(&json, || format!("Đã tạo workspace \"{name}\" ở {path}"))
}

async fn delete(space: &Space, out: &Out) -> Result<()> {
    let files = &space.files;
    let name = files.manifest().name.clone();
    let root = real(files.root());
    if is_scratch(&vault::data_dir()?, &root) {
        return Err(
            Fail::refused("đây là khu nháp của app nên không xóa được từ dòng lệnh").into(),
        );
    }
    let counts = counts(files);
    out.confirm(&format!(
        "Xóa workspace \"{name}\" ({} collection, {} environment) ở {}? File vào thùng rác của máy, còn bí mật, lịch sử và bản nháp trên máy bị xóa hẳn.",
        counts["collections"], counts["environments"], root.display()
    ))
    .await?;
    let bin = env::var_os(BIN)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from);
    if bin.is_none() && !trash::has_system_bin() {
        return Err(Fail::refused("máy này không có thùng rác dùng được, nên chưa xóa gì").into());
    }
    trash::throw_away(&own_paths(&root), bin.as_deref())?;
    if let Some(db) = space.db()? {
        let id = space.local_id(db)?;
        db.erase_workspace(id)?;
        let _ = fs::remove_dir_all(trash::folder(&vault::data_dir()?, id));
    }
    // Thư mục còn lại file của người dùng thì giữ, trống thì bỏ luôn.
    let kept = fs::remove_dir(&root).is_err();
    let json = json!({"name": name, "path": root.display().to_string(), "folderKept": kept});
    out.emit(&json, || {
        let rest = match kept {
            true => format!(". Các file khác trong {} còn nguyên", root.display()),
            false => String::new(),
        };
        format!("Đã xóa workspace \"{name}\"{rest}")
    })
}

fn add(dir: &Path, out: &Out) -> Result<()> {
    if !Workspace::is_workspace(dir) {
        return Err(Fail::not_found(format!(
            "{}: không phải workspace của s1post. Tạo bằng s1post init {}",
            dir.display(),
            dir.display()
        ))
        .into());
    }
    let files = Workspace::open(real(dir)).with_context(|| dir.display().to_string())?;
    let db = vault::open_or_create()?;
    let space = Space::of(files);
    let already = is_listed(&space)?;
    register(&db, &space.files)?;
    let name = &space.files.manifest().name;
    let path = space.files.root().display().to_string();
    let json = json!({"name": name, "path": path, "alreadyAdded": already});
    out.emit(&json, || match already {
        true => format!("\"{name}\" đã có trong danh sách của app"),
        false => format!("Đã thêm \"{name}\" vào danh sách của app"),
    })
}

fn forget(place: &str, out: &Out) -> Result<()> {
    let db = vault::open()?;
    let wanted = find::folded(place);
    let target = Path::new(place);
    let target = target.exists().then(|| real(target));
    let found: Vec<WorkspaceRow> = space::known(db.as_ref())?
        .into_iter()
        .filter(|row| match &target {
            Some(target) => real(Path::new(&row.path)) == *target,
            None => find::folded(&row.name) == wanted || find::folded(&row.path) == wanted,
        })
        .collect();
    let row = match found.as_slice() {
        [only] => only,
        [] => {
            return Err(Fail::not_found(format!(
                "app không có workspace nào khớp với \"{place}\""
            ))
            .into());
        }
        many => {
            let paths: Vec<_> = many.iter().map(|row| row.path.as_str()).collect();
            return Err(Fail::new(
                Code::Ambiguous,
                format!(
                    "có nhiều workspace tên \"{place}\", hãy ghi thư mục:\n  {}",
                    paths.join("\n  ")
                ),
            )
            .into());
        }
    };
    if let Some(db) = &db {
        let same = db.workspaces()?.into_iter();
        for one in same.filter(|one| one.path == row.path) {
            db.list_workspace(&one.id, false)?;
        }
    }
    let name = &row.name;
    let json = json!({"name": name, "path": row.path, "alreadyForgotten": !row.listed});
    out.emit(&json, || {
        format!(
            "Đã gỡ \"{name}\" khỏi danh sách của app. File vẫn ở {}",
            row.path
        )
    })
}
