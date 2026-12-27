//! Lệnh đang làm việc với workspace nào, và dữ liệu nó có trên máy này.

use std::{
    cell::OnceCell,
    collections::HashSet,
    env,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use s1post_local::{ChangeKind, Db, WorkspaceRow, now};
use s1post_shared::{
    changes::Shadow,
    values::Values,
    workspace::{is_scratch, local_id, real},
};
use s1post_store::Workspace;

use super::{
    find,
    turn::{self, Turn},
};
use crate::{
    fail::{Code, Fail},
    machine, vault,
    workspace::root_of,
};

pub struct Space {
    pub files: Workspace,
    db: OnceCell<Db>,
    id: OnceCell<String>,
    turn: Option<Turn>,
}

/// Thư mục mà `s1post init` tạo trong một repo có file khác.
pub const HOME_IN_REPO: &str = "s1post";

/// Workspace chứa thư mục này, hoặc workspace mà `init` đã đặt trong dự án chứa nó.
pub fn root_from(here: &Path) -> Option<PathBuf> {
    let own = root_of(here).map(Path::to_owned);
    own.or_else(|| {
        let beside = here.ancestors().map(|dir| dir.join(HOME_IN_REPO));
        beside.into_iter().find(|dir| Workspace::is_workspace(dir))
    })
}

/// Máy chưa có kho của app thì chỉ tạo khi người dùng đang ngồi đó, hoặc đã nói chỗ đặt nó.
pub fn may_create_store() -> bool {
    let asked = env::var_os("S1POST_DATA").is_some_and(|dir| !dir.is_empty());
    asked || io::stdin().is_terminal()
}

/// Workspace mà lệnh nói tới: `--workspace`, nếu không thì workspace chứa thư mục hiện tại, hoặc
/// chứa đường dẫn vừa gõ.
pub fn open(chosen: Option<&str>, typed: Option<&str>) -> Result<Space> {
    open_at(&root(chosen, typed)?)
}

/// Như `open`, và giữ lượt sửa cho tới khi `Space` mất.
pub fn open_to_edit(chosen: Option<&str>, typed: Option<&str>) -> Result<Space> {
    edit_at(&root(chosen, typed)?)
}

pub fn edit_at(root: &Path) -> Result<Space> {
    // Phải tới lượt rồi mới đọc, để thấy những gì lệnh trước vừa ghi.
    let turn = turn::wait(root);
    let mut space = open_at(root)?;
    space.turn = turn;
    Ok(space)
}

fn open_at(root: &Path) -> Result<Space> {
    let files = Workspace::open(root).with_context(|| root.display().to_string())?;
    Ok(Space::of(files))
}

fn root(chosen: Option<&str>, typed: Option<&str>) -> Result<PathBuf> {
    match chosen {
        Some(chosen) => named(chosen),
        None => {
            let here = env::current_dir().context("không biết đang đứng ở thư mục nào")?;
            let beside = |typed: &str| {
                let place = Path::new(typed);
                place.exists().then(|| real(place))
            };
            let found = root_from(&here).or_else(|| {
                let place = typed.and_then(beside)?;
                root_of(&place).map(Path::to_owned)
            });
            found.ok_or_else(|| {
                Fail::not_found(
                    "thư mục này không nằm trong workspace nào. Thêm --workspace <THƯ MỤC|TÊN>, hoặc tạo bằng s1post init",
                )
                .into()
            })
        }
    }
}

/// Các workspace app biết trên máy này, không kể khu nháp của nó.
pub fn known(db: Option<&Db>) -> Result<Vec<WorkspaceRow>> {
    let Some(db) = db else {
        return Ok(vec![]);
    };
    let data = machine::data_dir()?;
    let mut rows = db.workspaces()?;
    // Thư mục bị xóa rồi dựng lại thì có hai dòng cùng đường dẫn. Dòng mở gần nhất đứng trước.
    let mut seen = HashSet::new();
    rows.retain(|row| !is_scratch(&data, Path::new(&row.path)) && seen.insert(row.path.clone()));
    Ok(rows)
}

/// `--workspace` là thư mục, hoặc tên một workspace app đã mở trên máy này.
fn named(chosen: &str) -> Result<PathBuf> {
    let path = Path::new(chosen);
    if path.exists() {
        let path = real(path);
        return match root_of(&path) {
            Some(root) => Ok(root.to_owned()),
            None => {
                Err(Fail::not_found(format!("{chosen}: không phải workspace của s1post")).into())
            }
        };
    }
    let rows = known(vault::open()?.as_ref())?;
    let wanted = find::folded(chosen);
    let mut found: Vec<_> = rows
        .into_iter()
        .filter(|row| row.listed && find::folded(&row.name) == wanted)
        .filter(|row| Workspace::is_workspace(Path::new(&row.path)))
        .collect();
    match found.len() {
        0 => Err(Fail::not_found(format!(
            "không có thư mục hay workspace nào tên \"{chosen}\". Xem tên bằng s1post workspace list"
        ))
        .into()),
        1 => Ok(PathBuf::from(found.remove(0).path)),
        _ => {
            let paths: Vec<_> = found.iter().map(|row| row.path.clone()).collect();
            let mut fail = Fail::new(
                Code::Ambiguous,
                format!(
                    "có nhiều workspace tên \"{chosen}\", hãy ghi thư mục:\n  {}",
                    paths.join("\n  ")
                ),
            );
            fail.matches = found
                .iter()
                .map(|row| serde_json::json!({"id": row.id, "name": row.name, "path": row.path}))
                .collect();
            Err(fail.into())
        }
    }
}

impl Space {
    pub fn of(files: Workspace) -> Self {
        Self {
            files,
            db: OnceCell::new(),
            id: OnceCell::new(),
            turn: None,
        }
    }

    /// Dữ liệu trên máy, nếu app hay một lệnh trước đó đã tạo.
    pub fn db(&self) -> Result<Option<&Db>> {
        if let Some(db) = self.db.get() {
            return Ok(Some(db));
        }
        Ok(vault::open()?.map(|db| self.db.get_or_init(|| db)))
    }

    /// Kho để cất giá trị bí mật. Máy chưa có app, như máy CI, thì không tự tạo ra một kho mà không
    /// ai biết tới.
    pub fn keeper(&self) -> Result<&Db> {
        if let Some(db) = self.db()? {
            return Ok(db);
        }
        if !may_create_store() {
            return Err(Fail::refused(
                "máy này chưa có kho bí mật của app nên không cất được giá trị. Lúc chạy, đưa giá trị vào bằng --env-var TÊN=\"$BIẾN\", hoặc đặt S1POST_DATA để tạo kho",
            )
            .into());
        }
        let db = vault::open_or_create()?;
        Ok(self.db.get_or_init(|| db))
    }

    /// ID mà dữ liệu trên máy của workspace này được cất theo.
    pub fn local_id(&self, db: &Db) -> Result<&str> {
        if self.id.get().is_none() {
            let id = local_id(db, &self.files)?;
            let _ = self.id.set(id);
        }
        Ok(self.id.get().map(String::as_str).unwrap_or_default())
    }

    /// Chụp lại trước khi một lệnh sửa file, để sau đó biết bản cũ của từng phần tử.
    pub fn snapshot(&self) -> Shadow {
        Shadow::of(&self.files)
    }

    /// Ghi những gì lệnh vừa đổi vào lịch sử trên máy, để app khôi phục được và `workspace
    /// activity` kể ra. Máy chưa có app thì không có lịch sử. Không ghi được thì lệnh vẫn đã xong.
    pub fn keep_history(&self, mut before: Shadow, reason: Option<ChangeKind>) {
        let versions = before.catch_up(&self.files, reason);
        if versions.is_empty() {
            return;
        }
        let kept = self.db().and_then(|db| {
            let Some(db) = db else {
                return Ok(());
            };
            // 0 là giữ hết; app dọn theo cài đặt của nó.
            db.record_changes(self.local_id(db)?, &versions, now(), 0)?;
            self.remember(db)
        });
        if let Err(error) = kept {
            crate::note(&format!("Không ghi được lịch sử thay đổi: {error:#}"));
        }
    }

    pub fn values<'a>(&'a self, db: &'a Db) -> Result<Values<'a>> {
        Ok(Values {
            db,
            workspace: self.local_id(db)?,
        })
    }

    /// Ghi nhớ workspace trước khi cất gì cho nó, để app mở đúng thư mục này vẫn thấy.
    pub fn remember(&self, db: &Db) -> Result<()> {
        let id = self.local_id(db)?;
        if db.workspace(id)?.is_none() {
            let manifest = self.files.manifest();
            let root = real(self.files.root());
            db.remember_workspace(id, &manifest.id, &root.to_string_lossy(), &manifest.name)?;
        }
        Ok(())
    }
}
