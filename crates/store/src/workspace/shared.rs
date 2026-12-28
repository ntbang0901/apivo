//! File không nằm trong cây mà cả nhóm dùng chung: định nghĩa gRPC, file dữ liệu của dataset, file
//! chung của các mock và danh sách bỏ qua khi quét bí mật. Đường dẫn của chúng giống nhau ở mọi máy.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use super::{StoreError, Workspace, disk, raw_text::put_bytes};

/// Thư mục giữ file dùng chung, tính từ gốc workspace, xếp theo tên.
pub const SHARED_DIRS: [&str; 3] = ["datasets/files", "mocks/_lib", "proto"];
/// Danh sách những chỗ đã được xem và cho qua khi quét bí mật.
pub const SHARED_FILE: &str = ".s1post-scan";

/// Một phần của đường dẫn đến từ máy khác mà ghi được: không ẩn, không ra khỏi thư mục chứa nó, mở
/// được cả trên Windows.
pub(super) fn is_plain_part(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && !part.contains(['\\', ':'])
        && !part.chars().any(char::is_control)
}

/// `path` (tính từ gốc workspace, ngăn bằng `/`) là file dùng chung được phép ghi. Đường dẫn có thể
/// đến từ server nên phải nằm đúng trong một thư mục của [`SHARED_DIRS`].
pub fn is_shared_path(path: &str) -> bool {
    if path == SHARED_FILE {
        return true;
    }
    let ends = |endings: &[&str]| endings.iter().any(|end| path.ends_with(end));
    SHARED_DIRS.iter().any(|dir| {
        let inside = path
            .strip_prefix(dir)
            .and_then(|rest| rest.strip_prefix('/'));
        let allowed = match *dir {
            "proto" => ends(&[".proto", ".protoset", ".pb"]),
            "mocks/_lib" => ends(&[".js", ".json", ".csv"]),
            _ => true,
        };
        allowed && inside.is_some_and(|rest| rest.split('/').all(is_plain_part))
    })
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

/// `path` dưới `root`, `None` khi trên đường đi có một link mềm: nó có thể trỏ ra ngoài.
pub(super) fn without_links(root: &Path, path: &str) -> Option<PathBuf> {
    let mut at = root.to_owned();
    for part in path.split('/') {
        at.push(part);
        if is_link(&at) {
            return None;
        }
    }
    Some(at)
}

fn walk(dir: &Path, name: &str, found: &mut Vec<String>) -> Result<(), StoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(disk::at(dir)(error)),
    };
    for entry in entries {
        let entry = entry.map_err(disk::at(dir))?;
        let kind = entry.file_type().map_err(disk::at(dir))?;
        let Ok(part) = entry.file_name().into_string() else {
            continue;
        };
        let child = format!("{name}/{part}");
        if kind.is_dir() && !part.starts_with('.') {
            walk(&entry.path(), &child, found)?;
        } else if kind.is_file() && is_shared_path(&child) {
            found.push(child);
        }
    }
    Ok(())
}

impl Workspace {
    /// Đường dẫn của mọi file dùng chung, theo thứ tự tên.
    pub fn shared_files(&self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        if fs::symlink_metadata(self.root.join(SHARED_FILE)).is_ok_and(|meta| meta.is_file()) {
            found.push(SHARED_FILE.to_owned());
        }
        for dir in SHARED_DIRS {
            if let Some(top) = without_links(&self.root, dir) {
                walk(&top, dir, &mut found)?;
            }
        }
        found.sort();
        Ok(found)
    }

    /// Chỗ trên đĩa của một file dùng chung. Lỗi khi đường dẫn không an toàn.
    pub fn shared_file(&self, path: &str) -> Result<PathBuf, StoreError> {
        is_shared_path(path)
            .then(|| without_links(&self.root, path))
            .flatten()
            .ok_or_else(|| StoreError::Refused(format!("could not write the file {path}")))
    }

    pub fn write_shared(&mut self, path: &str, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        let target = self.shared_file(path)?;
        self.match_case(path)?;
        if let Some(dir) = target.parent() {
            disk::make_dir(dir)?;
        }
        put_bytes(&target, bytes)?;
        Ok(target)
    }

    /// Máy gửi đổi chữ hoa thường của một phần đường dẫn thì ở đây cũng đổi theo. Ổ đĩa không phân
    /// biệt hoa thường sẽ giữ tên cũ, và hai máy cứ gửi qua gửi lại tên của nhau.
    fn match_case(&self, path: &str) -> Result<(), StoreError> {
        let mut at = self.root.clone();
        for part in path.split('/') {
            let wanted = part.to_lowercase();
            let other = fs::read_dir(&at).ok().and_then(|entries| {
                let mut names =
                    entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
                let mut same = None;
                for name in &mut names {
                    if name == part {
                        return None;
                    }
                    if name.to_lowercase() == wanted {
                        same = Some(name);
                    }
                }
                same
            });
            if let Some(other) = other {
                disk::relocate(&at.join(other), &at.join(part))?;
            }
            at.push(part);
        }
        Ok(())
    }

    pub fn remove_shared(&mut self, path: &str) -> Result<(), StoreError> {
        let target = self.shared_file(path)?;
        match fs::remove_file(&target) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(disk::at(&target)(error)),
            _ => Ok(()),
        }
    }
}
