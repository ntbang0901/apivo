//! Workspace được nhận ra thế nào trên máy này.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use s1post_local::{Db, DbError, WorkspaceRow};
use s1post_scan::IGNORE_FILE;
use s1post_store::{Workspace, id_from};

pub fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// Thư mục con của thư mục dữ liệu chứa khu nháp của app.
const SCRATCH: &str = "scratch";

/// Khu nháp là của riêng app: không nằm trong danh sách, không đổi tên, chuyển hay xóa. Hỏi đĩa đường
/// dẫn thật có thể rất lâu với ổ mạng, nên chỉ hỏi khi chữ trong đường dẫn còn gợi ra khu nháp.
pub fn is_scratch(data_dir: &Path, path: &Path) -> bool {
    let folder = data_dir.join(SCRATCH);
    let named = path.components().any(|part| part.as_os_str() == SCRATCH);
    path.starts_with(&folder) || named && real(path).starts_with(real(&folder))
}

/// Những thứ ở gốc workspace do app tạo ra, kèm danh sách bỏ qua của phần quét bí mật, thứ mà
/// `store` không biết tới.
pub fn own_paths(root: &Path) -> Vec<PathBuf> {
    let mut own = Workspace::own_paths(root);
    own.extend(Some(root.join(IGNORE_FILE)).filter(|path| path.exists()));
    own
}

/// Thư mục này chứa cả thư mục riêng của người dùng, nên không được biến nó thành workspace hay xóa
/// cả nó.
pub fn holds_home(root: &Path) -> bool {
    let home = env::home_dir().filter(|home| home.is_absolute());
    home.is_some_and(|home| real(&home).starts_with(real(root)))
}

/// ID mà nháp, lịch sử, giá trị riêng và bí mật của workspace này được cất theo.
///
/// Thường là ID trong file. Bản chép tay hay một worktree khác của cùng repo mang cùng ID đó, nhưng
/// phải có nháp, lịch sử và giá trị bí mật riêng.
pub fn local_id(db: &Db, files: &Workspace) -> Result<String, DbError> {
    let manifest = &files.manifest().id;
    let root = real(files.root());
    let from_path = || id_from(&format!("{manifest}{}", root.display()));
    let rows = db.workspaces()?;
    let is_same = |row: &&WorkspaceRow| {
        (manifest.is_empty() || row.manifest == *manifest) && real(Path::new(&row.path)) == root
    };
    if let Some(row) = rows.iter().find(is_same) {
        return Ok(row.id.clone());
    }
    if manifest.is_empty() {
        return Ok(from_path());
    }
    let mut twins = rows.iter().filter(|row| row.manifest == *manifest);
    if let Some(moved) = twins.find(|row| is_gone(Path::new(&row.path), manifest)) {
        return Ok(moved.id.clone());
    }
    let taken = rows.iter().any(|row| row.id == *manifest);
    Ok(if taken { from_path() } else { manifest.clone() })
}

/// Thư mục đó không còn là workspace mang ID này. File còn đó mà không đọc được thì chưa chắc.
fn is_gone(root: &Path, id: &str) -> bool {
    if !Workspace::is_workspace(root) {
        return true;
    }
    Workspace::read_manifest(root).is_ok_and(|found| !found.id.is_empty() && found.id != id)
}
